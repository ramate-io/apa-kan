(() => {
  const collection = document.querySelector('.catalog .collection');
  if (!collection) return;

  const entries = Array.from(collection.children, node => ({
    node,
    id: node.querySelector('.slug').textContent,
    name: node.querySelector('h2').textContent,
    created: Number(node.dataset.created)
  }));
  const id = document.querySelector('#add-character [name=character_id]');
  id?.addEventListener('input', () => {
    const duplicate = entries.some(entry => entry.id === id.value);
    id.setCustomValidity(duplicate ? 'A character with this ID already exists.' : '');
  });

  const search = document.querySelector('#character-search');
  const sort = document.querySelector('#character-sort');
  const grid = document.querySelector('#character-grid');
  const list = document.querySelector('#character-list');
  const toggle = document.querySelector('#catalog-toggle');
  const empty = document.querySelector('#catalog-no-results');
  const status = document.querySelector('.catalog-footer [role=status]');
  const pages = document.querySelector('#catalog-pages');
  const prev = pages.previousElementSibling;
  const next = pages.nextElementSibling;
  const mobile = matchMedia('(max-width: 600px)');
  // Keep the same selection when returning from an editor via browser Back.
  const saved = history.state?.catalog;
  let page = saved?.page ?? 1;
  search.value = saved?.query ?? '';
  sort.value = saved?.sort ?? 'newest';

  function setView(compact) {
    collection.classList.toggle('compact', compact);
    grid.setAttribute('aria-pressed', !compact);
    list.setAttribute('aria-pressed', compact);
  }

  function showPage(number, moveFocus = false) {
    const size = mobile.matches ? 6 : 12;
    const query = search.value.trim().toLowerCase();
    const matches = entries.filter(entry =>
      entry.name.toLowerCase().includes(query) || entry.id.includes(query)
    );
    const count = Math.ceil(matches.length / size);
    page = Math.max(1, Math.min(number, count));
    const start = (page - 1) * size;
    const visible = matches.slice(start, start + size);
    for (const entry of entries) entry.node.hidden = !visible.includes(entry);
    empty.hidden = matches.length > 0;
    status.textContent = matches.length
      ? `${start + 1}–${start + visible.length} of ${matches.length}`
      : '0 results';

    pages.parentElement.hidden = count <= 1;
    prev.disabled = page === 1;
    next.disabled = page >= count;
    pages.replaceChildren();
    const first = Math.max(1, Math.min(page - 2, count - 4));
    for (let i = first; i <= Math.min(first + 4, count); i++) {
      const button = document.createElement('button');
      button.textContent = i;
      button.setAttribute('aria-label', `Page ${i}`);
      if (i === page) button.setAttribute('aria-current', 'page');
      button.addEventListener('click', () => showPage(i, true));
      pages.append(button);
    }
    if (moveFocus) visible[0]?.node.focus();
    history.replaceState({ catalog: {
      page, query: search.value, sort: sort.value, compact: collection.classList.contains('compact')
    } }, '');
  }

  function sortEntries() {
    const compare = new Intl.Collator('en', { numeric: true, sensitivity: 'base' }).compare;
    entries.sort((a, b) => {
      if (sort.value === 'id') return compare(a.id, b.id);
      if (sort.value === 'newest' && a.created !== b.created) return b.created - a.created;
      const byName = compare(a.name, b.name) || compare(a.id, b.id);
      return sort.value === 'za' ? -byName : byName;
    });
    collection.append(...entries.map(entry => entry.node));
  }

  toggle.addEventListener('click', () => {
    toggle.setAttribute('aria-expanded', toggle.getAttribute('aria-expanded') !== 'true');
  });
  search.addEventListener('input', () => showPage(1));
  empty.querySelector('button').addEventListener('click', () => {
    search.value = '';
    showPage(1);
    search.focus();
  });
  sort.addEventListener('change', () => {
    sortEntries();
    showPage(1);
  });
  grid.addEventListener('click', () => { setView(false); showPage(page); });
  list.addEventListener('click', () => { setView(true); showPage(page); });
  prev.addEventListener('click', () => showPage(page - 1, true));
  next.addEventListener('click', () => showPage(page + 1, true));
  mobile.addEventListener('change', () => showPage(mobile.matches ? page * 2 - 1 : Math.ceil(page / 2)));
  setView(saved?.compact ?? false);
  sortEntries();
  showPage(page);
})();
