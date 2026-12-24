// Apply the preference before first paint. Only the theme is persisted here.
const systemDark = matchMedia('(prefers-color-scheme: dark)');
function applyTheme() {
  let dark = systemDark.matches;
  try {
    const preference = localStorage.getItem('ododo-admin-theme');
    if (preference) dark = preference === 'dark';
  } catch { /* Browser storage may be restricted. */ }
  document.documentElement.classList.toggle('dark', dark);
  document.querySelector('#theme')?.setAttribute('aria-pressed', String(dark));
}
applyTheme();
systemDark.addEventListener('change', applyTheme);
window.addEventListener('storage', applyTheme);
document.addEventListener('DOMContentLoaded', () => {
  applyTheme();
  document.querySelector('#theme').addEventListener('click', event => {
    const dark = document.documentElement.classList.toggle('dark');
    event.currentTarget.setAttribute('aria-pressed', String(dark));
    try { localStorage.setItem('ododo-admin-theme', dark ? 'dark' : 'light'); } catch {}
  });
  const menu = document.querySelector('#menu');
  function expand(open) {
    menu.setAttribute('aria-expanded', String(open));
    document.querySelector('#navigation').classList.toggle('expanded', open);
  }
  if (menu) {
    menu.addEventListener('click', () => expand(menu.getAttribute('aria-expanded') !== 'true'));
    document.addEventListener('keydown', event => {
      if (event.key === 'Escape' && menu.getAttribute('aria-expanded') === 'true') {
        expand(false);
        menu.focus();
      }
    });
    document.addEventListener('click', event => {
      if (!event.target.closest('header')) expand(false);
    });
  }
  const reveal = document.querySelector('#reveal');
  reveal?.addEventListener('click', () => {
    const key = document.querySelector('#seed_hex');
    key.type = key.type === 'password' ? 'text' : 'password';
    reveal.setAttribute('aria-pressed', String(key.type === 'text'));
  });
  let timer;
  document.addEventListener('click', async event => {
    const button = event.target.closest('[data-open],[data-close],[data-copy]');
    if (!button) return;
    const {open, copy, close} = button.dataset;
    if (open) document.getElementById(open).showModal();
    if (close !== undefined) button.closest('dialog').close();
    if (copy) {
      const feedback = document.querySelector('#notice');
      // A modal sits above the rest of the page, including live regions.
      (button.closest('dialog') || document.body).append(feedback);
      try {
        await navigator.clipboard.writeText(copy);
        feedback.textContent = 'ID copied';
      } catch {
        window.prompt('Copy this ID', copy);
      }
      clearTimeout(timer);
      timer = setTimeout(() => { feedback.textContent = ''; }, 2400);
    }
  });
});
