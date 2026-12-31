// Keep the same DOM input through Bevy redraws so iOS retains its keyboard,
// selection and composition while the canvas updates the filtered results.
let field, pending, geometry;

export function positionSearch(x, y, width, header, query) {
	if (!field) {
		field = document.createElement("input");
		field.type = "search";
		field.id = "puzzle-search";
		field.setAttribute("aria-label", "Search puzzles");
		field.placeholder = "Search puzzles";
		field.autocomplete = "off";
		field.spellcheck = false;
		field.maxLength = 64;
		field.addEventListener("input", () => { pending = field.value; });
		field.addEventListener("keydown", event => {
			if (event.isComposing) return;
			if (event.key === "Enter" || event.key === "Escape") {
				event.preventDefault();
				if (event.key === "Escape") field.value = pending = "";
				document.getElementById("bevy-canvas").focus({preventScroll:true});
			}
		});
		document.getElementById("stage").append(field);
	}
	if (pending === undefined && field.value !== query) field.value = query;
	const key = [x, y, width, header].join();
	if (geometry === key) return;
	geometry = key;
	Object.assign(field.style, {
		left: x + "px", top: y + "px", width: width + "px",
		clipPath: "inset(" + Math.max(0, header - y) + "px 0 0)",
		visibility: y + 44 <= header ? "hidden" : "visible",
	});
}

export function takeSearch() {
	const value = pending;
	pending = undefined;
	return value;
}

export function hideSearch() {
	field?.remove();
	field = pending = geometry = undefined;
}
