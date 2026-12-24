(() => {
  const sort = document.querySelector('.ledger select[name="order"]');
  sort?.addEventListener('change', () => sort.form.requestSubmit());
})();
