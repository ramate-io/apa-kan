// Exercise real signed admin workflows against a fresh, disposable SQLite database.
// Run after building apa-kan-admin and apa-kan-server. No external URL or credentials.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import fs from "node:fs/promises";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { chromium } from "playwright";

const root = path.resolve(import.meta.dirname, "../../..");
const bin = path.resolve(process.env.CARGO_TARGET_DIR || path.join(root, "target"), "debug");
const out = path.resolve(process.env.SMOKE_OUT || "smoke-out");
const tmp = await fs.mkdtemp(path.join(os.tmpdir(), "ododo-admin-"));
const services = [];

async function launch(name, vars, health) {
  const socket = net.createServer();
  await new Promise(resolve => socket.listen(0, "127.0.0.1", resolve));
  const { port } = socket.address();
  await new Promise(resolve => socket.close(resolve));
  const url = "http://127.0.0.1:" + port;
  const child = spawn(path.join(bin, "apa-kan-" + name), [], {
    cwd: tmp, stdio: "inherit", env: { ...vars, PORT: port, ADMIN_PORT: port },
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

let browser;
try {
  const api = await launch("server", {
    APA_KAN_ALLOW_FIRST_ADMIN: "1",
    APA_KAN_DATABASE_URL: "sqlite:" + path.join(tmp, "admin.db"),
    APAKAN_OPERATOR_SEED: randomBytes(32).toString("hex"),
  }, "/health");
  const admin = await launch("admin", { APA_KAN_SERVER_URL: api, ODODO_ENVIRONMENT: "Local" }, "/");
  await fs.mkdir(out, { recursive: true });
  browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH || undefined });
  const page = await browser.newPage({ viewport: { width: 1440, height: 960 }, colorScheme: "light" });
  page.setDefaultTimeout(8000);
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  page.on("console", m => { if (m.type() === "error") errors.push(m.text()); });
  const $ = selector => page.locator(selector);
  async function shot(name) {
    await page.evaluate(async () => {
      await document.fonts.ready;
      await Promise.all(Array.from(document.images).filter(img => img.offsetWidth).map(img => img.decode()));
    });
    assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), name + " overflows");
    await page.screenshot({ path: path.join(out, name + ".png"), fullPage: true });
    console.log(name, "ok");
  }
  async function submit(selector, message) {
    await $(selector).click();
    await $(".flash").waitFor();
    assert.equal(await $(".flash").textContent(), message);
  }
  await page.goto(admin + "/characters");
  assert.equal(page.url(), admin + "/");
  await shot("sign-in");
  await $("#reveal").click();
  assert.equal(await $("#seed_hex").getAttribute("type"), "text");
  await $("#reveal").click();
  await $("#seed_hex").fill(randomBytes(32).toString("hex"));
  await $(".login .primary").click();
  await $("#character-search").waitFor();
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
  await $("#menu").click();
  await $(".mobile-exit").click();
  await $("#seed_hex").waitFor();
  await shot("mobile-sign-in");
  assert.deepEqual(errors, []);
} finally {
  await browser?.close();
  for (const child of services) child.kill();
  await fs.rm(tmp, { recursive: true, force: true });
}
