#!/usr/bin/env python3
"""Browser test: Staff & Admin login (demo mode on AND off, desktop + phone) and the Dining / Spa / Rooms search boxes on phones.
   python tools/login_search_ui_test.py        -> exit code 1 on any failure.   Needs: pip install playwright && playwright install chromium"""
import importlib, logging, os, pathlib, sys, threading, time, urllib.request, io, contextlib
ROOT = pathlib.Path(__file__).resolve().parent.parent; sys.path.insert(0, str(ROOT)); os.chdir(ROOT)
try:
    sync_playwright = importlib.import_module('playwright.sync_api').sync_playwright
except ImportError:
    sys.exit('Playwright is not installed. Run: pip install playwright && playwright install chromium')
os.environ.setdefault('FLASK_ENV', 'development'); logging.disable(logging.CRITICAL)
with contextlib.redirect_stdout(io.StringIO()):
    from app import app
try: sys.path.insert(0, str(ROOT / 'tools')); route = __import__('device_route').handle
except Exception: route = None
PORT = 5167; BASE = f'http://127.0.0.1:{PORT}'
threading.Thread(target=lambda: app.run(host='127.0.0.1', port=PORT, threaded=True, use_reloader=False), daemon=True).start()
for _ in range(80):
    try: urllib.request.urlopen(BASE + '/login', timeout=2); break
    except Exception: time.sleep(0.5)
res = []
def check(name, ok, extra=''): res.append(ok); print(('PASS ' if ok else 'FAIL ') + name + (f'   [{extra}]' if extra and not ok else ''))
GSTUB = """window.__g={};window.google={accounts:{id:{initialize:function(o){window.__g.init=o},renderButton:function(el,o){window.__g.width=o.width;window.__g.calls=(window.__g.calls||0)+1;el.innerHTML='<div style="width:'+o.width+'px;height:44px;border:1px solid #ccc">G</div>'}}}};if(window.onGoogleLibraryLoad)window.onGoogleLibraryLoad();"""
STATE = """()=>({staff:document.getElementById('tabStaff').classList.contains('active'),guest:document.getElementById('tabGuest').classList.contains('active'),
 selStaff:document.getElementById('tabStaff').getAttribute('aria-selected'),errs:document.querySelectorAll('.form-field-error.visible, #loginForm .is-invalid').length,
 title:document.getElementById('loginHeaderTitle').textContent,fn:typeof selectPortal,
 vis:[...document.querySelectorAll('.demo-chip')].filter(e=>e.getClientRects().length).map(e=>e.textContent.trim()),
 google:getComputedStyle(document.getElementById('googleAuthSection')).display,demoToken:document.body.innerHTML.includes('inv_demo_hsk_123')})"""
with sync_playwright() as p:
    br = p.chromium.launch()
    def ctx(w, h, mob):
        c = br.new_context(viewport={'width': w, 'height': h}, is_mobile=mob, has_touch=mob)
        if route: c.route('**/*', route)
        c.route('**/accounts.google.com/gsi/client*', lambda r: r.fulfill(body=GSTUB, content_type='application/javascript'))
        c.add_init_script("try{localStorage.setItem('cookieConsent','accepted')}catch(e){}"); return c
    for mode in ('true', 'false'):
        os.environ['DEMO_MODE'] = mode
        for dev, (w, h, mob) in {'desktop': (1440, 900, False), 'phone 360': (360, 800, True), 'phone 393': (393, 851, True)}.items():
            tag = f'[demo={mode} {dev}]'; c = ctx(w, h, mob); pg = c.new_page(); errs = []; pg.on('pageerror', lambda e: errs.append(str(e)[:80]))
            try:
                pg.goto(BASE + '/login'); pg.wait_for_timeout(900)
                check(f'{tag} selectPortal exists', pg.evaluate('typeof selectPortal') == 'function')
                if mode == 'true':
                    check(f'{tag} demo accounts start {"collapsed" if mob else "open"}', pg.evaluate("document.getElementById('demoBox').open") == (not mob))
                pg.click('#tabStaff'); pg.wait_for_timeout(300); s = pg.evaluate(STATE)
                check(f'{tag} Staff tab activates (+aria-selected)', s['staff'] and not s['guest'] and s['selStaff'] == 'true', s)
                check(f'{tag} no "required" error after clicking a tab', s['errs'] == 0, s['errs'])
                check(f'{tag} heading changes to Staff sign in', s['title'].startswith('Staff'), s['title'])
                check(f'{tag} Google section hidden for staff', s['google'] == 'none')
                if mode == 'true':
                    names = ' '.join(s['vis'])
                    if mob: pg.click('#demoBox summary'); pg.wait_for_timeout(250); names = ' '.join(pg.evaluate(STATE)['vis'])
                    check(f'{tag} staff accounts shown, guest accounts hidden', 'Front Desk' in names and 'Admin' in names and 'VIP Member' not in names, names)
                    pg.click('.demo-chip:has-text("Manager")'); pg.wait_for_timeout(250)
                    check(f'{tag} clicking a demo chip fills the form', pg.input_value('#email') == 'manager@nur-e-haya.com' and bool(pg.input_value('#password')))
                else:
                    check(f'{tag} no demo chips and no demo invite token', s['vis'] == [] and not s['demoToken'])
                pg.click('#tabGuest'); pg.wait_for_timeout(500)
                g = pg.evaluate("({w:window.__g&&window.__g.width,hold:document.getElementById('googleBtn').clientWidth,inview:(()=>{const r=document.getElementById('googleBtn').firstElementChild?.getBoundingClientRect();return r?r.right<=innerWidth+1:null})()})")
                check(f'{tag} Google button width fits the screen', g['w'] and g['w'] <= g['hold'] + 1 and g['inview'] is not False and g['w'] <= 380, g)
                pg.keyboard.press('Tab'); pg.focus('#tabGuest'); pg.keyboard.press('ArrowRight'); pg.wait_for_timeout(250)
                check(f'{tag} arrow keys switch tabs', pg.evaluate("document.getElementById('tabStaff').classList.contains('active')"))
                check(f'{tag} no JavaScript errors', not errs, errs); c.close()
            except Exception as e:   # a crash is a FAILURE (old code has no #demoBox etc.), never a silent exit
                check(f'{tag} test run completed', False, str(e).splitlines()[0][:110]); c.close()

    os.environ['DEMO_MODE'] = 'true'
    for w, h in ((360, 800), (393, 851), (412, 915)):
        c = ctx(w, h, True); pg = c.new_page()
        try:
            for path, sel in (('/menu', '#menuSearchInput'), ('/facilities', '#facilitySearchInput'), ('/rooms', '#roomSearchInput')):
                pg.goto(BASE + path); pg.wait_for_timeout(1000)
                m = pg.evaluate("(s)=>{const i=document.querySelector(s),w=i.closest('label,.facility-search-box,.q-search'),a=i.getBoundingClientRect(),b=w.getBoundingClientRect();return {ih:Math.round(a.height),wh:Math.round(b.height),wr:Math.round(b.right),w:Math.round(b.width)}}", sel)
                check(f'[{w}px] {path} search is a 36-56px pill, input fits inside it, within screen', 36 <= m['wh'] <= 56 and m['ih'] <= m['wh'] + 1 and m['wr'] <= w, m)
                if path == '/facilities':
                    f = pg.evaluate("()=>{const b=document.querySelector('.facility-filter-bar').getBoundingClientRect(),s=document.querySelector('.facility-search-box').getBoundingClientRect(),p=document.querySelector('.category-pills');return {bar:Math.round(b.height),searchFirst:s.top<=p.getBoundingClientRect().top,pillsRow:getComputedStyle(p).flexWrap}}")
                    check(f'[{w}px] Spa: search first, filters on one scrollable row, compact', f['searchFirst'] and f['pillsRow'] == 'nowrap' and f['bar'] < 190, f)
        except Exception as e:
            check(f'[{w}px] search checks completed', False, str(e).splitlines()[0][:110])
        c.close()
    br.close()
print(f'\n{sum(res)}/{len(res)} passed'); os._exit(0 if all(res) else 1)
