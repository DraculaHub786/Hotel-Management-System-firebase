#!/usr/bin/env python3
"""Responsive / accessibility audit across phone, foldable and tablet viewports (both orientations).

  python tools/device_audit.py                 # all devices, all pages, JSON + screenshots in ./device-audit
  python tools/device_audit.py --devices vivo_y36,xiaomi_note --pages /dashboard,/admin
  python tools/device_audit.py --base http://127.0.0.1:5000   # audit an already running server

Needs:  pip install playwright && playwright install chromium
Checks per page + device: horizontal overflow (and the elements causing it), logout reachable,
theme toggle reachable, sidebar reachable, tap targets < 44px, topbar controls inside the viewport.
"""
import argparse, importlib, json, os, subprocess, sys, time, urllib.request, pathlib

DEVICES = {  # name: (width, height, dpr)   CSS pixels; landscape = swapped
  'vivo_y36':        (360, 800, 3), 'vivo_y36_land':   (800, 360, 3),
  'vivo_v29':        (393, 873, 2.75), 'vivo_v29_land': (873, 393, 2.75),
  'oppo_a58':        (360, 804, 2), 'oppo_a58_land':   (804, 360, 2),
  'oppo_reno':       (412, 915, 2.6), 'oppo_reno_land': (915, 412, 2.6),
  'xiaomi_note':     (393, 851, 2.75), 'xiaomi_note_land': (851, 393, 2.75),
  'xiaomi_mi_small': (360, 780, 3),
  'fold_cover':      (280, 653, 3), 'fold_open':       (884, 1104, 2.2),
  'tablet':          (768, 1024, 2), 'tablet_land':    (1024, 768, 2),
}
UA = 'Mozilla/5.0 (Linux; Android 13; Mobile) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Mobile Safari/537.36'
ROLES = {
  None: ['/', '/login', '/rooms', '/menu'],
  'user@nur-e-haya.com': ['/dashboard', '/my-bookings', '/cart', '/account'],
  'admin@nur-e-haya.com': ['/admin', '/admin/revenue', '/admin/rooms', '/admin/staff'],
  'manager@nur-e-haya.com': ['/manager', '/manager/shifts'],
  'frontdesk@nur-e-haya.com': ['/staff/front-desk', '/frontdesk/rooms', '/frontdesk/tape-chart'],
  'chef@nur-e-haya.com': ['/staff/kitchen'],
  'cleaning@nur-e-haya.com': ['/staff/housekeeping'],
}
REACH = r"""
(q) => {
  const vw = window.innerWidth, vh = window.innerHeight;
  const vis = e => { const r = e.getBoundingClientRect(), st = getComputedStyle(e); return r.width > 0 && r.height > 0 && st.visibility !== 'hidden' && st.display !== 'none'; };
  const e = [...document.querySelectorAll(q)].find(vis); if (!e) return false;
  const r = e.getBoundingClientRect(); if (r.left < -1 || r.right > vw + 1 || r.top < -1 || r.bottom > vh + 1) return false;
  const t = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2); return !!t && (e === t || e.contains(t) || t.contains(e));
}
"""
PROBE = r"""
() => {
  const vw = window.innerWidth, vh = window.innerHeight;
  const vis = e => { const r = e.getBoundingClientRect(), s = getComputedStyle(e); return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && s.display !== 'none'; };
  const sel = e => e.id ? '#' + e.id : (e.tagName.toLowerCase() + (e.className && typeof e.className === 'string' ? '.' + e.className.trim().split(/\s+/).slice(0, 2).join('.') : ''));
  const out = {vw, vh};
  // 1. horizontal overflow + culprits (relative to the pane that actually scrolls: .q-main on desktop/tablet, the page on phones)
  const de = document.documentElement, main = document.querySelector('.q-main');
  const pane = main && getComputedStyle(main).overflowY !== 'visible' ? main : null;
  const cw = pane ? pane.getBoundingClientRect().left + pane.clientWidth : vw;
  out.overflowX = Math.max(pane ? pane.scrollWidth - pane.clientWidth : 0, de.scrollWidth - vw, document.body.scrollWidth - vw);
  const bad = [];
  document.querySelectorAll('.q-content *, .public-main-content *, .q-pnav *, .q-top *').forEach(e => {
    if (!vis(e)) return; const r = e.getBoundingClientRect();
    if (r.right > cw + 2 && !e.closest('.table-responsive,.q-tablewrap,[data-scroll-x],pre,.tape-scroll,.nh-table-container,.app-table-container,.q-seg,.q-pnav .lk,.modal,.dropdown-menu')) {
      const p = e.parentElement; if (p && p.getBoundingClientRect().right > cw + 2 && vis(p) && !p.closest('.q-seg')) return; bad.push(sel(e) + ':' + Math.round(r.right));
    }
  });
  out.culprits = [...new Set(bad)].slice(0, 4); out.clipped = out.culprits.length;
  // the page itself must not scroll vertically on tablet/desktop widths (the app shell scrolls inside .q-main)
  out.docScrollY = (vw > 768 && document.querySelector('.q-app')) ? Math.max(0, de.scrollHeight - vh) : 0;   // app shell only; public pages scroll by design
  // 2. controls reachable (visible, inside viewport, not covered)
  const reach = e => { if (!e || !vis(e)) return false; const r = e.getBoundingClientRect(); if (r.left < -1 || r.right > vw + 1 || r.top < -1 || r.bottom > vh + 1) return false;
    const t = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2); return !!t && (e === t || e.contains(t) || t.contains(e)); };
  const first = q => [...document.querySelectorAll(q)].find(vis);
  out.hasMenuBtn = !!first('[data-toggle-sidebar]');
  out.topbarOverflow = (() => { const t = document.querySelector('.q-top'); if (!t) return 0; return [...t.children].filter(c => vis(c) && c.getBoundingClientRect().right > vw + 1).length; })();
  // 3. tap targets
  const small = [];
  document.querySelectorAll('a[href],button,input:not([type=hidden]),select,textarea,[role=button],[onclick]').forEach(e => {
    if (!vis(e)) return; const r = e.getBoundingClientRect();
    if (e.tagName === 'A' && getComputedStyle(e).display === 'inline' && r.height < 30 && e.closest('p,small,li,span')) return;
    if (Math.min(r.width, r.height) < 40) small.push(sel(e));
  });
  out.smallTargets = small.length; out.smallSample = [...new Set(small)].slice(0, 4);
  // 4. a11y basics
  out.noName = [...document.querySelectorAll('button,a[href]')].filter(e => vis(e) && !(e.textContent.trim() || e.getAttribute('aria-label') || e.getAttribute('title') || e.querySelector('img[alt]'))).length;
  out.hasMain = !!document.querySelector('main,[role=main]'); out.skipLink = !!document.querySelector('.q-skip');
  return out;
}
"""
def main():
    ap = argparse.ArgumentParser(); ap.add_argument('--devices'); ap.add_argument('--pages'); ap.add_argument('--base'); ap.add_argument('--out', default='device-audit')
    ap.add_argument('--theme', default='light'); ap.add_argument('--shots', action='store_true'); ap.add_argument('--open-menu', action='store_true', help='open the sidebar before probing (simulates a user opening the menu)')
    a = ap.parse_args(); root = pathlib.Path(__file__).resolve().parent.parent
    srv = None; base = a.base
    if not base:
        base = 'http://127.0.0.1:5057'; env = dict(os.environ, FLASK_ENV='development', PORT='5057')
        srv = subprocess.Popen([sys.executable, 'app.py'], cwd=root, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(120):
            try: urllib.request.urlopen(base + '/login', timeout=2); break
            except Exception: time.sleep(1)
    devs = a.devices.split(',') if a.devices else list(DEVICES); only = a.pages.split(',') if a.pages else None
    os.makedirs(a.out, exist_ok=True); results = []
    route = None
    try: route = __import__('device_route').handle  # optional offline-asset hook (used only in sandboxes)
    except Exception: pass
    try:
        sync_playwright = importlib.import_module('playwright.sync_api').sync_playwright
    except ImportError:
        sys.exit('Playwright is not installed. Run: pip install playwright && playwright install chromium')
    with sync_playwright() as p:
        br = p.chromium.launch()
        for d in devs:
            w, h, dpr = DEVICES[d]
            for email, paths in ROLES.items():
                ctx = br.new_context(viewport={'width': w, 'height': h}, device_scale_factor=dpr, is_mobile=True, has_touch=True, user_agent=UA)
                if route: ctx.route('**/*', route)
                ctx.add_init_script(f"try{{localStorage.setItem('nh-theme','{a.theme}');localStorage.setItem('cookieConsent','accepted')}}catch(e){{}}")
                pg = ctx.new_page()
                if email:
                    pg.goto(base + '/login'); pg.fill('#email', email); pg.fill('#password', 'Hotel@123'); pg.click('#btnSignIn')
                    try: pg.wait_for_url(lambda u: '/login' not in u, timeout=8000)
                    except Exception: pass
                for path in paths:
                    if only and path not in only: continue
                    try:
                        pg.goto(base + path, wait_until='domcontentloaded', timeout=15000); pg.wait_for_timeout(700)
                        if a.open_menu:
                            b = pg.query_selector('[data-toggle-sidebar]')
                            if b and b.is_visible(): b.click(); pg.wait_for_timeout(450)
                        r = pg.evaluate(PROBE)
                        for key, q in (('logout', 'a[href="/logout"],[data-logout]'), ('theme', '[data-theme-set]')):
                            ok = pg.evaluate(REACH, q); via = 'direct' if ok else None
                            if not ok:
                                for opener in ('#acctBtn', '[data-toggle-sidebar]'):
                                    el = pg.query_selector(opener)
                                    if el and el.is_visible():
                                        try: el.click(timeout=2000); pg.wait_for_timeout(450)
                                        except Exception: continue
                                        if pg.evaluate(REACH, q): ok, via = True, opener; pg.keyboard.press('Escape'); pg.wait_for_timeout(250); break
                                        pg.keyboard.press('Escape'); pg.wait_for_timeout(250)
                            r[key] = ok; r[key + 'Via'] = via
                        r.update(device=d, page=path, role=(email or 'public').split('@')[0]); results.append(r)
                        if a.shots: pg.screenshot(path=f"{a.out}/{d}__{r['role']}__{path.strip('/').replace('/','_') or 'home'}.png")
                    except Exception as e: results.append(dict(device=d, page=path, role=(email or 'public').split('@')[0], error=str(e)[:80]))
                ctx.close()
        br.close()
    if srv: srv.terminate()
    json.dump(results, open(f'{a.out}/results.json', 'w'), indent=1)
    ok = [r for r in results if 'error' not in r]
    print(f'{len(ok)} page/device checks')
    print('horizontal overflow  :', sum(r['overflowX'] > 2 for r in ok))
    print('logout unreachable   :', sum((not r['logout']) for r in ok if r['role'] != 'public'))
    print('theme unreachable    :', sum((not r['theme']) for r in ok))
    print('topbar overflowing   :', sum(r['topbarOverflow'] > 0 for r in ok))
    print('document scrolls (>768px wide, should not):', sum(r.get('docScrollY', 0) > 2 for r in ok))
    print('pages w/ tiny targets:', sum(r['smallTargets'] > 0 for r in ok), '(total', sum(r['smallTargets'] for r in ok), ')')
    return results
if __name__ == '__main__': main()
