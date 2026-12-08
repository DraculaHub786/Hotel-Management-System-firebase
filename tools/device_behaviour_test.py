#!/usr/bin/env python3
"""Live behaviour tests for the responsive shell (drawer, rotation, theme, search, logout, tables, shift).
   python tools/device_behaviour_test.py [--base http://127.0.0.1:5000]      exit code 1 on any failure"""
import argparse, importlib, os, subprocess, sys, time, urllib.request, pathlib

__test__ = False
UA = 'Mozilla/5.0 (Linux; Android 13; Mobile) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Mobile Safari/537.36'
res = []
def check(name, ok, extra=''): res.append(ok); print(('PASS ' if ok else 'FAIL ') + name + (f'  [{extra}]' if extra and not ok else ''))
def login(pg, base, email):
    pg.goto(base + '/login'); pg.fill('#email', email); pg.fill('#password', 'Hotel@123'); pg.click('#btnSignIn')
    try: pg.wait_for_url(lambda u: '/login' not in u, timeout=8000)
    except Exception: pass
def main():
    ap = argparse.ArgumentParser(); ap.add_argument('--base'); a = ap.parse_args(); root = pathlib.Path(__file__).resolve().parent.parent; srv = None; base = a.base
    if not base:
        base = 'http://127.0.0.1:5058'; srv = subprocess.Popen([sys.executable, 'app.py'], cwd=root, env=dict(os.environ, FLASK_ENV='development', PORT='5058'), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(120):
            try: urllib.request.urlopen(base + '/login', timeout=2); break
            except Exception: time.sleep(1)
    route = None
    try: sys.path.insert(0, str(root / 'tools')); route = __import__('device_route').handle
    except Exception: pass
    try:
        sync_playwright = importlib.import_module('playwright.sync_api').sync_playwright
    except ImportError:
        sys.exit('Playwright is not installed. Run: pip install playwright && playwright install chromium')
    with sync_playwright() as p:
        br = p.chromium.launch()
        def ctx(w, h, **kw):
            c = br.new_context(viewport={'width': w, 'height': h}, device_scale_factor=2, is_mobile=True, has_touch=True, user_agent=UA, **kw)
            if route: c.route('**/*', route)
            c.add_init_script("try{localStorage.setItem('cookieConsent','accepted')}catch(e){}"); return c
        # ---------- guest on a 360x800 phone ----------
        c = ctx(360, 800); pg = c.new_page(); login(pg, base, 'user@nur-e-haya.com'); pg.goto(base + '/dashboard'); pg.wait_for_timeout(900)
        vis = lambda sel: pg.evaluate("(s)=>{const e=document.querySelector(s);if(!e)return false;const r=e.getBoundingClientRect(),c=getComputedStyle(e);return r.width>0&&r.height>0&&c.visibility!=='hidden'&&c.display!=='none'&&r.right>0&&r.left<innerWidth}", sel)
        check('phone: drawer closed by default', not vis('#appSidebar'))
        check('phone 360px: html data-vp=sm and orient=portrait', pg.evaluate("document.documentElement.dataset.vp")=='sm' and pg.evaluate("document.documentElement.dataset.orient")=='portrait')
        pg.click('[data-toggle-sidebar]'); pg.wait_for_timeout(500)
        check('drawer opens', vis('#appSidebar')); check('aria-expanded=true', pg.get_attribute('[data-toggle-sidebar]', 'aria-expanded') == 'true')
        check('backdrop shown', vis('#sidebarBackdrop')); check('page scroll locked', pg.evaluate("document.documentElement.classList.contains('q-lock')"))
        check('focus moved into drawer', pg.evaluate("!!document.activeElement.closest('#appSidebar')"))
        check('logout visible inside drawer and inside viewport', pg.evaluate("(()=>{const e=document.querySelector('#appSidebar [data-logout]');const r=e.getBoundingClientRect();return r.bottom<=innerHeight&&r.top>=0&&r.right<=innerWidth})()"))
        for _ in range(40): pg.keyboard.press('Tab')
        check('Tab cycles focus inside open drawer (focus trap)', pg.evaluate("!!document.activeElement.closest('#appSidebar')"))
        pg.keyboard.press('Escape'); pg.wait_for_timeout(450)
        check('Esc closes drawer', not vis('#appSidebar')); check('focus returns to menu button', pg.evaluate("document.activeElement.hasAttribute('data-toggle-sidebar')"))
        pg.click('[data-toggle-sidebar]'); pg.wait_for_timeout(450); pg.click('#sidebarBackdrop', position={'x': 340, 'y': 400}); pg.wait_for_timeout(450)
        check('backdrop tap closes drawer', not vis('#appSidebar'))
        pg.click('[data-toggle-sidebar]'); pg.wait_for_timeout(450); pg.set_viewport_size({'width': 800, 'height': 360}); pg.wait_for_timeout(500)
        check('rotate to landscape: attributes update live', pg.evaluate("document.documentElement.dataset.orient")=='landscape' and pg.evaluate("document.documentElement.dataset.short")=='true')
        check('rotate with menu open: drawer state resets, scroll unlocked', not pg.evaluate("document.documentElement.classList.contains('q-lock')"))
        check('landscape: topbar controls inside viewport', pg.evaluate("[...document.querySelectorAll('.q-top > *')].filter(e=>e.offsetParent&&e.getBoundingClientRect().right>innerWidth+1).length===0"))
        pg.set_viewport_size({'width': 360, 'height': 800}); pg.wait_for_timeout(400)
        # theme
        pg.click('#acctBtn'); pg.wait_for_timeout(300)
        check('account menu shows theme choices on phone', vis('.q-acct-menu [data-theme-set="dark"]'))
        pg.click('.q-acct-menu [data-theme-set="dark"]'); pg.wait_for_timeout(250)
        check('theme -> dark applied + saved', pg.evaluate("document.documentElement.dataset.theme")=='dark' and pg.evaluate("localStorage.getItem('nh-theme')")=='dark')
        pg.click('.q-acct-menu [data-theme-set="light"]'); pg.wait_for_timeout(250)
        check('theme -> light applied', pg.evaluate("document.documentElement.dataset.theme")=='light')
        pg.emulate_media(color_scheme='dark'); pg.click('.q-acct-menu [data-theme-set="system"]'); pg.wait_for_timeout(300)
        check('Auto follows device (dark) and clears saved choice', pg.evaluate("document.documentElement.dataset.theme")=='dark' and pg.evaluate("localStorage.getItem('nh-theme')")is None)
        pg.emulate_media(color_scheme='light'); pg.wait_for_timeout(300)
        check('Auto reacts live when device theme changes', pg.evaluate("document.documentElement.dataset.theme")=='light')
        pg.reload(); pg.wait_for_timeout(600)
        # search
        pg.click('#searchToggle'); pg.wait_for_timeout(300)
        check('search opens and takes focus', vis('#qSearch') and pg.evaluate("document.activeElement.id")=='topbarSearch')
        pg.keyboard.press('Escape'); pg.wait_for_timeout(250); check('Esc closes search', not vis('#qSearch'))
        # logout
        pg.click('#acctBtn'); pg.wait_for_timeout(300); pg.click('.q-acct-menu [data-logout]'); pg.wait_for_timeout(1500)
        check('logout from account menu works', '/login' in pg.url or pg.url.rstrip('/').endswith(base.split('//')[1]) or pg.evaluate("!document.querySelector('#acctBtn')"), pg.url); c.close()
        # ---------- staff on a phone ----------
        c = ctx(393, 851); pg = c.new_page(); login(pg, base, 'frontdesk@nur-e-haya.com'); pg.goto(base + '/staff/front-desk'); pg.wait_for_timeout(1000)
        check('staff phone: tables are wrapped in a scrollable region', pg.evaluate("document.querySelectorAll('.q-tablewrap[role=region][tabindex=\"0\"]').length")>=1)
        pg.click('#acctBtn'); pg.wait_for_timeout(300)
        check('staff phone: clock in/out reachable (hidden on phones before)', vis('.q-acct-menu .js-shift-btn'))
        before = pg.inner_text('.q-acct-menu .js-shift-btn'); pg.click('.q-acct-menu .js-shift-btn'); pg.wait_for_timeout(300)
        check('staff phone: shift toggle works', pg.inner_text('.q-acct-menu .js-shift-btn') != before)
        # live resize to desktop
        pg.keyboard.press('Escape'); pg.set_viewport_size({'width': 1280, 'height': 800}); pg.wait_for_timeout(500)
        check('resize to desktop: sidebar static, menu button hidden', vis('#appSidebar') and not vis('[data-toggle-sidebar]') and pg.evaluate("document.documentElement.dataset.vp")=='xl')
        pg.set_viewport_size({'width': 900, 'height': 700}); pg.wait_for_timeout(400)
        check('tablet width: icon rail keeps link names for screen readers', pg.evaluate("[...document.querySelectorAll('.q-nav a')].every(a=>a.textContent.trim().length>0&&a.title)"))
        c.close(); br.close()
    if srv: srv.terminate()
    print(f'\n{sum(res)}/{len(res)} passed'); sys.exit(0 if all(res) else 1)
if __name__ == '__main__': main()
