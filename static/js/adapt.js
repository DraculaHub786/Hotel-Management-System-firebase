/* Quiet device adaptation: reacts live to screen size, orientation, foldables, on-screen keyboard,
   input mode (touch vs mouse) and user preferences. No UA sniffing: everything is measured.

   Sets on <html>:  data-vp = xs | sm | md | lg | xl     data-orient = portrait | landscape
                    data-short = true (height <= 500px)  data-touch = true | false   data-fold = true (2 screens)
   CSS vars:        --app-h (visible height in px)  --kb (on-screen keyboard height in px)
   Also: accessible slide-over menu, collapsible search, scrollable tables.  */
(function () {
  'use strict';
  var de = document.documentElement, $ = function (s, r) { return (r || document).querySelector(s); }, $$ = function (s, r) { return Array.prototype.slice.call((r || document).querySelectorAll(s)); };
  var timer, PHONE = 768;

  /* ---------- 1. live viewport model ---------- */
  function measure() {
    var w = window.innerWidth, h = window.innerHeight, vv = window.visualViewport;
    de.setAttribute('data-vp', w < 360 ? 'xs' : w < 576 ? 'sm' : w <= PHONE ? 'md' : w <= 1024 ? 'lg' : 'xl');
    de.setAttribute('data-orient', w > h ? 'landscape' : 'portrait');
    de.setAttribute('data-short', h <= 500 ? 'true' : 'false');
    de.setAttribute('data-touch', matchMedia('(pointer: coarse)').matches ? 'true' : 'false');
    de.setAttribute('data-fold', matchMedia('(horizontal-viewport-segments: 2), (vertical-viewport-segments: 2)').matches ? 'true' : 'false');
    de.style.setProperty('--app-h', (vv ? vv.height : h) + 'px');
    var kb = vv ? Math.max(0, Math.round(h - vv.height - vv.offsetTop)) : 0;
    de.style.setProperty('--kb', (kb > 120 ? kb : 0) + 'px');           // > 120px means a software keyboard is open
    if (w > PHONE && drawerOpen()) closeDrawer(false);                  // rotated / unfolded to a wide layout
  }
  function schedule() { clearTimeout(timer); timer = setTimeout(measure, 60); }
  ['resize', 'orientationchange'].forEach(function (ev) { window.addEventListener(ev, schedule, { passive: true }); });
  if (window.visualViewport) { visualViewport.addEventListener('resize', schedule); visualViewport.addEventListener('scroll', schedule); }
  ['(pointer: coarse)', '(horizontal-viewport-segments: 2)'].forEach(function (q) { try { var m = matchMedia(q); (m.addEventListener ? m.addEventListener.bind(m, 'change') : m.addListener.bind(m))(schedule); } catch (e) {} });
  measure();

  /* ---------- 2. slide-over menu (phones) ---------- */
  var side, backdrop, openers, lastFocus;
  function drawerOpen() { return side && side.classList.contains('show'); }
  function setExpanded(v) { (openers || []).forEach(function (b) { b.setAttribute('aria-expanded', v ? 'true' : 'false'); b.setAttribute('aria-label', v ? 'Close menu' : 'Open menu'); }); }
  function openDrawer() {
    if (!side || window.innerWidth > PHONE) return;
    lastFocus = document.activeElement; side.classList.add('show'); backdrop.hidden = false;
    requestAnimationFrame(function () { backdrop.classList.add('show'); });
    de.classList.add('q-lock'); setExpanded(true);
    var main = $('.q-main'); if (main && 'inert' in main) main.inert = true;
    var first = $('.q-nav a.on', side) || $('.q-nav a', side); if (first) first.focus({ preventScroll: true });
  }
  function closeDrawer(restore) {
    if (!side) return; side.classList.remove('show'); backdrop.classList.remove('show');
    setTimeout(function () { if (!drawerOpen()) backdrop.hidden = true; }, 250);
    de.classList.remove('q-lock'); setExpanded(false);
    var main = $('.q-main'); if (main && 'inert' in main) main.inert = false;
    if (restore !== false && lastFocus && lastFocus.focus) lastFocus.focus({ preventScroll: true });
  }
  function initDrawer() {
    side = $('#appSidebar'); backdrop = $('#sidebarBackdrop'); if (!side || !backdrop) return;
    openers = $$('[data-toggle-sidebar]');
    openers.forEach(function (b) { b.addEventListener('click', function () { drawerOpen() ? closeDrawer() : openDrawer(); }); });
    $$('[data-close-sidebar]').forEach(function (b) { b.addEventListener('click', function () { closeDrawer(); }); });
    backdrop.addEventListener('click', function () { closeDrawer(); });
    $$('.q-nav a', side).forEach(function (a) { a.addEventListener('click', function () { closeDrawer(false); }); });
    document.addEventListener('keydown', function (e) {
      if (!drawerOpen()) return;
      if (e.key === 'Escape') { e.preventDefault(); closeDrawer(); return; }
      if (e.key === 'Tab') {                                            // keep focus inside the open menu
        var f = $$('a[href],button:not([disabled])', side).filter(function (x) { return x.offsetParent !== null; });
        if (!f.length) return; var a = f[0], z = f[f.length - 1];
        if (e.shiftKey && document.activeElement === a) { e.preventDefault(); z.focus(); } else if (!e.shiftKey && document.activeElement === z) { e.preventDefault(); a.focus(); }
      }
    });
    // swipe left to close
    var x0 = null; side.addEventListener('touchstart', function (e) { x0 = e.touches[0].clientX; }, { passive: true });
    side.addEventListener('touchend', function (e) { if (x0 !== null && x0 - e.changedTouches[0].clientX > 60) closeDrawer(); x0 = null; }, { passive: true });
    window.toggleMobileSidebar = function () { drawerOpen() ? closeDrawer() : openDrawer(); };   // keeps the old global working
  }

  /* ---------- 3. collapsible search (phones) ---------- */
  function initSearch() {
    var btn = $('#searchToggle'), box = $('#qSearch'), top = $('#qTop'), input = $('#topbarSearch'); if (!btn || !box || !top) return;
    function set(v) { top.classList.toggle('searching', v); btn.setAttribute('aria-expanded', v ? 'true' : 'false'); if (v && input) input.focus(); }
    btn.addEventListener('click', function () { set(!top.classList.contains('searching')); });
    if (input) { input.addEventListener('keydown', function (e) { if (e.key === 'Escape') { set(false); btn.focus(); } });
      input.addEventListener('blur', function () { setTimeout(function () { if (window.innerWidth <= PHONE && !input.value) set(false); }, 150); }); }
    document.addEventListener('quiet:search', function () { if (window.innerWidth <= PHONE) set(true); });
  }

  /* ---------- 4. tables never clip: wrap in a keyboard-scrollable region ---------- */
  var SKIP = '.table-responsive,.q-tablewrap,.app-table-container,.nh-table-container,[data-no-wrap]';
  function wrapTables(root) {
    $$('table', root || document).forEach(function (t) {
      if (t.closest(SKIP) || t.closest('.stacked-cards-view') || t.dataset.qWrapped) return;
      t.dataset.qWrapped = '1';
      var w = document.createElement('div'); w.className = 'q-tablewrap'; w.tabIndex = 0; w.setAttribute('role', 'region');
      w.setAttribute('aria-label', (t.getAttribute('aria-label') || (t.caption && t.caption.textContent) || 'Data table') + ' (scrollable)');
      t.parentNode.insertBefore(w, t); w.appendChild(t);
    });
  }
  function initTables() {
    wrapTables(); var pending = false, c = $('.q-content'); if (!c || !window.MutationObserver) return;
    new MutationObserver(function () { if (pending) return; pending = true; requestAnimationFrame(function () { pending = false; wrapTables(c); }); }).observe(c, { childList: true, subtree: true });
  }

  /* ---------- 5. keep focused inputs visible above the keyboard ---------- */
  function initKeyboard() {
    document.addEventListener('focusin', function (e) {
      var t = e.target; if (!t.matches || !t.matches('input,textarea,select,[contenteditable]')) return;
      setTimeout(function () { if (t.scrollIntoView && document.activeElement === t) t.scrollIntoView({ block: 'center', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' }); }, 300);
    });
  }

  document.addEventListener('DOMContentLoaded', function () { measure(); initDrawer(); initSearch(); initTables(); initKeyboard(); });
})();
