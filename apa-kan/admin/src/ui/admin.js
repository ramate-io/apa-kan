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
  document.addEventListener('click', event => {
    if (!event.target.closest('#theme')) return;
    const dark = document.documentElement.classList.toggle('dark');
    document.querySelector('#theme').setAttribute('aria-pressed', String(dark));
    try { localStorage.setItem('ododo-admin-theme', dark ? 'dark' : 'light'); } catch {}
  });
  function expand(open) {
    document.querySelector('#menu')?.setAttribute('aria-expanded', String(open));
    document.querySelector('#navigation')?.classList.toggle('expanded', open);
  }
  document.addEventListener('keydown', event => {
    const menu = document.querySelector('#menu');
    if (event.key === 'Escape' && menu?.getAttribute('aria-expanded') === 'true') {
      expand(false);
      menu.focus();
    }
  });
  document.addEventListener('click', event => {
    const menu = event.target.closest('#menu');
    if (menu) expand(menu.getAttribute('aria-expanded') !== 'true');
    else if (!event.target.closest('header') || event.target.closest('nav a')) expand(false);
    if (event.target.closest('a[href="/logout"]') && typeof BroadcastChannel==='function') {
      const channel = new BroadcastChannel('ododo-admin-lock');
      channel.postMessage('lock');
      channel.close();
    }
  });
  document.addEventListener('click', event => {
    const reveal = event.target.closest('#reveal');
    if (!reveal) return;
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
