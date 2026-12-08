# Sandbox helper: serve CDN assets from node_modules when the machine has no internet. Not needed in normal use.
import os, re
NM = os.environ.get('NM', '/home/claude/design/node_modules'); IMG = '/home/claude/design/img'
MAP = {'bootstrap.min.css': f'{NM}/bootstrap/dist/css/bootstrap.min.css', 'bootstrap.bundle.min.js': f'{NM}/bootstrap/dist/js/bootstrap.bundle.min.js', 'all.min.css': f'{NM}/@fortawesome/fontawesome-free/css/all.min.css'}
n = [0]
def handle(route):
    u = route.request.url
    for k, v in MAP.items():
        if u.endswith(k): return route.fulfill(path=v)
    m = re.search(r'webfonts/([^?]+)', u)
    if m and os.path.exists(f'{NM}/@fortawesome/fontawesome-free/webfonts/{m.group(1)}'): return route.fulfill(path=f'{NM}/@fortawesome/fontawesome-free/webfonts/{m.group(1)}')
    if 'images.unsplash.com' in u:
        n[0] += 1; return route.fulfill(path=f"{IMG}/{['luxury','suite','double','single'][n[0]%4]}.jpg", content_type='image/jpeg')
    if '127.0.0.1' in u or 'localhost' in u: return route.continue_()
    return route.abort()
