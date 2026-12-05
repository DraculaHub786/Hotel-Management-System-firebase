/* Quiet theme manager — light / dark, persisted, follows OS until the user chooses.
   An inline snippet in <head> applies the saved theme before first paint (no flash). */
(function () {
  var KEY = 'nh-theme';
  function systemTheme() { return window.matchMedia && matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'; }
  function current() { return document.documentElement.getAttribute('data-theme') || 'light'; }
  function apply(theme) {
    document.documentElement.setAttribute('data-theme', theme);
    document.documentElement.setAttribute('data-bs-theme', theme);
    document.querySelectorAll('[data-theme-set]').forEach(function (b) {
      b.classList.toggle('on', b.getAttribute('data-theme-set') === theme);
      b.setAttribute('aria-pressed', b.getAttribute('data-theme-set') === theme);
    });
    var m = document.querySelector('meta[name="theme-color"]');
    if (m) m.setAttribute('content', theme === 'dark' ? '#1B1410' : '#F7F2EA');
    document.dispatchEvent(new CustomEvent('themechange', { detail: { theme: theme } }));
  }
  function set(theme, persist) {
    if (persist !== false) { try { localStorage.setItem(KEY, theme); } catch (e) {} }
    apply(theme);
  }
  window.QuietTheme = { get: current, set: function (t) { set(t, true); }, toggle: function () { set(current() === 'dark' ? 'light' : 'dark', true); } };
  document.addEventListener('DOMContentLoaded', function () {
    apply(current());
    document.querySelectorAll('[data-theme-set]').forEach(function (b) {
      b.addEventListener('click', function () { set(b.getAttribute('data-theme-set'), true); });
    });
    // Follow the OS only while the user has not picked a theme.
    if (window.matchMedia) matchMedia('(prefers-color-scheme: dark)').addEventListener('change', function (e) {
      var saved = null; try { saved = localStorage.getItem(KEY); } catch (x) {}
      if (!saved) apply(e.matches ? 'dark' : 'light');
    });
    // Sidebar (mobile) + ⌘K / Ctrl+K focuses search
    var side = document.getElementById('appSidebar');
    document.querySelectorAll('[data-toggle-sidebar]').forEach(function (b) { b.addEventListener('click', function () { side && side.classList.toggle('show'); }); });
    document.addEventListener('keydown', function (e) {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') { var s = document.getElementById('topbarSearch'); if (s) { e.preventDefault(); s.focus(); } }
    });
  });
})();
