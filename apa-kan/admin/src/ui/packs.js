// The page posts ordinary form fields. Keep preview values out of the request.
for (const clock of document.querySelectorAll("time[data-unix]")) {
  const instant = new Date(Number(clock.dataset.unix) * 1000);
  clock.textContent = instant.toLocaleString();
}
for (const form of document.querySelectorAll(".packs form")) {
  form.addEventListener("submit", event => {
    if (form.ariaBusy === "true") return event.preventDefault();
    form.ariaBusy = "true";
    for (const button of form.querySelectorAll("button")) button.disabled = true;
  });
  window.addEventListener("pageshow", () => {
    form.ariaBusy = "false";
    for (const button of form.querySelectorAll("button")) button.disabled = false;
  });
}
function fallback(img) {
  if (img.getAttribute("src") !== "/assets/ododo.svg") img.src = "/assets/ododo.svg";
}
document.addEventListener("error", e => {
  if (e.target.classList?.contains("pack-art")) fallback(e.target);
}, true);
for (const img of document.querySelectorAll(".pack-art")) {
  if (img.complete && !img.naturalWidth) fallback(img);
}

const editor = document.querySelector("#pack-editor");
if (editor) {
  const field = name => editor.elements.namedItem(name);
  for (const preset of editor.querySelectorAll("[data-price]")) {
    preset.onclick = () => {
      field("price").value = preset.dataset.price;
      preview();
    };
  }
  function preview() {
    if (field("demo").tagName === "SELECT") {
      editor.querySelector(".preview-use").textContent = field("demo").value === "true"
        ? "Demo tiles stay in the sandbox and cannot enter a match."
        : "These sandbox copies can replace starter tiles in online Head-to-Head on staging only.";
    }
    const art = field("art").value;
    const img = editor.querySelector(".pack-preview > img");
    if (img.dataset.art !== art) {
      img.dataset.art = art;
      img.src = art ? "/proxy/characters/" + encodeURIComponent(art) + "/image" : "/assets/ododo.svg";
    }
    editor.querySelector(".preview-name").textContent = field("name").value || "Untitled pack";
    editor.querySelector(".preview-copy").textContent = field("description").value;
    const raw = field("price").value;
    const [whole, fraction = ""] = raw.split(".");
    const cents = /^\d{1,6}(\.\d{1,2})?$/.test(raw) ? Number(whole + fraction.padEnd(2, "0")) : 0;
    field("price").setCustomValidity(cents >= 50 ? "" : "Enter $0.50 to $999,999.99 with at most two decimals.");
    editor.querySelector(".preview-usd").textContent = cents >= 50 ? "$" + whole + "." + fraction.padEnd(2, "0") + " USD" : "Check price";
    const draws = field("draw_count");
    const count = draws.valueAsNumber;
    editor.querySelector(".preview-total").textContent = draws.validity.valid
      ? count + (count === 1 ? " draw" : " draws")
      : "Check draw count";
  }
  editor.addEventListener("input", preview);
  preview();
}
