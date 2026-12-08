/* Quiet theme manager: light / dark / auto (follows the device). Persisted per browser.
   An inline snippet in <head> applies the saved theme before first paint (no flash).
   Storage: localStorage['nh-theme'] = 'light' | 'dark'   (missing = Auto) */
(function () {
  var KEY = 'nh-theme';
  var mq = window.matchMedia ? matchMedia('(prefers-color-scheme: dark)') : null;
  function saved() { try { var t = localStorage.getItem(KEY); return t === 'light' || t === 'dark' ? t : null; } catch (e) { return null; } }
  function resolved() { return saved() || (mq && mq.matches ? 'dark' : 'light'); }
  function current() { return document.documentElement.getAttribute('data-theme') || 'light'; }
  function paint(theme) {
    var de = document.documentElement;
    de.setAttribute('data-theme', theme); de.setAttribute('data-bs-theme', theme);
    var pref = saved() || 'system';
    document.querySelectorAll('[data-theme-set]').forEach(function (b) {
      var v = b.getAttribute('data-theme-set'), on = v === pref || (pref === 'system' && v === 'system') || (!document.querySelector('[data-theme-set="system"]') && v === theme);
      b.classList.toggle('on', on); b.setAttribute('aria-pressed', on ? 'true' : 'false');
    });
    var m = document.querySelector('meta[name="theme-color"]');
    if (m) m.setAttribute('content', theme === 'dark' ? '#1B1410' : '#F7F2EA');
    document.dispatchEvent(new CustomEvent('themechange', { detail: { theme: theme, preference: pref } }));
  }
  function set(choice) {
    try { if (choice === 'system') localStorage.removeItem(KEY); else localStorage.setItem(KEY, choice); } catch (e) {}
    paint(resolved());
  }
  window.QuietTheme = { get: current, preference: function () { return saved() || 'system'; }, set: set,
    toggle: function () { set(current() === 'dark' ? 'light' : 'dark'); } };
  document.addEventListener('DOMContentLoaded', function () {
    paint(resolved());
    document.addEventListener('click', function (e) {
      var b = e.target.closest && e.target.closest('[data-theme-set]'); if (b) set(b.getAttribute('data-theme-set'));
    });
    if (mq) (mq.addEventListener ? mq.addEventListener.bind(mq, 'change') : mq.addListener.bind(mq))(function () { if (!saved()) paint(resolved()); });
    window.addEventListener('storage', function (e) { if (e.key === KEY) paint(resolved()); }); // keep tabs in sync
    document.addEventListener('keydown', function (e) {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') { var s = document.getElementById('topbarSearch'); if (s) { e.preventDefault(); document.dispatchEvent(new CustomEvent('quiet:search')); s.focus(); } }
    });
  });
})();
