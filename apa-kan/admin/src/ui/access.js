(() => {
  const filters = document.querySelector('.tools');
  if (filters) {
    const search = filters.querySelector('input');
    const [type, range] = filters.querySelectorAll('select');
    const toggle = document.querySelector('#access-filter');
    const lookup = document.querySelector('#lookup');
    const empty = document.querySelector('main .empty');
    const status = document.querySelector('footer [role=status]');
    const entries = Array.from(document.querySelectorAll('.entry'));
    const events = Array.from(document.querySelectorAll('.event'));
    const headings = document.querySelectorAll('.history h3');
    const query = () => search.value.trim().toLowerCase();
    const fullID = () => /^[a-f0-9]{64}$/.test(query());

    function filter() {
      const needle = query();
      if (lookup) {
        lookup.hidden = !fullID();
        let count = 0;
        for (const row of entries) {
          let match = false;
          for (const role of row.querySelectorAll('.role')) {
            const show = !match && row.dataset.id.includes(needle)
              && (!type.value || type.value === role.dataset.role)
              && (!range.value || range.value === role.dataset.expiry);
            // Each role is followed by its scope, issuer and expiry cells.
            let cell = role;
            for (let i = 0; i < 4; i++, cell = cell.nextElementSibling) cell.hidden = !show;
            if (show) match = true;
          }
          row.hidden = !match;
          if (match) count++;
        }
        status.textContent = count === 1 ? '1 account' : count + ' accounts';
        empty.hidden = count > 0;
      } else {
        const since = Number(filters.dataset.now) - Number(range.value) * 86400;
        for (const event of events) {
          event.hidden = !event.textContent.toLowerCase().includes(needle)
            || (!!type.value && event.dataset.kind !== type.value)
            || (!!range.value && Number(event.dataset.at) < since);
        }
        for (const heading of headings) {
          let next = heading.nextElementSibling;
          while (next?.matches('.event[hidden]')) next = next.nextElementSibling;
          heading.hidden = !next?.matches('.event');
        }
        empty.hidden = events.some(event => !event.hidden);
      }
    }
    filters.addEventListener('submit', event => {
      if (!lookup || !fullID()) event.preventDefault();
      else search.value = query();
    });
    filters.addEventListener('input', filter);
    toggle.addEventListener('click', () => {
      toggle.setAttribute('aria-expanded', toggle.getAttribute('aria-expanded') !== 'true');
    });
    filter();
  }

  const form = document.querySelector('#grant-form');
  if (form) {
    const parent = form.elements.parent;
    const role = form.elements.privilege;
    const character = form.elements.character;
    const one = document.querySelector('#one-character');
    const all = document.querySelector('#all-characters');
    const expires = form.elements.expires;
    const delegate = form.elements.delegable;
    const recipient = form.elements.account;
    const initialID = recipient.value;
    const initialIcon = form.querySelector('.avatar');
    const sections = form.querySelectorAll('[data-preview]');
    const date = seconds => new Date(seconds * 1000).toISOString().slice(0, 10);
    expires.min = date(Number(form.dataset.now));
    function preview() {
      recipient.setCustomValidity(recipient.value.toLowerCase() === recipient.dataset.current
        ? 'Choose another account.' : '');
      if (initialIcon) initialIcon.style.display = initialID === recipient.value ? '' : 'none';
      const {roles, scope, end} = parent.selectedOptions[0].dataset;
      const available = roles?.split(' ');
      for (const option of role.options) {
        option.hidden = option.disabled = !!available && !available.includes(option.value);
      }
      if (role.selectedOptions[0]?.disabled !== false) {
        role.value = Array.from(role.options).find(o => !o.disabled).value;
      }
      const editor = role.value === 'character_editor';
      document.querySelector('#editor-scope').hidden = !editor;
      all.disabled = !!scope;
      if (scope) one.checked = true;
      character.hidden = character.disabled = !editor || !one.checked;
      character.required = !character.disabled;
      for (const option of character.options) {
        option.hidden = option.disabled = !!scope && option.value !== scope;
      }
      if (scope) character.value = scope;
      expires.required = Number(end) > 0;
      // The selected UTC day has to fit entirely within the issuer's grant.
      expires.max = expires.required ? date(Math.min(253402300799, Math.floor(Number(end) / 86400) * 86400 - 1)) : '9999-12-31';
      if (expires.required && !expires.value) expires.value = expires.max;

      for (const section of sections) {
        section.hidden = section.dataset.preview !== role.value;
        if (section.hidden) continue;
        const target = !character.disabled && character.selectedOptions[0]?.dataset;
        const image = section.querySelector('img');
        if (image) {
          image.hidden = !target?.image;
          image.previousElementSibling.style.display = image.hidden ? '' : 'none';
          if (!image.hidden) image.setAttribute('src', target.image);
        }
        section.querySelector('h2').textContent = editor
          ? 'Edit ' + (one.checked ? target?.name || 'one character' : 'all characters')
          : role.selectedOptions[0].textContent;
        const dateText = expires.valueAsDate?.toLocaleDateString('en-GB', {dateStyle:'long', timeZone:'UTC'});
        const ends = dateText ? 'Access ends on ' + dateText + ' at 23:59 UTC.' : 'No expiry.';
        const delegation = delegate.checked ? 'The recipient can delegate this access.' : 'Delegation is off.';
        section.querySelector('.ends').textContent = ends + ' ' + delegation;
      }
    }
    form.addEventListener('input', preview);
    window.addEventListener('pageshow', preview);
    preview();
  }

  // Browsers may restore form fields when returning to a cached review.
  const key = document.querySelector('#sign-form input[name=seed_hex]');
  if (key) window.addEventListener('pageshow', () => { key.value = ''; });
})();
