// Exercise signed admin workflows with SQLite or a private PostgreSQL upgrade fixture.
// Run after building apa-kan-admin and apa-kan-server. No external URL or credentials.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import fs from "node:fs/promises";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { once } from "node:events";
import { scratch } from "./admin-postgres.mjs";
import { bridgeSmoke } from "./admin-bridge.mjs";
import { chromium } from "playwright";

const root = path.resolve(import.meta.dirname, "../../..");
const bin = path.resolve(process.env.CARGO_TARGET_DIR || path.join(root, "target"), "debug");
const out = path.resolve(process.env.SMOKE_OUT || "smoke-out");
const tmp = await fs.mkdtemp(path.join(os.tmpdir(), "ododo-admin-"));
const services = [];

async function stop() {
  for (const child of services.splice(0).reverse()) {
    if (child.exitCode !== null || child.signalCode !== null || !child.pid) continue;
    const exited = once(child, "exit");
    child.kill();
    await exited;
  }
}

async function launch(name, vars, health, binaries = bin) {
  const socket = net.createServer();
  await new Promise(resolve => socket.listen(0, "127.0.0.1", resolve));
  const { port } = socket.address();
  await new Promise(resolve => socket.close(resolve));
  const url = "http://127.0.0.1:" + port;
  const child = spawn(path.join(binaries, "apa-kan-" + name), [], {
    cwd: tmp, stdio: "inherit", env: { ADMIN_BINDINGS_DIR: process.env.ADMIN_BINDINGS_DIR, ...vars, PORT: port, ADMIN_PORT: port },
  });
  services.push(child);
  child.on("error", error => console.error(error.message));
  for (let i = 0; i < 150 && child.pid && child.exitCode === null; i++) {
    try {
      const res = await fetch(url + health);
      if (res.ok) return url;
    } catch { /* still starting */ }
    await sleep(100);
  }
  throw Error(name + " failed to start");
}

const previous = process.env.ODODO_PREVIOUS_BIN;
let browser, pg;
try {
  await fs.mkdir(out, { recursive: true });
  browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH || undefined });
  let adminKey = randomBytes(32).toString("hex");
  let api;
  async function start(vars, binaries = bin) {
    api = await launch("server", vars, "/health", binaries);
    return launch("admin", { APA_KAN_SERVER_URL: api, ODODO_ENVIRONMENT: "Local" }, "/", binaries);
  }
  let operator;
  if (previous) {
    pg = scratch();
    pg.migrate(previous, "pre");
    // Only the disposable legacy host may grant its first verified login.
    const old = await start({ ...pg.server, APA_KAN_ALLOW_FIRST_ADMIN: "1" }, previous);
    const owner = await browser.newPage();
    await owner.goto(old);
    await owner.locator("#seed_hex").fill(adminKey);
    await owner.locator(".login .primary").click();
    await owner.locator("#character-search").waitFor();
    const ledger = await fetch(api + "/v1/ledger");
    operator = (await ledger.json()).operator;
    assert.match(operator, /^[0-9a-f]{64}$/);
    await owner.close();
    await stop();
    pg.pin();
    pg.migrate(previous, "post");
    pg.migrate(bin, "pre");
    pg.migrate(bin, "pre");
    const check = () => pg.migrate(bin, "access-check", pg.server.APA_KAN_ADMIN_ACCOUNT, operator);
    check();
    pg.sql("INSERT INTO account_roles VALUES (decode(repeat('ff',32),'hex'),'admin',0)");
    assert.throws(check, /unpinned legacy/);
    pg.sql("DELETE FROM account_roles WHERE granted_at_unix=0");
    const stream = "account/" + pg.server.APA_KAN_ADMIN_ACCOUNT;
    const original = pg.sql("SELECT head_hash FROM ledger_streams WHERE stream_id='" + stream + "'");
    assert.match(original, /^[0-9a-f]{64}$/);
    pg.sql("UPDATE ledger_streams SET head_hash='broken' WHERE stream_id='" + stream + "'");
    assert.throws(check, /head mismatch/);
    pg.sql("UPDATE ledger_streams SET head_hash='" + original + "' WHERE stream_id='" + stream + "'");
    check();
    console.log("Legacy owner, repeat migration and refusal of stray grants and bad history ok");
  }
  let admin = await start(pg?.server || {
    APA_KAN_ALLOW_FIRST_ADMIN: "1",
    APAKAN_CHAIN_ID: "ododo-staging-v1",
    APA_KAN_DATABASE_URL: "sqlite:" + path.join(tmp, "admin.db"),
    APAKAN_OPERATOR_SEED: randomBytes(32).toString("hex"),
  });
  const page = await browser.newPage({ viewport: { width: 1440, height: 960 }, colorScheme: "light" });
  page.setDefaultTimeout(8000);
  const errors = [];
  const secrets = [adminKey];
  const guard = client => client.on("request", req => {
    const body = [req.url(),req.postData() || ""].join(" ");
    if (secrets.some(key => body.includes(key)) || body.includes("seed_hex=")) errors.push("private material sent");
  });
  guard(page);
  page.on("pageerror", e => errors.push(e.message));
  page.on("console", m => { if (m.type() === "error") errors.push(m.text()); });
  const $ = selector => page.locator(selector);
  async function shot(name) {
    await page.evaluate(async () => {
      await document.fonts.ready;
      await Promise.all(Array.from(document.images).filter(img => img.offsetWidth).map(img => img.decode()));
    });
    assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), name + " overflows");
    if (["tiles", "mobile-tiles", "tile-detail"].includes(name)) {
      const selector = name === "tile-detail" ? "dialog[open]" : ".tile-character";
      const faces = await $(selector + " .tile-preview:visible").evaluateAll(nodes => nodes.map(node => {
        const disc = node.querySelector("svg circle").getBoundingClientRect();
        const portrait = node.querySelector("img")?.getBoundingClientRect();
        if (!portrait) return true;
        // The cap changes the total height. The portrait stays centered on the disc.
        return portrait.width > 0 && portrait.width < disc.width &&
          Math.abs(portrait.left + portrait.width / 2 - disc.left - disc.width / 2) < 1 &&
          Math.abs(portrait.top + portrait.height / 2 - disc.top - disc.height / 2) < 1;
      }));
      assert(faces.length && faces.every(Boolean), name + " has missing or misaligned tile previews");
    }
    await page.screenshot({ path: path.join(out, name + ".png"), fullPage: true });
    console.log(name, "ok");
  }
  async function submit(selector, message) {
    await $(selector).click();
    await $(".flash").waitFor();
    assert.equal(await $(".flash").textContent(), message);
  }
  // Keep all test signers inside the disposable fixture. Exercise the same
  // explicit generation path as the invite screen, including backup consent.
  async function createAccount(client) {
    await client.goto(admin + "/#setup");
    await client.locator("#generate").click();
    const words=await client.locator("#words").innerText();
    const seed=await client.evaluate(async phrase=>(await import("/assets/bindings.js")).from_phrase(phrase), words);
    secrets.push(seed,words,encodeURIComponent(words));
    assert.equal(await client.locator("#seed_hex").inputValue(),"");
    assert.equal(await client.locator("#storage").inputValue(),"passkey");
    await client.locator("#storage").selectOption("none");
    await client.locator("#backed").check();
    await client.locator("#create-submit").click();
    return seed;
  }

  // An unknown but correctly formed secret must not start registration, prompt
  // for a passkey, overwrite a saved credential or mint a session.
  const stranger=await browser.newPage();
  stranger.setDefaultTimeout(10000);
  guard(stranger);
  const requests=[];
  stranger.on("request",r=>{ if (r.method()==="POST") requests.push(new URL(r.url()).pathname); });
  await stranger.goto(admin + "/#setup");
  await stranger.locator("#generate").click();
  const unknownWords=await stranger.locator("#words").innerText();
  const unknownSeed=await stranger.evaluate(async phrase=>(await import("/assets/bindings.js")).from_phrase(phrase),unknownWords);
  secrets.push(unknownSeed,unknownWords);
  await stranger.locator("#cancel-setup").click();
  assert.equal(await stranger.locator("#words").textContent(),"");
  await stranger.locator("#manual > summary").click();
  for (const text of [unknownSeed,unknownWords]) {
    await stranger.locator("#seed_hex").fill(text);
    const denied=stranger.waitForResponse(res=>new URL(res.url()).pathname==="/auth/challenge");
    await stranger.locator("#login-submit").click();
    assert.equal((await denied).status(),401);
    await stranger.getByText(/No active account matches/).waitFor();
    assert.equal(await stranger.locator("#unlock").count(),0);
  }
  assert.deepEqual(requests,["/auth/challenge","/auth/challenge"]);
  assert.equal((await stranger.context().cookies()).length,0);
  await stranger.close();
  console.log("Unknown seed and recovery words failed without registering or issuing a session");
  await page.goto(admin + "/characters");
  assert.equal(page.url(), admin + "/");
  await shot("sign-in");
  await $("#manual > summary").click();
  await $("#reveal").click();
  assert.equal(await $("#seed_hex").getAttribute("type"), "text");
  await $("#reveal").click();
  await $("#seed_hex").fill("x".repeat(24));
  await $("#login-submit").click();
  assert.match(await $("#auth-status").innerText(), /24 recovery words or a 64-character hexadecimal seed/);
  if (pg) {
    await $("#storage").selectOption("none");
    await $("#seed_hex").fill(adminKey);
    await $("#login-submit").click();
  } else {
    adminKey=await createAccount(page);
  }
  await $("#character-search").waitFor();
  if (pg) {
    assert.match(pg.head(), /^1\//);
    pg.migrate(bin, "access-check", pg.server.APA_KAN_ADMIN_ACCOUNT, operator);
    assert.throws(() => pg.migrate(bin, "access-check", pg.server.APA_KAN_ADMIN_ACCOUNT,
      "f".repeat(64)), /role replay failed/);
  }
  await shot("library");
  assert.equal(await $(".collection a:visible").count(), 12);
  await $("button[aria-label='Next page']").click();
  await $("#character-list").click();
  await $("#character-sort").selectOption("za");
  await $("#character-search").fill("Tiblone");
  assert.equal(await $(".collection a:visible").count(), 1);
  await $(".collection a:visible").click();
  await $(".portrait").click();
  assert(await $("#editor-art").isVisible());
  await page.keyboard.press("Escape");
  const blue = $('#weights input[name="color.blue"]');
  await blue.fill("-0.5");
  assert.equal(await $("#changes").textContent(), "1 change");
  await blue.blur();
  await shot("editor");
  await $(".editor-save [type=reset]").click();
  assert.equal(await $("#changes").textContent(), "No changes");
  await $("#weights [role=tab]").first().focus();
  await page.keyboard.press("ArrowRight");
  assert(await $("#panel-type").isVisible());
  await page.keyboard.press("ArrowLeft");
  await blue.fill("-0.5");
  await submit(".editor-save .primary", "Draft attributes saved.");
  assert.equal(Number(await blue.inputValue()), -0.5);
  await page.goto(admin + "/tiles");
  await shot("tiles");
  const copy = $(".ledger-hash [data-copy]").first();
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"], {origin: admin});
  await copy.click();
  assert.equal(await page.evaluate(() => navigator.clipboard.readText()), await copy.getAttribute("data-copy"));
  await $(".tile-character button").first().click();
  assert(await $("dialog.tile-inspector:visible").count());
  await shot("tile-detail");
  await page.keyboard.press("Escape");
  await $(".ledger-pager a").last().click();
  assert(page.url().includes("page=2"));
  await $(".tile-character a").first().click();
  assert(page.url().includes("character="));
  await $("select[name=order]").selectOption("oldest");
  await page.waitForURL(/order=oldest/);
  await page.goto(admin + "/pass");
  await shot("pass");
  const oldReview = await $("#review-pass").evaluate(dialog =>
    Object.fromEntries(new FormData(dialog.querySelector("form"))));
  await $("#raise").click();
  assert(await $("#review").isDisabled());
  await submit("#config .btn", "Draft threshold saved.");
  const stale = await page.request.post(admin + "/pass/publish", { form: oldReview });
  assert.match(await stale.text(), /The pass changed/);
  await $("#review").click();
  await shot("publish-review");
  await $("#review-pass [data-close]").click();
  assert(!(await $("#review-pass").isVisible()));
  await $("#theme").click();
  await page.goto(admin + "/pass");
  await shot("dark-pass");
  await $("#review").click();
  await submit("#review-pass .primary", "Draft published.");
  assert.equal(await $(".publish h2").textContent(), "Up to date");
  await page.goto(admin + "/characters/tiblone");
  await shot("dark-editor");
  await $("#theme").click();
  await page.setViewportSize({ width: 390, height: 844 });
  for (const [url, name] of [["characters/tiblone","editor"],["tiles","tiles"],["pass","pass"],["characters","library"]]) {
    await page.goto(admin + "/" + url);
    await shot("mobile-" + name);
  }
  assert.equal(await $(".collection a:visible").count(), 6);
  await $("[data-open=add-character]").click();
  await $("#add-character [name=display_name]").fill('Moon & "Stars"');
  await $("#add-character [name=character_id]").fill("moon-stars");
  await submit("#add-character .primary", "Character created.");
  await $(".edit-name").click();
  assert.equal(await $("#display-name").inputValue(), 'Moon & "Stars"');
  await $("#display-name").fill("Moon");
  await submit("#editor-name .primary", "Name saved.");
  await $(".change-art").click();
  await $("#art-file").setInputFiles(path.join(root, "apa-kan/game/assets/characters/captain.png"));
  await submit("#editor-image .primary", "Image saved.");
  // Register two ordinary accounts through the same signed challenge flow.
  // No signing keys or tokens are written to the captures.
  async function loginAs(client, key, account) {
    await client.goto(admin + "/");
    await client.locator("#manual > summary").click();
    if (account) {
      await client.locator("form .linked-key summary").click();
      await client.locator("#account_id").fill(account);
    }
    await client.locator("#storage").selectOption("none");
    await client.locator("#seed_hex").fill(key);
    await client.locator("#login-submit").click();
    await client.locator("#character-search, .login .err, #public-id code").waitFor();
  }
  async function player() {
    const client = await browser.newPage();
    client.setDefaultTimeout(10000);
    client.on("pageerror", e => errors.push(e.message));
    guard(client);
    const key=await createAccount(client);
    const id = (await client.locator("#public-id code").innerText()).match(/[a-f0-9]{64}/)?.[0];
    assert(id, "missing public ID for a registered player");
    assert(!(await client.content()).includes(key));
    return { client, id, key };
  }
  const { client: curator, id: curatorId, key: curatorKey } = await player();
  const { client: editor, id: editorId, key: editorKey } = await player();
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto(admin + "/access");
  assert.equal(await $("a.entry").count(), 1);
  await $("input[name=account]").fill(curatorId);
  await $("input[name=account]").press("Enter");
  await $(".add-grant").click();
  assert.equal(await $("#recipient").inputValue(), curatorId);
  assert(!(await $("[name=delegable]").isChecked()));

  async function prepare(client, account, role, delegate = false, character = "") {
    await client.goto(admin + "/access?tab=grant");
    await client.locator("#recipient").fill(account);
    await client.locator("#grant-role").selectOption(role);
    if (delegate) await client.locator("[name=delegable]").check();
    if (character) {
      await client.locator("#one-character").check();
      await client.locator("[name=character]").selectOption(character);
      const expiry = new Date(Date.now() + 14 * 86400000).toISOString().slice(0, 10);
      await client.locator("#expires").fill(expiry);
    }
    await client.locator("#grant-form button[type=submit]").click();
    await client.locator("#sign-form").waitFor();
    assert((await client.locator("main").textContent()).includes(account));
  }
  async function sign(client, key, expected) {
    await client.locator("#sign-form #seed_hex").fill(key);
    await client.locator("#sign-form button[type=submit]").click();
    await client.locator(".flash").waitFor();
    assert.match(await client.locator(".flash").innerText(), expected);
    assert(!(await client.content()).includes(key));
  }
  await prepare(page, curatorId, "character_curator", true);
  const original = await $("#sign-form").evaluate(f => Object.fromEntries(new FormData(f)));
  const csrf = await page.request.post(admin + "/access/sign", { form: { ...original, csrf: "wrong" } });
  assert.equal(csrf.status(), 403);
  await sign(page, editorKey, /does not match/);
  const replay = await page.request.post(admin + "/access/sign", { form: original });
  assert.match(await replay.text(), /review expired/);
  await prepare(page, curatorId, "character_curator", true);
  // A valid signature over any other intent must fail even with the correct owner key.
  await $("#sign-form").evaluate(form => {
    const r=JSON.parse(form.dataset.intent);
    r.payload.delegable=false;
    form.dataset.intent=JSON.stringify(r);
  });
  await sign(page, adminKey, /does not match this review/);
  await prepare(page, curatorId, "character_curator", true);
  await sign(page, adminKey, /Access granted/);
  await loginAs(curator, editorKey, curatorId);
  assert(await curator.locator(".login .err").isVisible());
  await loginAs(curator, curatorKey, curatorId);
  assert.equal(await curator.locator("nav a[href='/tiles']").count(), 0);
  await curator.goto(admin + "/access?tab=grant");
  assert.equal(await curator.locator("#grant-role option[value=administrator]").count(), 0);

  // The curator changes the same ledger between the admin's review and signature.
  await prepare(page, editorId, "auditor");
  await prepare(curator, editorId, "character_editor", false, "tiblone");
  await sign(curator, curatorKey, /Access granted/);
  await sign(page, adminKey, /Access changed/);
  await loginAs(editor, editorKey);
  assert.equal(await editor.locator("#add-character, nav a[href='/access'], nav a[href='/tiles']").count(), 0);
  await editor.goto(admin + "/characters/tiblone");
  assert(await editor.locator(".edit-name").isVisible());
  await editor.locator(".edit-name").click();
  await editor.locator("#display-name").fill("Tiblone II");
  await editor.locator("#editor-name .primary").click();
  await editor.locator(".flash").waitFor();
  assert.equal(await editor.locator(".identity h1").innerText(), "Tiblone II");
  await editor.goto(admin + "/characters/captain");
  assert.equal(await editor.locator(".edit-name, .editor-save").count(), 0);
  assert(await editor.locator("#weights input").first().isDisabled());
  await editor.goto(admin + "/pass");
  assert.equal(await editor.locator("#config, #review-pass").count(), 0);

  // Independent audit access should survive revoking the curator branch.
  await prepare(page, editorId, "auditor");
  await shot("access-review");
  await sign(page, adminKey, /Access granted/);
  assert.equal(await $("a.entry").count(), 3);
  await page.goto(admin + "/access");
  await shot("access-people");
  await $("a[href='/access?tab=roles']").click();
  assert.equal(await $("a.preset").count(), 5);
  await shot("access-roles");
  await $("a[href='/access?tab=history']").click();
  await $("details.event summary").first().focus();
  await page.keyboard.press("Enter");
  assert(await $("details.event[open]").count());
  await shot("access-history");
  await $("#theme").click();
  await page.goto(admin + "/access");
  await shot("access-dark");
  await $("#theme").click();
  await page.goto(admin + "/access?tab=grant&selected=" + editorId);
  await $("#grant-role").selectOption("character_editor");
  await $("#one-character").check();
  await $("[name=character]").selectOption("captain");
  await shot("access-grant");
  await page.setViewportSize({ width: 390, height: 844 });
  await shot("mobile-access-grant");
  for (const tab of ["people", "roles", "history"]) {
    await page.goto(admin + "/access?tab=" + tab);
    await shot("mobile-access-" + tab);
  }
  await page.goto(admin + "/access");
  await $('a.entry[data-id="' + curatorId + '"]').click();
  await shot("mobile-access-account");
  await page.setViewportSize({ width: 1440, height: 960 });
  await shot("access-account");
  await $("a.remove").click();
  assert.match(await $("main").textContent(), /2 grants will end/);
  assert.match(await $("main").textContent(), /keeps Auditor access/);
  await shot("access-revoke");
  await $("#revoke-form button[type=submit]").click();
  await page.setViewportSize({ width: 390, height: 844 });
  await shot("mobile-access-revoke-review");
  await sign(page, adminKey, /Access revoked/);
  assert.equal(await $("a.entry").count(), 2);
  await curator.goto(admin + "/characters");
  assert.equal(curator.url(), admin + "/");
  await editor.goto(admin + "/characters/tiblone");
  assert.equal(await editor.locator(".edit-name, .editor-save").count(), 0);
  assert.equal(await editor.locator("nav a[href='/tiles']").count(), 1);
  await page.goto(admin + "/access?tab=history");
  assert.equal(await $('details.event[data-kind="revoke"]').count(), 1);
  await shot("mobile-access-after-revocation");
  await page.setViewportSize({ width: 320, height: 720 });
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  assert(await $(".event .time").first().evaluate(time => {
    const range = document.createRange();
    range.selectNode(time.firstChild);
    return range.getClientRects().length === 1;
  }), "History time wraps on a narrow screen");
  await page.setViewportSize({ width: 390, height: 844 });
  await $("#menu").click();
  await $(".mobile-exit").click();
  await $("#manual > summary").waitFor();
  await shot("mobile-sign-in");
  if (pg) {
    await stop();
    const head = pg.head();
    assert.match(head, /^5\//);
    for (const phase of ["post", "post", "audit"]) pg.migrate(bin, phase);
    admin = await start(pg.server);
    const fresh = await browser.newPage();
    await loginAs(fresh, adminKey);
    await fresh.goto(admin + "/access?tab=history");
    assert.equal(await fresh.locator('details.event[data-kind="revoke"]').count(), 1);
    await loginAs(curator, curatorKey);
    await curator.locator("#public-id code").waitFor();
    await loginAs(editor, editorKey);
    await editor.goto(admin + "/characters/tiblone");
    assert.equal(await editor.locator(".edit-name, .editor-save").count(), 0);
    assert.equal(await editor.locator("nav a[href='/tiles']").count(), 1);
    assert.equal(pg.head(), head, "login or restart duplicated a grant");
    console.log("PostgreSQL restart preserved owner, revocation, independent audit access and ledger head");
  }
  if (!pg) {
    // Use localhost for WebAuthn. Limit authority changes to this disposable SQLite ledger.
    const localhost = admin.replace('127.0.0.1','localhost');
    const owner = await browser.newPage();
    owner.setDefaultTimeout(12000);
    guard(owner);
    const cdp = await owner.context().newCDPSession(owner);
    await cdp.send('WebAuthn.enable');
    await cdp.send('WebAuthn.addVirtualAuthenticator',{options:{
      protocol:'ctap2',ctap2Version:'ctap2_1',transport:'internal',
      hasResidentKey:true,hasUserVerification:true,hasPrf:true,
      isUserVerified:true,automaticPresenceSimulation:true
    }});
    await owner.goto(localhost);
    await owner.locator('#manual > summary').click();
    await owner.locator('#seed_hex').fill(adminKey);
    assert.equal(await owner.locator('#storage').inputValue(),'passkey');
    await owner.locator('#login-submit').click();
    await owner.locator('#character-search').waitFor();
    await owner.goto(localhost+'/logout');
    await owner.locator('#unlock').click();
    await owner.locator('#character-search').waitFor();
    const guest = await browser.newPage({viewport:{width:390,height:844}});
    guest.setDefaultTimeout(10000);
    guard(guest);
    await owner.context().grantPermissions(["clipboard-read","clipboard-write"], {origin:localhost});
    await owner.goto(localhost+'/access');
    await owner.bringToFront();
    await owner.locator('.onboard summary').click();
    await owner.locator('#invite').click();
    await owner.getByText("Setup link copied").waitFor();
    const setupUrl=await owner.evaluate(()=>navigator.clipboard.readText());
    assert.equal(setupUrl,localhost+'/#setup');
    await guest.goto(setupUrl);
    await guest.locator('#display-name').fill('North Star');
    await guest.locator('#generate').click();
    const words=await guest.locator('#words').innerText();
    assert.equal(words.trim().split(/\s+/).length,24);
    assert.equal(await guest.locator('#seed_hex').inputValue(),'');
    secrets.push(words,encodeURIComponent(words),await guest.evaluate(async phrase=>(await import('/assets/bindings.js')).from_phrase(phrase),words));
    await guest.locator('#storage').selectOption('device');
    await guest.locator('#create-submit').click();
    assert.match(await guest.locator('#auth-status').innerText(),/Save your recovery/);
    await guest.locator('#backed').check();
    await guest.locator('#create-submit').click();
    const guestId=await guest.locator('#public-id code').innerText();
    assert.match(guestId,/^[a-f0-9]{64}$/);
    await guest.goto(localhost+'/characters');
    assert.equal(guest.url(),localhost+'/');
    await owner.goto(localhost+'/access?tab=grant');
    await owner.locator('#recipient').fill(guestId);
    await owner.locator('#grant-role').selectOption('administrator');
    assert(!await owner.locator('[name=delegable]').isChecked());
    await owner.locator('#grant-form button[type=submit]').click();
    assert.match(await owner.locator('.identity').innerText(),/North Star/);
    await owner.locator('#keep-open').check();
    await owner.locator('#sign-form #unlock').click();
    await owner.locator('.flash').waitFor();
    assert.match(await owner.locator('.flash').innerText(), /Access granted/);
    await owner.locator('#signing-window').waitFor();
    await owner.locator('.tools input').fill('nOrTh');
    assert.equal(await owner.locator('a.entry:visible').count(),1);
    await owner.locator('a.entry:visible').click();
    await owner.locator('.remove').first().click();
    await owner.locator('#revoke-form button[type=submit]').click();
    await owner.locator('#confirm-unlocked').waitFor();
    await owner.locator('#signing-window button').click();
    assert(await owner.locator('#sign-form #unlock').isVisible());
    await guest.locator('#unlock').click();
    await guest.locator('#character-search').waitFor();
    await guest.goto(localhost+'/logout');
    guest.once('dialog', d=>d.accept());
    await guest.getByRole('button',{name:'Forget'}).click();
    await guest.locator('#unlock').waitFor({state:'detached'});
    await guest.locator("#manual > summary").click();
    await guest.locator("#storage").selectOption("none");
    await guest.locator("#seed_hex").fill(words);
    await guest.locator("#login-submit").click();
    await guest.locator('#character-search').waitFor();
    const origin = await guest.request.post(localhost+'/pass/config',{headers:{Origin:'https://example.invalid'},form:{tau:'0.35'}});
    assert.equal(origin.status(),403);
    const legacy=await guest.request.post(localhost+'/login',{form:{seed_hex:'invalid'}});
    assert.equal(legacy.status(),415);
    await bridgeSmoke({browser,api,admin,adminKey,guestId,guard,root,out});
    console.log("Passkey unlock and grant, public-ID setup, device unlock, forget, recovery and origin rejection ok");
  }
  assert.deepEqual(errors, []);
} finally {
  await browser?.close();
  await stop();
  pg?.close();
  await fs.rm(tmp, { recursive: true, force: true });
}
