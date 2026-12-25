(() => {
  for (const dialog of document.querySelectorAll('.profile dialog')) {
    dialog.addEventListener('close', () => dialog.querySelector('form')?.reset());
  }
  const form = document.querySelector('#weights');
  if (!form) return;

  const tabs = [...form.querySelectorAll('[role=tab]')];
  function selectTab(selected) {
    for (const tab of tabs) {
      const current = tab === selected;
      tab.tabIndex = current ? 0 : -1;
      tab.setAttribute('aria-selected', String(current));
      document.getElementById(tab.getAttribute('aria-controls')).hidden = !current;
    }
  }
  tabs.forEach((tab, index) => {
    tab.addEventListener('click', () => selectTab(tab));
    tab.addEventListener('keydown', event => {
      const next = {
        ArrowLeft: (index + tabs.length - 1) % tabs.length,
        ArrowRight: (index + 1) % tabs.length,
        Home: 0, End: tabs.length - 1,
      }[event.key];
      if (next === undefined) return;
      event.preventDefault();
      selectTab(tabs[next]);
      tabs[next].focus();
    });
  });

  const fields = [...form.querySelectorAll('input[type=number]')];
  const changes = form.querySelector('#changes');
  const save = form.querySelector('.primary');
  const reset = form.querySelector('[type=reset]');
  function warn(event) {
    event.preventDefault();
    event.returnValue = true;
  }
  function update() {
    const count = fields.filter(field => field.valueAsNumber !== Number(field.defaultValue)).length;
    const allZero = fields.every(field => field.valueAsNumber === 0);
    save.disabled = !count || allZero;
    reset.disabled = !count;
    changes.classList.toggle('unsaved', count > 0);
    changes.textContent = allZero ? 'Set a nonzero weight' : count ?
      count + (count === 1 ? ' change' : ' changes') : 'No changes';
    if (count) window.addEventListener('beforeunload', warn);
    else window.removeEventListener('beforeunload', warn);
  }

  // Preserve exact stored values, using the slider as a visual approximation.
  function sync(field) {
    if (!field.validity.valid) return;
    const range = field.closest('.weight').querySelector('input[type=range]');
    range.value = field.value;
    const end = range.valueAsNumber / Number(range.max) * 50 + 50;
    range.style.setProperty('--start', Math.min(50, end) + '%');
    range.style.setProperty('--end', Math.max(50, end) + '%');
    range.classList.toggle('neutral', end === 50);
  }
  if (!save) { fields.forEach(sync); return; }
  for (const field of fields) {
    const row = field.closest('.weight');
    const range = row.querySelector('input[type=range]');
    range.addEventListener('input', () => {
      field.value = range.value;
    });
    row.addEventListener('input', () => {
      sync(field);
      update();
    });
    for (const button of row.querySelectorAll('[data-step]')) {
      button.addEventListener('click', () => {
        const value = (field.valueAsNumber || 0) + Number(button.dataset.step) / 10;
        field.value = Math.max(field.min, Math.min(field.max, value)).toFixed(2);
        sync(field);
        update();
      });
    }
    // A hidden tab may contain an invalid manual entry. Reveal the first one
    // before native validation attempts to move focus to it.
    field.addEventListener('invalid', () => {
      if (field === fields.find(input => !input.validity.valid)) {
        selectTab(document.getElementById(field.closest('[role=tabpanel]').getAttribute('aria-labelledby')));
      }
    });
    sync(field);
  }
  update();
  form.addEventListener('reset', event => {
    event.preventDefault();
    if (!save) { fields.forEach(sync); return; }
  for (const field of fields) {
      field.value = field.defaultValue;
      sync(field);
    }
    update();
  });
  form.addEventListener('submit', () => window.removeEventListener('beforeunload', warn));
})();
