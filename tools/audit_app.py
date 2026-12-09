#!/usr/bin/env python3
"""Whole-app audit (no browser): requests every GET route as anonymous and as every role and reports
  * 5xx errors / tracebacks                      * leaked password hashes, API secrets, tokens in responses
  * 'undefined' / 'NaN' / '[object Object]' / unrendered {{ }} in pages
  * permission holes: anonymous or low-privilege roles receiving data from privileged routes
Usage: python tools/audit_app.py [--json out.json]        (runs in demo mode on the in-memory database)"""
import argparse, collections, json, logging, os, re, sys
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); sys.path.insert(0, ROOT); os.chdir(ROOT)
os.environ.setdefault('FLASK_ENV', 'development'); logging.disable(logging.CRITICAL)
from app import app  # noqa: E402
app.testing = False; app.config['PROPAGATE_EXCEPTIONS'] = False

ROLES = {'anon': None}
for role, email, staff in [('guest', 'user@nur-e-haya.com', None), ('member', 'member@nur-e-haya.com', None), ('front_desk', 'frontdesk@nur-e-haya.com', 'front_desk'),
        ('housekeeping', 'cleaning@nur-e-haya.com', 'housekeeping'), ('chef', 'chef@nur-e-haya.com', 'chef'), ('waiter', 'waiter@nur-e-haya.com', 'waiter'),
        ('laundry', 'laundry@nur-e-haya.com', 'laundry'), ('maintenance', 'maintenance@nur-e-haya.com', 'maintenance'), ('security', 'security@nur-e-haya.com', 'security'),
        ('concierge', 'concierge@nur-e-haya.com', 'concierge'), ('accountant', 'accountant@nur-e-haya.com', None), ('manager', 'manager@nur-e-haya.com', None),
        ('admin', 'admin@nur-e-haya.com', None), ('super_admin', 'superadmin@nur-e-haya.com', None), ('kitchen', 'kitchen@nur-e-haya.com', 'kitchen'),
        ('room_service', 'roomservice@nur-e-haya.com', 'room_service'), ('cashier', 'cashier@nur-e-haya.com', 'cashier'), ('bellhop', 'bellhop@nur-e-haya.com', 'bellhop'),
        ('spa', 'spa@nur-e-haya.com', 'spa'), ('valet', 'valet@nur-e-haya.com', 'valet')]:
    ROLES[role] = (email, role, staff)
STAFF = {r for r in ROLES if r not in ('anon', 'guest', 'member')}
PUBLIC = re.compile(r'^(/|/login|/signup|/landing|/rooms.*|/menu.*|/facilities.*|/forgot-password|/reset-password/.*|/invite/.*|/api/health|/api/rooms.*|/api/menu.*|/api/facilities.*|/logout|/support|/api/announcements/active|/dining/menu|/403|/404|/events.*|/wellness.*|/api/auth/.*|/auth/.*|/pay/.*|/confirmation/.*|/api/chat.*|/api/chatbot.*|/offline.*|/manifest.*|/sw\.js|/service-worker.*|/robots.txt|/favicon.ico)$')
PUBLIC = re.compile(PUBLIC.pattern[:-2] + r'|/security/emergency|/help|/register|/reset-password|/dining/(foods|drinks|snacks)|/concierge/(tours|local-guide)|/crm/reviews|/api/sync/stream|/api/newsletter/check-subscription)$')
PRIV = [(r'^/super-admin', {'super_admin'}), (r'^/admin|^/api/admin', {'admin', 'super_admin'}), (r'^/manager|^/api/manager', {'manager', 'admin', 'super_admin'}),
        (r'^/accounts|^/api/accounts', {'accountant', 'cashier', 'admin', 'super_admin', 'manager'})]
BAD_TEXT = re.compile(r'\bundefined\b|\bNaN\b|\[object Object\]|Traceback \(most recent|\{\{|\{%')
SECRET = re.compile(r'\$2[aby]\$\d\d\$[./A-Za-z0-9]{20,}|rzp_(live|test)_\w{6,}|sk_(live|test)_\w{6,}|sec_live_\w+|"password"\s*:\s*"[^"]{6,}"|-----BEGIN [A-Z ]*PRIVATE KEY')

def urls():
    out = []
    for r in sorted(app.url_map.iter_rules(), key=lambda r: r.rule):
        if 'GET' in r.methods and not r.rule.startswith('/static'):
            out.append((re.sub(r'<(?:int:)?\w+>', '1', re.sub(r'<(?:string:|path:|uuid:)?\w+>', 'x', r.rule)), r.rule))
    return out

def visible_text(html):
    html = re.sub(r'(?is)<(script|style|template)\b.*?</\1>', ' ', html)
    return re.sub(r'<[^>]+>', ' ', html)

WRITE_PUBLIC = re.compile(r'^/(login|signup|register|forgot-password|reset-password.*|api/(login|register|forgot-password|reset-password|google-auth|auth/.*|newsletter/(subscribe|unsubscribe)|chat.*|chatbot.*|contact.*|invite/.*|health|logout|csp-report|errors?/log.*|analytics.*|track.*)|auth/.*|invite/.*|logout|events/banquets)$')

def anon_writes():
    """Unauthenticated POST/PUT/PATCH/DELETE with an empty JSON body: anything answering 2xx is an unprotected mutation."""
    out = []; c = app.test_client()
    for r in sorted(app.url_map.iter_rules(), key=lambda r: r.rule):
        if r.rule.startswith('/static'): continue
        url = re.sub(r'<(?:int:)?\w+>', '1', re.sub(r'<(?:string:|path:|uuid:)?\w+>', 'x', r.rule))
        for m in sorted(r.methods & {'POST', 'PUT', 'PATCH', 'DELETE'}):
            if WRITE_PUBLIC.match(url): continue
            try: resp = c.open(url, method=m, json={}, follow_redirects=False)
            except Exception as e: out.append((m, r.rule, 'EXC ' + str(e)[:40])); continue
            if 200 <= resp.status_code < 300: out.append((m, r.rule, resp.status_code))
            elif resp.status_code >= 500: out.append((m, r.rule, resp.status_code))
    return out

def main():
    ap = argparse.ArgumentParser(); ap.add_argument('--json'); ap.add_argument('--writes-only', action='store_true'); a = ap.parse_args()
    if a.writes_only:
        w = anon_writes(); print(f'{len(w)} unauthenticated write routes answering 2xx/5xx:'); [print('  ', x) for x in w]; return
    rules = urls(); res = collections.defaultdict(list); status = {}
    for role, who in ROLES.items():
        c = app.test_client()
        if who:
            with c.session_transaction() as s:
                s['user_email'], s['user_role'], s['staff_role'], s['user_name'], s['property_id'] = who[0], who[1], who[2], who[0].split('@')[0].title(), 'prop_1'
        for url, rule in rules:
            if url in ('/logout',): continue
            try: r = c.get(url, follow_redirects=False)
            except Exception as e: res['EXCEPTION'].append((role, rule, str(e)[:80])); continue
            status[(role, rule)] = r.status_code
            body = r.get_data(as_text=True) if r.mimetype in ('text/html', 'application/json', 'text/plain') else ''
            if r.status_code >= 500: res['5XX'].append((role, rule, r.status_code))
            if r.status_code == 200:
                m = SECRET.search(body)
                if m: res['SECRET_LEAK'].append((role, rule, m.group(0)[:40]))
                if r.mimetype == 'text/html':
                    m = BAD_TEXT.search(visible_text(body))
                    if m: res['BAD_TEXT'].append((role, rule, m.group(0)))
                if role == 'anon' and not PUBLIC.match(rule.split('<')[0].rstrip('/') or '/') and not PUBLIC.match(url):
                    res['ANON_ACCESS'].append((role, rule, 200))
                for pat, allowed in PRIV:
                    if re.match(pat, url) and role not in allowed:
                        res['PRIV_ACCESS'].append((role, rule, 200))
    summ = {k: len(v) for k, v in res.items()}
    print(f'{len(rules)} GET routes x {len(ROLES)} roles = {len(status)} requests'); print('summary:', summ or 'no findings')
    for k, v in res.items():
        uniq = sorted({(x[1], x[2]) if k != 'PRIV_ACCESS' else (x[1],) for x in v})[:25]
        print(f'\n[{k}] {len(v)} hits, {len(uniq)} distinct (showing up to 25):')
        for u in uniq: print('  ', u)
    if a.json: json.dump({k: v for k, v in res.items()}, open(a.json, 'w'), indent=1)
if __name__ == '__main__': main()
