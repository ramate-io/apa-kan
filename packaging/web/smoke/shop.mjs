// Run after building web, server, migration job and admin. Real application
// accounts, catalog, receipts and PostgreSQL. Only the loopback provider is fake.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { randomBytes } from "node:crypto";
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { setTimeout as wait } from "node:timers/promises";
import { chromium } from "playwright";
import jsQR from "jsqr";
import { scratch } from "./admin-postgres.mjs";

const bin = path.resolve(process.env.CARGO_TARGET_DIR || "target","debug");
const root = path.resolve("dist/web");
const out = process.env.SMOKE_OUT;
const origin = "http://127.0.0.1:3340", api = "http://127.0.0.1:3341", panel = "http://127.0.0.1:3342";
fs.accessSync(root+"/account/shop.js");
const pg = scratch();
const web = http.createServer((req,res) => {
  const file = new URL(req.url,origin).pathname;
  if (file === "/") {
    res.setHeader("Content-Type","text/html");
    return res.end(fs.readFileSync(root+"/index.html","utf8")
      .replace(/name="apakan:api-url" content="[^"]*"/, 'name="apakan:api-url" content="'+api+'"'));
  }
  // Exercise the same Shop and WASM signer without starting two GPU renderers.
  if (file === "/apa-kan.js") {
    res.setHeader("Content-Type","text/javascript");
    return res.end("export default function init() {}");
  }
  const type = {".css":"text/css",".js":"text/javascript",".wasm":"application/wasm",
    ".ttf":"font/ttf",".png":"image/png",".svg":"image/svg+xml"}[path.extname(file)];
  if (!type || !fs.existsSync(root+file)) return res.writeHead(404).end();
  res.setHeader("Content-Type",type);
  fs.createReadStream(root+file).pipe(res);
});
const services = [];
async function launch(name, env, url) {
  const proc = spawn(path.join(bin,name),[],{env,stdio:"ignore"});
  services.push(proc);
  for (let n=0;n<120 && proc.exitCode===null;n++) {
    if (await fetch(url).then(r=>r.ok).catch(()=>false)) return;
    await wait(150);
  }
  throw Error(name+" unavailable");
}
const link = (p,name)=>p.getByRole("link",{name,exact:true}).first().click();
const click = (p,name)=>p.getByRole("button",{name}).first().click();
async function shot(page,name) {
  if (!out) return;
  await page.bringToFront();
  fs.mkdirSync(out,{recursive:true});
  for (const width of [1280,390,320]) {
    await page.setViewportSize({width,height:900});
    const height = await page.evaluate(async()=>{
      window.scrollTo(0,0);
      await document.fonts.ready;
      const shop = document.querySelector("#shop");
      if (shop) shop.scrollTop = 0;
      await Promise.race([Promise.all([...document.images].filter(img=>img.offsetWidth).map(img=>{
        img.loading = "eager";
        return img.decode();
      })),new Promise((_,reject)=>setTimeout(()=>reject(Error("Image decode timed out")),12000))]);
      if (document.querySelector(".qr,.secret,#seed_hex")) throw Error("Unsafe screenshot");
      if (shop && shop.scrollWidth > shop.clientWidth+1) throw Error("Shop overflow");
      return shop?.scrollHeight || 0;
    });
    if(height>900) await page.setViewportSize({width,height:height+8});
    await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve()))));
    await page.screenshot({path:path.join(out,name+"-"+width+".png"),fullPage:!height,
      mask:[page.locator(".identity,.account-id,.account-chip,.actor,.user-card,.order-id,.pack-fields details .slug")],
      maskColor:"#315b53"});
    assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1),name+" overflow "+width);
  }
  await page.setViewportSize({width:1280,height:900});
}
const catalog = async()=> (await (await fetch(api+"/v1/shop/offers")).json()).offers;
const receipts = ()=>pg.sql("SELECT body FROM shop_orders ORDER BY id").split("\n").filter(Boolean).map(JSON.parse);
let browser;
try {
  pg.migrate(bin,"pre");
  pg.migrate(bin,"pre");
  const env = {...pg.server,APA_KAN_ALLOW_FIRST_ADMIN:"1",ODODO_ENV:"local",ODODO_PAYMENT_MODE:"mock",
    ODODO_PURCHASES:"1",APAKAN_CORS_ORIGINS:origin,ODODO_API_ORIGIN:api,PORT:"3341"};
  await launch("apa-kan-server",env,api+"/health");
  await launch("apa-kan-admin",{APA_KAN_SERVER_URL:api,ADMIN_PORT:"3342"},panel);
  web.listen(3340,"127.0.0.1"); await once(web,"listening");
  browser=await chromium.launch({executablePath:process.env.CHROMIUM_PATH || undefined});
  const admin=await (await browser.newContext()).newPage();
  admin.setDefaultTimeout(8000);
  await admin.goto(panel);
  await admin.locator("#manual > summary").click();
  await admin.locator("#seed_hex").fill(randomBytes(32).toString("hex"));
  await admin.locator("#login-submit").click();
  await admin.locator("#character-search").waitFor();
  const pin=pg.sql("SELECT encode(account_id,'hex') FROM accounts");
  const operator=(await (await fetch(api+"/v1/ledger")).json()).operator;
  pg.migrate(bin,"developed-check",pin,operator);
  pg.migrate(bin,"audit");
  await link(admin,"Packs");
  await link(admin,"New pack");
  const field = n=>admin.locator('#pack-editor [name="'+n+'"]');
  await field("sku").fill("garden");
  await field("name").fill("Garden collection");
  await field("description").fill("A surprise selection from the illustrated garden.");
  await field("price").fill("2.999");
  assert.equal(await field("price").evaluate(x=>x.checkValidity()),false);
  await field("price").fill("2.99");
  const draws = field("draw_count");
  await draws.fill("0");
  assert.equal(await draws.evaluate(x=>x.checkValidity()),false);
  await draws.fill("28");
  assert.equal(await draws.evaluate(x=>x.checkValidity()),false);
  await field("art").selectOption({index:1});
  await draws.fill("3");
  await shot(admin,"editor");
  assert.equal(await field("price").evaluate(x=>x.checkValidity()),true);
  assert.equal(await admin.locator(".preview-total").innerText(),"3 draws");
  await click(admin,"Save draft");
  assert.equal((await catalog()).length,0);
  async function publish(name) {
    await link(admin,"Review");
    await admin.locator('[name="confirm"]').check();
    await shot(admin,name);
    await click(admin,/^Publish$/);
    await admin.locator('a[href*="view=edit"]').first().waitFor();
  }
  await publish("review");
  const [a] = await catalog();
  assert.equal(a.cents,299);
  assert.equal(a.draw_count,3);
  assert.deepEqual(a.items,[]);
  assert.equal(a.pool.length,15);
  assert.equal(new Set(a.pool.map(item=>item.grant.core_tile_id)).size,15);
  assert.ok(a.pool.every(item=>item.quantity===1));
  console.log("Admin A published");
  async function player(browse=false) {
    const p=await (await browser.newContext()).newPage();
    p.setDefaultTimeout(15000);
    await p.goto(origin+(browse?"":"/?shop=offers"));
    if(browse) {
      await click(p,"Browse shop");
      await click(p,"Review pack");
      assert.equal(await p.getByRole("button",{name:/Buy for/}).count(),0);
      await click(p,"Sign in to buy");
    }
    await p.locator('[data-target="create"]').first().click();
    await p.locator("#accounts form button").click();
    await p.locator('[data-action="play"]').click();
    await p.locator("#shop .shop-card").first().waitFor();
    return p;
  }
  async function checkOdds(p,offer) {
    const odds=p.locator("#shop .shop-odds");
    await odds.getByText("1 in 15 chance per design on every draw").waitFor();
    await odds.getByText(/independent.*repeat.*No specific design is guaranteed/).waitFor();
    await odds.getByText(/bound to your Ododo account.*No trading or cash value/).waitFor();
    assert.deepEqual(await odds.locator(".shop-pool li strong").allTextContents(),offer.pool.map(item=>item.label));
    await p.locator(".shop-price").getByText(offer.draw_count+" random tiles").waitFor();
  }
  async function checkDraws(p,order) {
    const rows=p.locator("#shop .shop-lines li");
    await rows.first().waitFor();
    assert.deepEqual(await rows.locator("strong:not(.shop-qty)").allTextContents(),order.drawn.map(item=>item.label));
    assert.deepEqual(await rows.locator(".shop-note:first-child").allTextContents(),
      order.instances.map((id,i)=>"Draw "+(i+1)+" · Copy #"+id));
  }
  async function buyer(offer) {
    const price=offer.cents;
    const p=await player();
    if (price===299) await shot(p,"offers");
    await click(p,/Review pack/i);
    await p.getByRole("button",{name:/Buy for/}).waitFor();
    await checkOdds(p,offer);
    assert.equal(await p.locator(".shop-pool li:visible").count(),15);
    assert.equal(await p.locator(".shop-lines li").count(),0);
    if (price===299) await shot(p,"buyer-review");
    const request=p.waitForRequest(r=>r.url()===api+"/v1/shop/checkout" && r.method()==="POST");
    await click(p,/Buy for/);
    const body=(await request).postDataJSON();
    assert.equal(body.draw_count,offer.draw_count);
    assert.deepEqual(Object.keys(body).sort(),["draw_count","intent","revision","sku"]);
    await p.waitForURL(api+"/v1/shop/mock/*");
    await p.getByText("Pay demo USD "+(price===299?"2.99":"4.99")).waitFor();
    return p;
  }
  async function pay(p,offer,count) {
    await click(p,/Pay demo/);
    await p.waitForURL(origin+"/?shop=return*");
    await p.locator("#shop").waitFor();
    const order = receipts().find(r=>r.id===new URL(p.url()).searchParams.get("order"));
    assert.equal(order.fulfillment,"delivered");
    assert.equal(order.instances.length,count);
    assert.deepEqual(order.offer,offer);
    assert.equal(new Set(order.instances).size,count);
    assert.equal(order.drawn.length,count);
    for (const item of order.drawn) {
      assert.deepEqual(item,offer.pool.find(t=>t.grant.core_tile_id===item.grant.core_tile_id));
    }
    await checkDraws(p,order);
    await p.reload();
    await p.locator("#shop").waitFor();
    await p.getByText(/delivered|received|complete|added to/i).first().waitFor();
    await checkOdds(p,offer);
    await checkDraws(p,order);
    assert.deepEqual(receipts().find(r=>r.id===order.id).drawn,order.drawn);
    if(count===3) {
      await shot(p,"receipt");
      await click(p,/My tiles/i);
      await p.locator("#shop img").first().waitFor();
      await checkDraws(p,order);
      await shot(p,"owned");
    }
    console.log("Frozen revision",offer.revision,"delivered", count, "copies");
    return order.id;
  }
  async function linkedDevice(owner,orderId) {
    const other=await browser.newPage();
    other.setDefaultTimeout(20000);
    await other.goto(origin+"/?shop=offers");
    const act=(p,name)=>p.locator('[data-action="'+name+'"]').first().click();
    await act(other,"claim");
    await act(other,"link");
    const pixels=await other.locator(".qr").evaluate(async img=>{
      await img.decode();
      const canvas=document.createElement("canvas");
      canvas.width=canvas.height=512;
      const ctx=canvas.getContext("2d");
      ctx.drawImage(img,0,0,512,512);
      return Array.from(ctx.getImageData(0,0,512,512).data);
    });
    const url=jsQR(new Uint8ClampedArray(pixels),512,512)?.data;
    assert.ok(url && url===await other.locator(".link code").first().textContent());
    const approval=await owner.context().newPage();
    await approval.goto(url);
    assert.ok(await approval.locator(".fingerprint").textContent()===await other.locator(".fingerprint").textContent());
    await act(approval,"approve");
    await act(other,"consentLink");
    await act(other,"play");
    await click(other,"Receipts");
    await click(other,"View receipt");
    await other.getByRole("heading",{name:"Delivered"}).waitFor();
    assert.ok((await other.locator(".order-id").innerText()).includes(orderId));
    await click(other,"My tiles");
    await other.locator(".shop-record").waitFor();
    assert.equal(await other.getByRole("button",{name:"Use in deck"}).count(),0);
    assert.equal(await other.locator(".shop-qty").evaluateAll(q=>q.reduce((sum,x)=>sum+Number(x.textContent.slice(1)),0)),3);
    await checkDraws(other,receipts().find(r=>r.id===orderId));
    await shot(other,"linked-tiles");
    await approval.close();
    await other.close();
    console.log("Second device received the same private receipt and three copies through QR linking");
  }
  // Only the local web response is substituted here. Legacy offers cannot
  // be authored now, and real random draws must never be forced to repeat.
  async function receiptFixtures(p) {
    const duplicate=b.pool.find(line=>line.grant.generation_id===4);
    const repeated={
      id:"1".repeat(32), payment:"paid", fulfillment:"delivered", mode:"sandbox",
      environment:"staging", playable:true, created_at:1700000000, instances:[101,102],
      offer:{...b,demo:false,items:[duplicate,duplicate]},
    };
    const legacy={
      ...repeated,id:"2".repeat(32),instances:[103,104],
      offer:{...b,sku:"classic",name:"Classic garden",demo:false,items:[{...duplicate,quantity:2}]},
    };
    delete legacy.offer.draw_count;
    delete legacy.offer.pool;
    const pattern=api+"/v1/shop/orders**";
    await p.route(pattern,route=>{
      const req=route.request();
      if(req.method()!=="GET") return route.continue();
      const value=req.url().endsWith("/orders") ? {orders:[repeated,legacy]}
        : req.url().endsWith(legacy.id) ? legacy : repeated;
      return route.fulfill({json:value,headers:{"Access-Control-Allow-Origin":origin}});
    });
    try {
      await click(p,"Receipts");
      const classic=p.locator(".shop-record").filter({hasText:"Classic garden"});
      await click(classic,"View receipt");
      await p.locator(".shop-price").getByText("2 tiles").waitFor();
      assert.equal(await p.locator(".shop-odds").count(),0);
      assert.equal(await p.locator(".shop-qty").innerText(),"×2");
      await p.locator(".shop-lines summary").click();
      await p.getByText("#103 · #104").waitFor();
      await click(p,"View my tiles");
      const copies=p.locator(".shop-record").filter({hasText:b.name});
      for(const slot of [1,2]) {
        await click(copies,"Use in deck");
        await click(p,new RegExp("^Replace slot "+slot+"$"));
        await copies.getByRole("button",{name:"Restore starter in slot "+slot}).waitFor();
      }
      assert.equal(await copies.getByRole("button",{name:"Use in deck"}).count(),0);
      await click(p,"View online deck");
      for(const slot of [1,2]) {
        await p.locator('.shop-slot[data-slot="'+slot+'"]').getByText("Owned #"+(100+slot)).waitFor();
      }
      await click(p,"Restore all starter tiles");
      await p.getByText(/All starter tiles restored/).waitFor();
      assert.equal(await copies.getByRole("button",{name:"Use in deck"}).count(),2);
      console.log("Isolated fixed receipt and independent deck slots for repeated designs passed");
    } finally {
      await p.unroute(pattern);
    }
  }
  const tab = await admin.context().newPage();
  await tab.goto(panel+"/packs?sku=garden&view=edit");
  await tab.locator('[name=price]').fill("7.99");
  await link(admin,"Duplicate");
  assert.equal(await field("sku").inputValue(),"");
  assert.equal(await draws.inputValue(),"3");
  await field("sku").fill("copy");
  await click(admin,"Save draft");
  assert.equal((await catalog()).length,1);
  await admin.goto(panel+"/packs?sku=garden");
  const stale = await player(true);
  await click(stale,"Review pack");
  await stale.getByRole("button",{name:/Buy for/}).waitFor();
  const first=await buyer(a);
  assert.deepEqual(receipts()[0].drawn ?? [],[]);
  await link(admin,"Edit draft");
  await draws.fill("2");
  await field("price").fill("4.99");
  await click(admin,"Save draft");
  assert.deepEqual((await catalog())[0],a);
  await click(tab,"Save draft");
  await tab.getByText(/Draft not saved/).waitFor();
  await tab.close();
  await publish("reprice");
  const [b]=await catalog();
  assert.equal(b.cents,499);
  assert.equal(b.draw_count,2);
  assert.notEqual(a.revision,b.revision);
  await click(stale,/Buy for/);
  await stale.getByText(/changed or was retired/).waitFor();
  assert.equal(receipts().length,1);
  await shot(stale,"stale");
  const orderId=await pay(first,a,3);
  await linkedDevice(first,orderId);
  assert.equal((await fetch(api+"/v1/shop/orders/"+orderId)).status,401);
  await stale.goto(origin+"/?shop=return&order="+orderId);
  await stale.getByText(/receipt is unavailable/).waitFor();
  await click(stale,"Receipts");
  await stale.getByText("No orders yet.").waitFor();
  await click(stale,"Packs");
  await click(stale,"Review pack");
  await click(stale,/Buy for/);
  await click(stale,/Cancel/);
  await stale.getByText(/Checkout cancelled/).waitFor();
  await checkOdds(stale,b);
  assert.equal(await stale.locator("#shop .shop-lines li").count(),0);
  await shot(stale,"cancelled");
  await click(stale,"Resume checkout");
  await click(stale,/Decline/);
  await stale.getByText(/Payment failed/).waitFor();
  assert.equal(receipts().length,2);
  await shot(stale,"failed");
  await click(stale,"Back to packs");
  await click(stale,"Review pack");
  await click(stale,/Buy for/);
  await click(stale,/Expire/);
  await stale.getByText(/Checkout expired/).waitFor();
  await shot(stale,"expired");
  await click(stale,"Receipts");
  await stale.getByText(/Payment failed/).waitFor();
  await click(stale,"Packs");
  await click(stale,"Review pack");
  await stale.getByRole("button",{name:/Buy for/}).waitFor();
  console.log("Stale edit, stale review, receipt privacy, cancellation, decline, retry and expiration passed");
  const second=await buyer(b);
  await link(admin,"Retire");
  await admin.locator('[name="confirm"]').check();
  await click(admin,"Confirm retirement");
  assert.equal((await catalog()).length,0);
  await click(stale,/Buy for/);
  await stale.getByText(/changed or was retired/).waitFor();
  await pay(second,b,2);
  const delivered=receipts().filter(r=>r.fulfillment==="delivered");
  assert.equal(receipts().length,4);
  assert.equal(delivered.length,2);
  assert.ok(receipts().filter(r=>r.fulfillment!=="delivered").every(r=>!r.drawn?.length && !r.instances.length));
  assert.equal(new Set(delivered.map(r=>r.buyer)).size,2);
  assert.equal(pg.sql("SELECT count(*) FROM shop_bindings"),"0");
  assert.equal(pg.sql("SELECT count(*) FROM tile_instances WHERE origin <> 'starter'"),"0");
  pg.migrate(bin,"developed-check",pin,operator);
  await receiptFixtures(first);
  pg.migrate(bin,"post");
  console.log("Retirement, reload, buyer separation, PostgreSQL and demo isolation passed");
} finally {
  await browser?.close();
  web.close();
  for(const proc of services.reverse()) {
    if(proc.exitCode===null && proc.pid) {const done=once(proc,"exit");proc.kill();await done;}
  }
  pg.close();
}
