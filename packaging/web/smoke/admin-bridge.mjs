// Real secure origins, intercepted before the network. Only the disposable
// server receives API requests. Never use a real profile, credential or ledger.
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import path from 'node:path';

export async function bridgeSmoke({browser,api,admin,adminKey,guestId,guard,root,out}) {
  const game='https://staging.ododo.org', panel='https://admin.staging.ododo.org';
  const ctx=await browser.newContext({serviceWorkers:'block',viewport:{width:390,height:844}});
  const page=await ctx.newPage();
  guard(page);
  const errors=[];
  page.on('pageerror',e=>errors.push(e.name));
  page.setDefaultTimeout(10000);
  let registrations=0;
  await ctx.route('**/*',async route=>{
    const request=route.request();
    const {origin,pathname,search}=new URL(request.url());
    if (origin===game) {
      if (pathname==='/') return route.fulfill({contentType:'text/html',body:'<meta name="apakan:api-url" content="https://api.staging.ododo.org">'});
      if (!/^\/account\/[a-zA-Z_.-]+\.(html|js|wasm)$/.test(pathname)) return route.abort();
      const name=path.basename(pathname);
      const dir=name.startsWith('bindings') ? (process.env.ADMIN_BINDINGS_DIR||path.join(root,'dist/admin')) : path.join(root,'apa-kan/game/web/account');
      const contentType=name.endsWith('.wasm')?'application/wasm':name.endsWith('.html')?'text/html':'text/javascript';
      return route.fulfill({contentType,body:await fs.readFile(path.join(dir,name))});
    }
    const backend=origin==='https://api.staging.ododo.org';
    if (!backend && origin!==panel) return route.abort();
    if (pathname==='/auth/register') registrations++;
    const headers={'access-control-allow-origin':game,'access-control-allow-headers':'content-type','access-control-allow-methods':'GET, POST, OPTIONS'};
    if (request.method()==='OPTIONS') return route.fulfill({status:204,headers});
    const incoming=await request.allHeaders();
    const response=await fetch((backend?api:admin)+pathname+search,{
      method:request.method(),body:request.postDataBuffer()||undefined,redirect:'manual',
      headers:{'content-type':incoming['content-type']||'','cookie':incoming.cookie||''},
    });
    for (const key of ['set-cookie','content-type','location','content-security-policy','cache-control']) {
      if (response.headers.has(key)) headers[key]=response.headers.get(key);
    }
    await route.fulfill({status:response.status,headers,body:Buffer.from(await response.arrayBuffer())});
  });
  await page.goto(game);
  await page.evaluate(async seed=>{
    const api=await import('/account/api.js');
    const store=await import('/account/store.js');
    await api.ready();
    await store.load();
    await store.save(api.identify(seed));
  },adminKey);
  await page.goto(panel);
  const q=s=>page.locator(s);
  await q('#use-game').waitFor();
  assert(await q('#seed_hex').isHidden());
  assert(await q('#storage').isHidden());
  assert(await q('#generate').isHidden());
  await page.evaluate(()=>document.fonts.ready);
  await page.screenshot({path:path.join(out,'mobile-ododo-login.png'),fullPage:true});
  await page.setViewportSize({width:1440,height:900});
  assert.equal(await q('header').count(),1);
  await page.evaluate(()=>new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(()=>done()))));
  await page.screenshot({path:path.join(out,'desktop-ododo-login.png')});
  await page.setViewportSize({width:390,height:844});
  await q('#keep-open').check();
  await q('#use-game').click();
  const frame=page.frameLocator('#game-dialog iframe');
  await frame.locator('button').click();
  await q('#signing-window').waitFor();
  assert.equal(await q('#seed_hex').count(),0);
  await q('a.entry[data-id="'+guestId+'"]').click();
  await q('a.remove').first().click();
  await q('#revoke-form button[type=submit]').click();
  await q('#sign-form,.flash').first().waitFor();
  await q('#confirm-unlocked').click();
  await q('.flash').waitFor();
  assert.match(await q('.flash').innerText(),/Access revoked/);
  assert.equal(await q('a.entry[data-id="'+guestId+'"]').count(),0);
  await q('a[href="/access?tab=grant"].primary').click();
  await q('#recipient').fill(guestId);
  await q('#grant-role').selectOption('auditor');
  await q('#grant-form button[type=submit]').click();
  await q('#sign-form,.flash').first().waitFor();
  await q('#confirm-unlocked').click();
  await q('.flash').waitFor();
  assert.match(await q('.flash').innerText(),/Access granted/);
  await q('a.entry[data-id="'+guestId+'"] .account-name').waitFor();
  assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  await page.screenshot({path:path.join(out,'mobile-admin-bridge.png'),fullPage:true});
  await page.evaluate(()=>{
    const now=Date.now();
    Date.now=()=>now+901000;
    document.dispatchEvent(new Event('visibilitychange'));
  });
  assert.equal(await q('#signing-window').count(),0);
  assert.equal(await q('#game-dialog').count(),0);
  await ctx.clearCookies();
  const cdp=await ctx.newCDPSession(page);
  await cdp.send('WebAuthn.enable');
  await cdp.send('WebAuthn.addVirtualAuthenticator',{options:{
    protocol:'ctap2',ctap2Version:'ctap2_1',transport:'internal',
    hasResidentKey:true,hasUserVerification:true,hasPrf:true,
    isUserVerified:true,automaticPresenceSimulation:true,
  }});
  await page.goto(game);
  await page.evaluate(async ()=>{
    const api=await import('/account/api.js');
    const store=await import('/account/store.js');
    const keys=await import('/account/passkey.js');
    await api.ready();
    const {identity}=await store.load();
    const locked=await keys.backup(identity);
    await store.save(identity,locked);
  });
  await page.goto(panel);
  await q('#use-game').click();
  await frame.getByText(/Passkey required/).waitFor();
  await frame.locator('button').click();
  await q('#character-search').waitFor();
  assert.equal(await q('#signing-window').count(),0);
  await page.goto(panel+'/access');
  await q('a.entry[data-id="'+guestId+'"]').click();
  await q('a.remove').first().click();
  await q('#revoke-form button[type=submit]').click();
  await q('#use-game').click();
  await frame.getByText(/Passkey required/).waitFor();
  await q('#game-dialog > button').click();
  assert.equal(await q('#sign-form [name=transaction]').inputValue(),'');
  assert.equal(registrations,0);
  assert.deepEqual(errors,[]);
  await ctx.close();
  console.log('Existing game cache, reviewed revocation and grant, no registration, mobile names and expiry ok');
}
