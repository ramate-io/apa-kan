// Admin keys never enter a form field with a name, a request, or Web Storage.
import {configure,lock,openAccess,submitReview,useGame} from './access-session.js';
import init, * as signer from './bindings.js';

const $ = s => document.querySelector(s);
let login, review, form, field, status;
const encode = s => new TextEncoder().encode(s);
const hex = value => Array.from(new Uint8Array(value), b => b.toString(16).padStart(2, '0')).join('');
const bytes = s => Uint8Array.from(s.match(/../g), b => parseInt(b, 16));
const random = n => crypto.getRandomValues(new Uint8Array(n));
const short = s => s.slice(0,8) + '…' + s.slice(-8);

function message(text, error = false) {
  status.classList.toggle('err', error);
  status.textContent = text;
}
async function post(path, data) {
  const res = await fetch(path, {method:'POST', headers:{'Content-Type':'application/json'},
    body:JSON.stringify(data), redirect:'error', credentials:'same-origin'});
  if (res.status === 429) throw Error('Too many attempts. Try again in a minute.');
  if (path==='/auth/challenge' && (res.status===401 || res.status===404))
    throw Error('No active account matches. Check your recovery words or seed and the original account ID.');
  if (!res.ok) throw Error('Sign-in failed. Check the key, public ID and active access.');
  return res.status === 204 ? null : res.json();
}

// One record per admin origin. Wait for the write to commit before reporting success.
async function vault(action, value) {
  return new Promise((resolve, reject) => {
    const fail = () => reject(Error('Browser storage unavailable. Use your key without saving.'));
    const open = indexedDB.open('ododo-admin', 1);
    open.onupgradeneeded = () => open.result.createObjectStore('signers');
    open.onerror = open.onblocked = fail;
    open.onsuccess = () => {
      const db = open.result;
      try {
        const tx = db.transaction('signers', action === 'get' ? 'readonly' : 'readwrite');
        const store = tx.objectStore('signers');
        const req = action === 'put' ? store.put(value, 'current') : store[action]('current');
        tx.oncomplete = () => resolve(req.result);
        tx.onabort = tx.onerror = fail;
      } catch { fail(); } finally { db.close(); }
    };
  });
}
const aad = ({account,vk}) => encode(JSON.stringify([location.origin,account,vk]));
async function credential(account, id) {
  if (!isSecureContext || !window.PublicKeyCredential) throw Error('Passkeys need a compatible secure browser.');
  const common = {challenge:random(32),timeout:60000,extensions:{prf:{eval:{first:signer.prf_input()}}}};
  const result = id ? await navigator.credentials.get({publicKey:{...common,rpId:location.hostname,
    userVerification:'required',allowCredentials:[{type:'public-key',id:bytes(id)}]}}) :
    await navigator.credentials.create({publicKey:{...common,
      rp:{name:'Ododo Admin',id:location.hostname},
      user:{id:bytes(account), name:'admin-'+account.slice(0,12),displayName:'Admin '+short(account)},
      pubKeyCredParams:[-7,-257,-8].map(alg => ({type:'public-key',alg})),
      authenticatorSelection:{residentKey:'required',userVerification:'required'}}});
  if (!result || (id && hex(result.rawId)!==id) ||
      (result.response.userHandle && hex(result.response.userHandle)!==account)) throw Error('Wrong passkey.');
  const prf = result.getClientExtensionResults().prf?.results?.first;
  if (!id && !prf) return credential(account, hex(result.rawId));
  if (prf?.byteLength !== 32) throw Error('This passkey cannot protect your key. Try a provider with PRF support.');
  return {id:hex(result.rawId), secret:hex(prf)};
}
async function protect(seed, account, vk, mode) {
  const record = {account,vk,mode};
  if (mode === 'passkey') {
    const {id,secret} = await credential(account);
    record.wrapped = signer.wrap(seed,account,id,secret);
    record.id = id;
    if (signer.unwrap(record.wrapped,account,secret)!==seed) throw Error('Passkey verification failed.');
  } else if (mode === 'device') {
    record.key = await crypto.subtle.generateKey({name:'AES-GCM',length:256},false,['encrypt','decrypt']);
    record.iv = random(12);
    record.cipher = await crypto.subtle.encrypt({name:'AES-GCM',iv:record.iv,additionalData:aad(record)},record.key,bytes(seed));
  } else throw Error('Choose how to save the key.');
  return record;
}
async function unlock(r) {
  let seed;
  if (r.mode === 'passkey') {
    const {secret} = await credential(r.account,r.id);
    seed = signer.unwrap(r.wrapped,r.account,secret);
  } else if (r.mode === 'device') {
    seed = hex(await crypto.subtle.decrypt({name:'AES-GCM',iv:r.iv,additionalData:aad(r)},r.key,r.cipher));
  }
  if (!seed || JSON.parse(signer.public_key(seed)).vk!==r.vk) throw Error('Check the saved key.');
  return seed;
}
function button(text, fn) {
  const el = document.createElement('button');
  el.type='button';
  el.className='btn';
  el.textContent=text;
  el.onclick=fn;
  return el;
}
function showId(account) {
  const panel = $('#public-id');
  const id = document.createElement('code');
  id.textContent=account;
  const copy = button('Copy public ID', async () => {
    try { await navigator.clipboard.writeText(account); copy.textContent='Copied'; }
    catch { message('Select and copy the public ID above.'); }
  });
  panel.replaceChildren('Share this ID with your administrator.', id, copy);
  panel.hidden=false;
}
let saved;
async function displaySaved() {
  saved = await vault('get');
  const box = $('#saved');
  box.replaceChildren();
  box.hidden=true;
  if (!saved || (review && (saved.account!==form.dataset.account))) return;
  const use = button(saved.mode==='passkey' ? (review?'Sign with passkey':'Unlock with passkey') : (review?'Sign with saved key':'Use saved key'), () => run(saved));
  use.id='unlock';
  box.append('Saved here · '+short(saved.account), document.createElement('br'), use);
  if (login) box.append(button('Forget', async () => {
    if (!confirm('Remove this browser’s saved key? Keep a separate backup to sign in again.')) return;
    try { await vault('delete'); await displaySaved(); message('Saved key removed from this browser.'); }
    catch { message('Could not remove this key. Check browser storage.',true); }
  }));
  box.hidden=false;
}
// The only source of a registration seed is Web Crypto. Recovery input never
// becomes a candidate for creation, even after a failed lookup.
let generated=null;
function resetSetup() {
  if (!login) return;
  generated=null;
  $('#words').textContent='';
  $('#display-name').value='';
  $('#manual').open=false;
  $('#manual').hidden=false;
  $('#backup').hidden=true;
  $('#generate').hidden=false;
  $('#backed').checked=false;
  $('#login-submit').hidden=false;
  $('#create-submit').hidden=true;
  $('#setup').open=false;
  field.disabled=false;
  $('#account_id').disabled=false;
}
let busy=false;
async function run(record,fromGame=false,unlocked=null,create=false) {
  if (busy) return;
  busy=true;
  const submit = create ? $('#create-submit') : form.querySelector('button[type=submit]');
  const candidate = generated;
  submit.disabled=true;
  try {
    if (create && (!candidate || !$('#backed').checked)) {
      $('#setup').open=true;
      return message('Save your recovery words and confirm before continuing.',true);
    }
    if (candidate && !create) return message('Complete or cancel account creation first.',true);
    if (login) $('#public-id').hidden=true;
    message('Checking your key…');
    const keep=!!unlocked || $('#keep-open').checked;
    if (fromGame) {
      const result=await useGame(review,keep,!!unlocked);
      field.value='';
      if (review) {
        await submitReview(review,result.tx,keep && !unlocked ?
          {bridge:result.bridge,account:review.dataset.account,keyId:review.dataset.key} : null);
      } else {
        const verified=await post('/login',result.proof);
        const keyId=verified.key_id;
        await enter(verified,{bridge:result.bridge,account:verified.account,keyId},keep);
      }
      return;
    }
    const text = create ? '' : field.value.trim();
    if (!create && !record && !unlocked && !/^[a-f0-9]{64}$/i.test(text) && text.split(/\s+/).length!==24)
      throw Error('Enter 24 recovery words or a 64-character hexadecimal seed.');
    const seed = create ? candidate : unlocked ? unlocked.seed : record ? await unlock(record) :
      (/^[a-f0-9]{64}$/i.test(text) ? text.toLowerCase() : signer.from_phrase(text));
    const {account:own,vk} = JSON.parse(signer.public_key(seed));
    if (review) {
      const tx = signer.sign_access(seed,review.dataset.account,review.dataset.intent);
      field.value='';
      await submitReview(review,tx,keep && !unlocked && own===review.dataset.key ?
        {seed,account:review.dataset.account,keyId:own} : null);
      return;
    }
    const account = create ? own : record?.account || $('#account_id').value.trim().toLowerCase() || own;
    const mode = record ? 'none' : $('#storage').value;
    if (mode!=='none' && saved && !confirm('Replace the saved key on this browser? Keep your previous backup.')) return;
    const identity = {account_id:account,vk_hex:vk};
    // Check the active identity before asking a password manager to create a
    // credential. Older servers may answer with registration data instead.
    async function challenge() {
      const result = await post('/auth/challenge',identity);
      if (!result?.payload) throw Error('This account is unavailable. Check the original account ID.');
      return result.payload;
    }
    const existing = create ? null : await challenge();
    const wrapped = mode==='none' ? null : await protect(seed,account,vk,mode);
    if (create) {
      const {chain} = await post('/auth/registration-info',{});
      if (generated!==candidate || !$('#backed').checked) return;
      const payload = {type:'account.register',label:$('#display-name').value.trim()};
      await post('/auth/register',JSON.parse(signer.sign(candidate,own,chain,0n,'0'.repeat(64),JSON.stringify(payload))));
    }
    const payload = existing || await challenge();
    const proof = signer.challenge(seed,account,JSON.stringify(payload));
    const result = await post('/login',JSON.parse(proof));
    if (result.account!==account) throw Error('Account mismatch.');
    field.value='';
    resetSetup();
    if (wrapped) {
      try { await vault('put',wrapped); await displaySaved(); }
      catch {
        message('Key was not saved. Keep your original backup.',true);
        if (result.elevated) status.append(button('Continue without saving',()=>location.replace('/characters')));
        return;
      }
    }
    await enter(result,{seed,account,keyId:own},keep);
  } catch (err) {
    if (fromGame || unlocked) lock();
    message(err.name === 'NotAllowedError' ? 'Passkey cancelled or unavailable. Retry or choose “Don’t save”.' :
      (err.constructor===Error ? err.message : 'Could not unlock this key. Check the browser and try again.'),true);
  } finally { busy=false; submit.disabled=false; }
}

async function enter(result,key,keep) {
  resetSetup();
  if (!result.elevated) {
    lock();
    showId(result.account);
    message('Sign in again once approved.');
  } else if (keep && result.manage) {
    await openAccess(key);
  } else location.replace('/characters');
}

window.addEventListener('pagehide', () => { if (field) field.value=''; resetSetup(); });
async function bind() {
  login=$('#admin-login');
  review=$('#sign-form');
  form=login||review;
  field=$('#seed_hex');
  status=$('#auth-status');
  $('#invite')?.addEventListener('click', async event => {
    const link = location.origin+'/#setup';
    const el = event.currentTarget;
    try { await navigator.clipboard.writeText(link); el.textContent='Setup link copied'; }
    catch { prompt('Copy the setup link',link); }
  });
  if (form) {
    form.addEventListener('submit', event => { event.preventDefault(); run(null); });
    configure(review,bind,()=>run(null,true),key=>run(null,!!key.bridge,key));
    if (login) {
      const setup=$('#setup'), manual=$('#manual');
      setup.open = location.hash==='#setup';
      window.addEventListener('hashchange',()=>{
        if (login && location.hash==='#setup') setup.open=true;
      });
      setup.addEventListener('toggle',()=>{
        if (setup.open) {
          manual.open=false;
          if ($('#backup').hidden) field.value='';
        } else if (!$('#backup').hidden) {
          // Never discard an unconfirmed recovery phrase by collapsing setup.
          setup.open=true;
        }
      });
      manual.addEventListener('toggle',()=>{
        if (manual.open) setup.open=false;
        else if ($('#backup').hidden) field.value='';
      });
      $('#storage').onchange = e => {
        $('#storage-note').textContent = {
          none:'',
          passkey:'Unlock on this browser with a passkey. Keep a separate backup for other devices.',
          device:'Anyone using this browser profile can sign in. Use only on a private device.'
        }[e.target.value];
      };
      $('#cancel-setup').onclick = () => { field.value=''; resetSetup(); message(''); };
      $('#create-submit').onclick=()=>run(null,false,null,true);
      $('#generate').onclick = () => {
        if (busy || generated) return;
        $('#manual').hidden=true;
        field.value='';
        field.disabled=true;
        generated=hex(random(32));
        $('#account_id').value='';
        $('#account_id').disabled=true;
        $('#words').textContent=signer.phrase(generated);
        $('#backup').hidden=false;
        $('#generate').hidden=true;
        $('#login-submit').hidden=true;
        $('#create-submit').hidden=false;
        message('');
        $('#backed').focus();
      };
      $('#generate').disabled=true;
    }
    try {
      if (!signerReady) { await init(); signerReady=true; }
      if (login) $('#generate').disabled=false;
      form.querySelector('button[type=submit],#login-submit').disabled=false;
      await displaySaved().catch(()=>{});
    } catch { message('The signing module could not load. Reload before entering a key.',true); }
  }
}
let signerReady=false;
await bind();
