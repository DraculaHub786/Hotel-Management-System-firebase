#!/usr/bin/env python3
"""Sweep hard-coded gold/navy colours in templates and map them to Quiet design tokens.

Usage:  python tools/migrate_colors.py            # rewrite templates in place
        python tools/migrate_colors.py --dry-run  # only report
Safe to re-run (idempotent). Review with `git diff templates/`.
Skips base.html (already migrated) — pass --include-all to touch every file.
"""
import re, sys, pathlib
ROOT = pathlib.Path(__file__).resolve().parent.parent / 'templates'
SKIP = {'base.html'}

HEX = {
 # gold -> teal
 '#d4af37':'var(--teal)','#f3d87f':'var(--teal)','#f7df8b':'var(--teal)','#e2be4a':'var(--teal)','#ffd700':'var(--warn)',
 '#b8860b':'var(--teal-deep)','#b8941f':'var(--teal-deep)','#c49413':'var(--teal-deep)',
 # creams (text on dark) -> text tokens
 '#fff9e6':'var(--text)','#e8dfc1':'var(--text)','#e6dfd3':'var(--text)','#bda568':'var(--text-2)',
 '#cbd5e0':'var(--text-2)','#cbd5e1':'var(--text-2)','#9c9281':'var(--text-2)','#a0aec0':'var(--text-2)','#c4baa7':'var(--text-2)',
 '#a9a08e':'var(--text-2)','#94a3b8':'var(--text-2)','#bfaea2':'var(--text-2)','#bcaea2':'var(--text-2)','#e0e0e0':'var(--text)',
 # navy surfaces -> surfaces
 '#0b1320':'var(--bg)','#09101c':'var(--bg)','#0a0a0a':'var(--bg)','#0f1a2a':'var(--surface)','#101c2e':'var(--surface)',
 '#162236':'var(--surface)','#17263c':'var(--surface)','#111e30':'var(--surface)','#20344f':'var(--surface-2)',
 # status / accent colours -> muted semantic tokens
 '#2ee59d':'var(--teal)','#008670':'var(--teal)',
 '#f59e0b':'var(--warn)','#ff8c00':'var(--warn)','#ff9800':'var(--warn)','#fbbc05':'var(--warn)',
 '#c70039':'var(--bad)','#ff6b6b':'var(--bad)',
 '#4285f4':'var(--clay)','#38bdf8':'var(--clay)','#8ab4f8':'var(--clay)','#3b82f6':'var(--clay)','#2196f3':'var(--clay)','#104e8b':'var(--clay)',
 '#bca1ff':'var(--clay)','#f472b6':'var(--clay)',
 '#6875f5':'var(--clay)','#a47cf3':'var(--clay)','#34a853':'var(--teal)','#ef4444':'var(--bad)','#fc8181':'var(--bad)','#ff7b92':'var(--bad)','#ff5e7e':'var(--bad)',
 '#e2e8f0':'var(--text)','#b0b0b0':'var(--text-2)','#2a2a2a':'var(--surface-2)','#1a1a1a':'var(--bg)',
}
RGB = {  # (r,g,b) -> token
 (212,175,55):'var(--teal)',(46,229,157):'var(--teal)',(0,134,112):'var(--teal)',
 (22,34,54):'var(--surface)',(15,26,42):'var(--surface)',(16,28,46):'var(--surface)',(11,19,32):'var(--surface)',
 (10,18,30):'var(--surface)',(16,26,42):'var(--surface)',
 (255,255,255):'var(--text)',
 (245,158,11):'var(--warn)',(199,0,57):'var(--bad)',(255,107,107):'var(--bad)',
 (66,133,244):'var(--clay)',(56,189,248):'var(--clay)',(59,130,246):'var(--clay)',(16,78,139):'var(--clay)',(102,126,234):'var(--clay)',
}
hex_re = re.compile(r'#(?:[0-9a-fA-F]{6})\b')
rgba_re = re.compile(r'rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*(?:,\s*([0-9.]+)\s*)?\)')
white_text_re = re.compile(r'(color\s*:\s*)(#fff(?:fff)?)\b', re.I)

def sub_rgba(m):
    key = (int(m.group(1)), int(m.group(2)), int(m.group(3)))
    tok = RGB.get(key)
    if not tok: return m.group(0)
    a = m.group(4)
    pct = 100 if a is None else round(float(a) * 100, 1)
    pct = int(pct) if float(pct).is_integer() else pct
    return f'color-mix(in srgb, {tok} {pct}%, transparent)' if pct < 100 else tok

def migrate(text):
    text = white_text_re.sub(lambda m: m.group(1) + 'var(--text)', text)
    text = hex_re.sub(lambda m: HEX.get(m.group(0).lower(), m.group(0)), text)
    return rgba_re.sub(sub_rgba, text)

if __name__ == '__main__':
    dry = '--dry-run' in sys.argv; skip = set() if '--include-all' in sys.argv else SKIP
    changed = 0
    for p in sorted(ROOT.rglob('*.html')):
        if p.name in skip: continue
        src = p.read_text(encoding='utf-8'); out = migrate(src)
        if out != src:
            changed += 1; print(('would update ' if dry else 'updated ') + str(p.relative_to(ROOT.parent)))
            if not dry: p.write_text(out, encoding='utf-8')
    print(f'{changed} template(s) {"would change" if dry else "changed"}.')
