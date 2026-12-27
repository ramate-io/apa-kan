// This page stays on the game origin. Only the paired admin can request a
// one-use challenge proof or a roles transaction. Never export a key or token.
const hosts = new Map([
  ['https://ododo.org', 'ododo.org'],
  ['https://staging.ododo.org', 'staging.ododo.org'],
]);
const host = hosts.get(location.origin);
const admin = 'https://admin.' + host;
const text = document.querySelector('#identity');
const button = document.querySelector('button');
const send = (type, fields={}) => parent.postMessage({type, ...fields}, admin);
const minutes = 15 * 60000;
let api, store, keys, signer, current, timer, pending, loading;
const short = id => id.slice(0,8)+'…'+id.slice(-8);
function clear() {
  current = pending = null;
  clearTimeout(timer);
  button.hidden = true;
}
function expire() {
  clear();
  send('locked');
}
async function start() {
  document.querySelector('meta[name="apakan:api-url"]').content = 'https://api.' + host;
  [api, store, keys, signer] = await Promise.all([
    import('./api.js'), import('./store.js'), import('./passkey.js'), import('./bindings.js'),
  ]);
  await api.ready();
  store.channel?.addEventListener('message',expire);
}
function transaction(key, request) {
  if (request.account !== key.account || JSON.parse(request.intent).chain !==
      (host==='ododo.org' ? 'ododo-production-v1' : 'ododo-staging-v1')) throw Error();
  return signer.sign_access(key.seed,key.account,request.intent);
}
async function prepare(request) {
  if (request.repeat) {
    if (!current || request.type!=='review' || Date.now()>=current.until ||
        performance.now()>=current.deadline || request.session!==current.session) return expire();
    const tx = transaction(current.key,request);
    send('signed',{tx,nonce:request.nonce});
    return;
  }
  clear();
  await (loading ??= start());
  const saved = await store.load();
  if (!['ready','locked'].includes(saved.state)) return send('unavailable');
  const info = saved.identity || saved.locked;
  if (request.type==='review' && request.account!==info.account) return send('unavailable');
  const action = request.type==='login' ? 'Continue to Admin' : 'Sign reviewed change';
  text.textContent = 'Game account '+short(info.account)+(saved.locked ? ' · Passkey required' : '');
  if (request.type==='review') {
    const payload = JSON.parse(request.intent).payload;
    text.textContent += payload.grant_id ? ' · Revoke grant '+short(payload.grant_id)
      : ' · Grant '+payload.privilege+' to '+short(payload.account);
  }
  if (request.keep) text.textContent += ' · Allow reviewed changes for 15 minutes in this tab.';
  // Keep just the public identifiers until the user explicitly continues.
  pending = {request, account:info.account, vk:info.vk, locked:saved.locked};
  button.textContent = action;
  button.hidden=false;
  send('available',{nonce:request.nonce});
}
button.onclick = async event => {
  if (!event.isTrusted || !pending || button.disabled) return;
  const choice = pending;
  const {request,account,vk,locked} = choice;
  button.disabled=true;
  try {
    const key = locked ? await keys.unlock(locked) : (await store.load()).identity;
    if (!key || key.account!==account || (vk && vk!==key.vk) || pending!==choice) throw Error();
    let result;
    if (request.type==='login') {
      const {payload} = await api.request('/v1/auth/challenge',{account_id:account,vk_hex:key.vk});
      result = {proof:JSON.parse(signer.challenge(key.seed,account,JSON.stringify(payload)))};
    } else result = {tx:transaction(key,request)};
    if (pending!==choice) return;
    clear();
    if (request.keep) {
      current = {key,session:request.session,until:Date.now()+minutes,deadline:performance.now()+minutes};
      timer = setTimeout(expire,minutes);
    }
    send('signed',{...result,nonce:request.nonce});
  } catch {
    text.textContent='Could not use this key. Check the game account and try again.';
  } finally { button.disabled=false; }
};
if (host && parent!==window && parent===top) {
  window.addEventListener('message',event=>{
    if (event.source!==parent || event.origin!==admin) return;
    const request = event.data;
    if (request?.type==='clear') return clear();
    if (!['login','review'].includes(request?.type)) return;
    prepare(request).catch(expire);
  });
  window.addEventListener('pagehide',clear);
  send('ready');
} else text.textContent='Open this page from Ododo Admin.';
