(() => {
  const tau = document.querySelector('#tau');
  if (!tau) return;
  const range = document.querySelector('#range');
  const review = document.querySelector('#review');
  const changed = () => Number(tau.value) !== Number(tau.defaultValue) || !tau.validity.valid;
  function syncThreshold() {
    const dirty = changed();
    if (tau.validity.valid) range.value = tau.value;
    if (review) {
      review.disabled = dirty;
      document.querySelector('#save-first').hidden = !dirty;
    }
    document.querySelector('#undo').hidden = !dirty;
    range.style.setProperty('--progress', range.value * 100 + '%');
  }
  tau.oninput = syncThreshold;
  range.oninput = () => { tau.value = range.value; syncThreshold(); };
  document.querySelector('#lower').onclick = () => { tau.stepDown(); syncThreshold(); };
  document.querySelector('#raise').onclick = () => { tau.stepUp(); syncThreshold(); };
  document.querySelector('#config').onreset = () => requestAnimationFrame(syncThreshold);
  syncThreshold();
})();
