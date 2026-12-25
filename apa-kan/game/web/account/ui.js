// Keep the game canvas inert while native controls handle credentials and form input.
// All server, clipboard and player strings are text nodes, including public labels.
// Managed origins launch with local recovery and signed device linking.
// Preserve unlock and removal for keys already stored in another release.
const managed = ["staging.ododo.org", "ododo.org"].includes(location.hostname);
const node = (tag, className, ...content) => {
	const el = document.createElement(tag);
	el.className = className;
	el.append(...content.flat().filter(c => c != null && c !== false));
	return el;
};
const copy = text => node("p", "", text);
const note = text => node("p", "note", text);
const warning = text => node("p", "warning", text);
const group = (...children) => node("div", "group", ...children);
const section = (name, ...children) => node("section", "", node("h2", "", name), ...children);
const more = (name, ...children) => node("details", "", node("summary", "", name), group(...children));
const short = value => value.slice(0, 8) + "…" + value.slice(-8);
const localTime = timestamp => new Date(timestamp * 1000).toLocaleString(undefined, {
	dateStyle: "medium", timeStyle: "long",
});

// Match the eight intersecting circles and highlighted move in shell/page.rs.
function board() {
	const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
	svg.setAttribute("viewBox", "-210 -210 420 420");
	svg.setAttribute("aria-hidden", "true");
	function circle(angle, distance, r, style) {
		const c = document.createElementNS(svg.namespaceURI, "circle");
		c.setAttribute("cx", Math.cos(angle) * distance);
		c.setAttribute("cy", Math.sin(angle) * distance);
		c.setAttribute("r", r);
		c.setAttribute("class", style);
		svg.append(c);
	}
	const step = Math.PI / 4;
	for (let i = 0; i < 8; i++) {
		circle((i + 0.5) * step, 100, 100, i === 7 ? "move" : "ring");
	}
	for (let i = 0; i < 8; i++) {
		for (const [angle, distance] of [[i, 76.5367], [i, 184.7759], [i + 0.5, 141.4214]]) {
			const onMove = Math.abs(200 * Math.cos((angle + 0.5) * step) - distance) < 0.01;
			const gold = Math.abs(Math.sin(angle * step) * distance) > 110;
			circle(angle * step, distance, onMove ? 14 : 6, onMove ? (gold ? "gold" : "teal") : "dot");
		}
	}
	circle(0, 0, 21, "center");
	circle(0, 0, 8, "hole");
	return svg;
}

function button(title, fn, style = "") {
	const b = node("button", style, title);
	b.type = "button";
	b.onclick = fn;
	return b;
}

function copyable(title, value, secret = false) {
	const block = node("code", secret ? "secret" : "", value);
	block.tabIndex = 0;
	const done = node("span", "note");
	done.setAttribute("role", "status");
	const clip = button("Copy " + title, async () => {
		try {
			await navigator.clipboard.writeText(value);
			done.textContent = "Copied";
		} catch {
			done.textContent = "Select and copy the text above.";
		}
	}, "quiet");
	return group(block, node("div", "row", clip, done));
}

function publicDetails(id) {
	return more("Account & public key", note("Account ID"), copyable("account ID", id.account),
		note("ML-DSA-65 signing public key"), copyable("public key", id.vk));
}

function field(label, name, options, multiline = false) {
	const input = node(multiline ? "textarea" : "input", name);
	Object.assign(input, {
		name, autocapitalize: "none", autocomplete: "off", spellcheck: false, required: true, ...options,
	});
	input.setAttribute("autocorrect", "off");
	return node("label", "", label, input);
}

function form(title, fields, submit) {
	const b = node("button", "primary", title);
	b.type = "submit";
	const f = node("form", "group", ...fields, b);
	f.onsubmit = e => {
		e.preventDefault();
		submit(Object.fromEntries(new FormData(f)));
	};
	return f;
}

let resendTimer;
export function showError(message) {
	const alert = document.querySelector("#accounts [role=alert]");
	if (!alert) return;
	alert.textContent = message;
	alert.focus();
}

export function render(model, act) {
	clearInterval(resendTimer);
	const stage = document.getElementById("stage");
	const previous = document.getElementById("accounts");
	const { screen, identity, profile, link } = model;
	stage.inert = screen !== "game";
	if (screen === "game") {
		previous?.remove();
		document.getElementById("bevy-canvas").focus();
		return;
	}

	const root = node("main", screen);
	root.id = "accounts";
	root.dataset.screen = screen;
	const title = node("h1", "");
	title.tabIndex = -1;
	const alert = node("p", "warning");
	alert.tabIndex = -1;
	alert.setAttribute("role", "alert");
	const status = node("p", "notice", model.message || "");
	status.setAttribute("role", "status");
	const content = node("div", "content");
	const panel = node("div", "panel");
	// Call before awaiting anything so create/get sees a direct gesture.
	async function run(name, value) {
		if (root.ariaBusy === "true") return;
		root.ariaBusy = "true";
		alert.textContent = "";
		const busy = setTimeout(() => { status.textContent = "Working…"; }, 300);
		try {
			await act(name, value);
		} finally {
			clearTimeout(busy);
			if (status.textContent === "Working…") status.textContent = "";
			root.ariaBusy = "false";
		}
	}
	function action(title, name, value, style = "") {
		const el = button(title, () => run(name, value), style);
		el.dataset.action = name;
		if (name === "go") el.dataset.target = value;
		return el;
	}
	const primary = (label, name, value) => action(label, name, value, "primary");
	const go = (label, dest) => action(label, "go", dest);
	const danger = (label, name, value) => action(label, name, value, "danger");
	const offline = () => action("Play offline", "offline", undefined, "quiet");
	const claim = () => action("Claim Existing Account", "claim");
	const close = () => primary("Continue to game", "play");
	const backup = () => model.retryCredential ? primary("Retry backup", "retryBackup")
		: primary("Save with passkey", "backup");
	const page = (name, ...items) => {
		title.textContent = name;
		content.append(...items.filter(Boolean));
	};
	const back = model.back && action("← Back", "back", undefined, "quiet");
	if (screen !== "entry") {
		panel.append(node("div", "row", node("div", "brand", "Ododo"), back));
	}
	panel.append(title, status, alert, content);
	if (back) root.onkeydown = event => {
		if (event.key === "Escape" && !event.isComposing) run("back");
	};

	switch (screen) {
	case "entry":
		page("Ododo", primary("Create Account", "go", "create"), node("div", "or", "or"), claim(),
			!document.querySelector('[name="apakan:api-url"]').content.startsWith("%") && action("Browse shop", "shop", undefined, "quiet"),
			document.querySelector('[name="apakan:api-url"]').content.startsWith("%") && offline());
		break;
	case "create":
		page("Create Account",
			copy("This browser creates and saves your signing key. It proves your moves are yours. You can choose a backup next."),
			form("Create Account", [
				field("Display name (optional)", "label", { required: false, maxLength: 40, autocomplete: "nickname" }),
				more("How this works", note("Your public account ID stays with your tiles and rating. We register only your name and public key. You can inspect both IDs after creation.")),
			], ({label}) => run("create", label.trim())));
		break;
	case "registering":
		page("Finish setup", copy("Your key is saved here. Reconnect to register this same account."),
			primary("Retry registration", "register"), offline());
		break;
	case "backup":
		page("Keep your account", publicDetails(identity),
			model.hasBackup ? copy("Encrypted backup confirmed for this signing key.")
				: copy("Save a backup so you can restore this key after clearing browser data."),
			!managed && !model.hasBackup && note("Recommended · A passkey protects a private, encrypted backup. You can still return automatically."),
			!managed && !model.hasBackup && backup(), go("Save recovery phrase", "words"),
			!managed && go("Add recovery email", "emailSetup"),
			!model.hasBackup && warning("With only a browser copy, losing site data can lock you out permanently."),
			model.hasBackup ? close() : action("Continue with this browser only", "play", undefined, "quiet"));
		break;
	case "claim":
		page("Claim Existing Account",
			section("Restore the same signing key", !managed && primary("Restore with passkey", "go", "restore"),
				go("Restore with recovery phrase", "phrase"),
				more("Advanced", go("Import signing key", "import"))),
			section("Use a new signing key", action("Link from another device", "link"),
				!managed && go("Recover by email", "emailClaim")));
		break;
	case "restore":
		page("Restore with passkey", copy("Choose a passkey you used to back up your account. It unlocks an encrypted copy of the original signing key."),
			primary("Choose passkey", "restore"));
		break;
	case "locked":
		page("Welcome back", copy("Use your passkey to unlock this browser’s signing key."),
			primary("Unlock with passkey", "unlock"), claim(), offline());
		break;
	case "phrase":
		page("Recovery phrase", copy("Enter your words in order. For a linked key, include its original account ID."),
			form("Check signing key", [
				field("24 recovery words", "words", {rows: 4, maxLength: 512}, true),
				field("Account ID (optional)", "account", {required: false, maxLength: 64, pattern: "[0-9a-fA-F]{64}"}),
			], data => run("phrase", data)));
		break;
	case "import":
		page("Import signing key", copy("Paste a private export from Account settings. You’ll review the destination before switching."),
			form("Check signing key", [field("Account export", "key", {rows: 6, maxLength: 16384}, true)],
				({key}) => run("import", key)));
		break;
	case "review":
		page("Use this account?", copy(model.candidate.label || "Player"), publicDetails(model.candidate),
			(identity || model.locked) && warning("This will replace this browser’s saved key. Keep a backup of your current key first."),
			note("Revoking a signing key disables every copy of it."), primary("Use this account", "accept"),
			model.replacing && danger("Discard new key", "discard"));
		break;
	case "words":
	case "export": {
		const words = screen === "words";
		page(words ? "Recovery phrase" : "Private export",
			warning("Anyone with this can sign as you. Keep it private and offline."),
			words && note("Save the account ID with these 24 words. You’ll need it for a linked signing key."),
			words && copyable("account ID", identity.account),
			model.secret ? copyable(words ? "recovery phrase" : "export", model.secret, true)
				: primary(words ? "Reveal recovery phrase" : "Reveal private export", "reveal"));
		break;
	}
	case "emailSetup":
	case "emailClaim": {
		const setup = screen === "emailSetup";
		page(setup ? "Recovery email" : "Recover by email",
			setup ? copy("Verify an address to recover access if you lose your keys. A replacement becomes usable 24 hours after verification.")
				: copy("We’ll save a new key on this browser. Confirm your email, then wait 72 hours to replace old keys or approve this device from an active one."),
			form("Send code", [field("Email address", "email", {type: "email", maxLength: 254, autocomplete: "email"})],
				({email}) => run("email", email.trim())), model.unfinished && action("Cancel", "cancel"));
		break;
	}
	case "code": {
		const resend = action("Resend code", "resend");
		function updateCountdown() {
			const left = Math.ceil(model.resendAt - Date.now() / 1000);
			resend.disabled = left > 0;
			resend.textContent = left > 0 ? "Resend in " + left + "s" : "Resend code";
			if (!resend.disabled) clearInterval(resendTimer);
		}
		resendTimer = setInterval(updateCountdown, 1000);
		updateCountdown();
		page("Check your inbox", copy("If eligible, you’ll receive a code valid for 10 minutes."),
			form("Verify code", [field("Eight-digit code", "code", {
				inputMode: "numeric", pattern: "[0-9]{8}", maxLength: 8, autocomplete: "one-time-code",
			})], ({code}) => run("verify", code)),
			resend, action("Cancel", "cancel", undefined, "quiet"));
		break;
	}
	case "select":
		page("Choose your account", ...model.accounts.map(id => action(id, "select", id, "mono")), action("Cancel", "cancel"));
		break;
	case "interrupted":
		page("Link interrupted", primary("Retry", "retry"), action("Cancel", "cancel"));
		break;
	case "ended":
		page("Request ended", primary("Start over", "cancel"));
		break;
	case "pending":
		page("Recovery pending",
			note("Eligible from"), node("strong", "", localTime(model.recovery.usable_at_unix)),
			note("Finish by " + localTime(model.recovery.expires_at_unix)),
			warning("Finishing replaces all old signing keys and removes their backups."),
			copy("Keep this browser’s data. To skip the wait and keep your other keys, approve this request in Account settings on another active device."),
			more("Requested signing key", copyable("public key", model.recovery.pending_vk)),
			model.eligible && primary("Finish recovery", "finish"),
			danger("Cancel recovery", "cancel"), offline());
		break;
	case "link":
	case "approval": {
		const requesting = screen === "link";
		const qr = node("img", "qr");
		if (requesting && link.qr) {
			qr.alt = "Scan this code with your authorized device";
			qr.src = link.qr;
		}
		const approve = primary("Approve", "approve");
		approve.disabled = link.ready === false || !!link.closed;
		page(requesting ? "Link this device" : "Approve device?",
			requesting ? copy("Scan or open the link on an authorized device. Compare the fingerprints before approving.")
				: copy("Approve only if the fingerprint matches the other screen. This adds a separate signing key to your account."),
			!requesting && identity && group(note(profile?.label || "Account ID"), node("code", "", identity.account)),
			requesting && link.qr && qr, node("strong", "fingerprint", link.fingerprint),
			copy(link.status), link.expires_at_unix && note("Expires " + localTime(link.expires_at_unix)),
			requesting && link.proposed && !link.accepted && group(note("Only join an account you recognize."), node("code", "", link.proposed), primary("Confirm account", "consentLink")),
			requesting && link.url && copyable("claim link", link.url),
			more("New public key", copyable("public key", link.vk)),
			requesting ? action("Cancel link", "cancel") : group(approve, danger("Reject", "reject"), action("Return to account", "dismiss")),
			requesting && offline());
		break;
	}
	case "settings": {
		const keys = profile?.keys || [];
		const count = keys.filter(k => k.status === "active").length;
		const recovery = profile?.recovery;
		const backups = profile?.passkeys || [];
		page("Account settings", close(), action("Shop & receipts", "shop"),
			section(profile?.label || "Player", publicDetails(identity),
				note(model.persistent ? "Saved in persistent browser storage." : "Saved locally. Your browser may clear this data."),
				copy(model.locked ? "Passkey required to unlock" : "Automatic access on this browser"),
				model.locked && action("Allow automatic access", "auto")),
			recovery && section("Pending recovery",
				recovery.expires_at_unix ? copy("Eligible from " + localTime(recovery.usable_at_unix)) : note("Legacy request"),
				more("Requested signing key", copyable("public key", recovery.pending_vk)),
				recovery.expires_at_unix && note("Approve only a key you recognize. Approval keeps your current keys and ends recovery."),
				recovery.expires_at_unix && action("Approve device now", "approveRecovery", recovery.pending_vk),
				danger("Reject recovery", "rejectRecovery", recovery.pending_vk)),
			(!managed || backups.length > 0) && section("Passkey backups",
				copy(model.hasBackup ? "Encrypted backup confirmed for this key." : "No confirmed server backup for this key."),
				!managed && backup(),
				...backups.map(b => {
					const mine = b.signer_vk === identity.vk;
					return more((mine ? "This key" : "Another key") + " · " + short(b.credential_id),
						copyable("credential ID", b.credential_id),
						mine && !model.locked && action("Require passkey to unlock", "lock", b.credential_id),
						note("Removing this backup keeps the passkey in your password manager and leaves your signing key active."),
						danger("Remove server backup", "removeBackup", b.credential_id));
				})),
			!managed && section("Recovery email",
				model.mailEnabled === false && warning("Email recovery is currently unavailable."),
				model.masked ? copy("Verified · " + model.masked)
					: profile?.email_set && !profile?.recovery_opt_in ? warning("Verify your previous address to enable recovery.")
						: note(profile?.recovery_opt_in ? "Address verified." : "Optional. Recovery starts only after verification."),
				go(profile?.recovery_opt_in ? "Change recovery email" : "Add recovery email", "emailSetup"),
				profile?.email_set && danger("Remove recovery email", "removeEmail")),
			section("Authorized signing keys",
				copy("A restored key is shared across browsers. Revoking it affects every copy."),
				...keys.map(k => more((k.vk === identity.vk ? "Current key" : k.label || "Device") + " · " + k.status,
					copyable("public key", k.vk),
					k.status === "active" && (count > 1 ? danger("Revoke key", "revoke", k.vk)
						: note("Keep at least one active signing key."))))),
			section("Manage access", go("Save recovery phrase", "words"), claim(),
				more("Advanced", go("Export signing key", "export"), go("Import signing key", "import"),
					note("Forgetting clears local keys only. Linked devices and server backups stay active."),
					danger("Forget this browser", "forget"))));
		break;
	}
	case "confirm":
		page(model.title, primary("Confirm", "confirm"));
		break;
	case "error":
		page("Couldn’t open account", primary("Retry", "retry"), claim(), offline());
		break;
	case "revoked":
		page("Key no longer active", copy("Use another active signing key or restore from a recovery phrase."),
			claim(), danger("Forget this browser", "forget"), offline());
		break;
	default:
		throw Error("Unknown account screen.");
	}

	root.append(node("div", "layout", node("aside", "", board()), panel));
	if (previous) previous.replaceWith(root);
	else document.body.append(root);
	title.focus({preventScroll: true});
}
