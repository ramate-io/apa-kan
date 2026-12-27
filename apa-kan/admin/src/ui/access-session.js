// A single Access document owns an optional short-lived signer. Never put
// it in history, storage, a URL, or the server session.
import {setupAccess} from './access.js';
const $ = sel => document.querySelector(sel);
const game = new Map([
  ['https://admin.ododo.org','https://ododo.org'],
  ['https://admin.staging.ododo.org','https://staging.ododo.org'],
]).get(location.origin);
const duration = 15 * 60000;
let memory, timer, frame, dialog, pending, refresh, moving=false;
const session = () => $('#review-session')?.dataset.session;
const tabs = typeof BroadcastChannel==='function' ? new BroadcastChannel('ododo-admin-lock') : null;

function closeFrame() {
  pending?.reject(Error('Game sign-in cancelled. Try again.'));
  pending=null;
  dialog?.remove();
  frame=dialog=null;
}
export function lock() {
  memory=null;
  clearTimeout(timer);
  closeFrame();
  $('#signing-window')?.remove();
  const sign=$('#confirm-unlocked');
  if (sign) {
    sign.remove();
    $('#sign-form').classList.remove('unlocked');
    $('#auth-status').textContent='Signing locked. Choose your key to continue.';
  }
}
function valid() {
  if (memory && (Date.now()>=memory.until || performance.now()>=memory.deadline ||
    (memory.session && memory.session!==session()))) lock();
  return !!memory;
}
function remember(key) {
  memory={...key,session:session(),until:Date.now()+duration,deadline:performance.now()+duration};
  timer=setTimeout(lock,duration);
}
function showLock() {
  if (!valid()) return;
  const bar=document.createElement('div');
  bar.id='signing-window';
  const end=new Date(memory.until).toLocaleTimeString([], {hour:'numeric',minute:'2-digit',second:'2-digit'});
  const stop=document.createElement('button');
  stop.type='button';
  stop.textContent='Lock now';
  stop.onclick=lock;
  bar.append('Signing unlocked until '+end,stop);
  $('header').after(bar);
}
function send() { frame.contentWindow.postMessage(pending.request,game); }
window.addEventListener('message',event=>{
  if (!game || event.origin!==game || event.source!==frame?.contentWindow) return;
  const data=event.data;
  if (data?.type==='locked') return lock();
  if (!pending) return;
  if (data?.type==='ready') return send();
  if (data?.type==='unavailable') {
    pending.reject(Error('No matching game account here. Open the game in this browser and check Account settings.'));
    return lock();
  }
  if (data?.nonce!==pending.request.nonce) return;
  if (data.type==='available') {
    dialog.querySelector('p').hidden=true;
    frame.hidden=false;
  } else if (data.type==='signed') {
    const choice=pending;
    pending=null;
    dialog.close();
    if (!choice.request.keep) closeFrame();
    choice.resolve(data);
  }
});

export function useGame(review,keep,repeat=false) {
  return new Promise((resolve,reject)=>{
    if (pending || !game || (repeat && !frame)) return reject(Error('Unlock your game account again.'));
    const request={type:review?'review':'login',account:review?.dataset.account,
      intent:review?.dataset.intent,nonce:crypto.randomUUID(),keep,repeat,
      session:repeat ? memory.bridge : crypto.randomUUID()};
    pending={request,reject,resolve:data=>resolve({...data,bridge:request.session})};
    const timeout=setTimeout(()=>{
      if (pending?.request===request) lock();
    },90000);
    const finish=pending.resolve;
    pending.resolve=data=>{clearTimeout(timeout);finish(data);};
    if (repeat) return send();
    dialog=document.createElement('dialog');
    dialog.id='game-dialog';
    const note=document.createElement('p');
    note.textContent='Looking for your Ododo account…';
    const cancel=document.createElement('button');
    cancel.className='btn';
    cancel.textContent='Cancel';
    cancel.onclick=lock;
    dialog.oncancel=lock;
    frame=document.createElement('iframe');
    frame.title='Ododo game account';
    frame.allow='publickey-credentials-get '+game;
    frame.referrerPolicy='no-referrer';
    frame.hidden=true;
    frame.src=game+'/account/admin.html';
    dialog.append(note,frame,cancel);
    document.body.append(dialog);
    dialog.showModal();
  });
}

// Use the server-rendered screens and their one-use review tokens unchanged.
// Only Access navigation stays in this document. A real navigation drops it.
async function navigate(url,form,replace=false) {
  if (moving) return;
  moving=true;
  try {
    // Successful writes and validation errors redirect to the People page,
    // which consumes the single-use flash message. Always stay on this origin.
    let res=await fetch(url, form ? {method:'POST',redirect:'manual',body:new URLSearchParams(new FormData(form))} : {});
    if (res.type==='opaqueredirect') res=await fetch('/access',{redirect:'error'});
    const target=new URL(res.url);
    if (!res.ok || !['/access','/access/review'].includes(target.pathname) || target.origin!==location.origin)
      throw Error();
    const doc=new DOMParser().parseFromString(await res.text(),'text/html');
    const marker=doc.querySelector('#review-session');
    if (!valid() || !marker || (memory.session && memory.session!==marker.dataset.session)) throw Error();
    memory.session=marker.dataset.session;
    if (!session()) {
      document.head.append(doc.querySelector('#section-style'));
      $('header').replaceWith(doc.querySelector('header'));
      document.body.prepend(marker);
    }
    document.title=doc.title;
    $('#signing-window')?.remove();
    $('.flash')?.remove();
    $('main').replaceWith(doc.querySelector('main'));
    const flash=doc.querySelector('.flash');
    if (flash) $('main').before(flash);
    if (target.pathname==='/access') history[replace?'replaceState':'pushState'](null,'',target);
    else history.pushState(null,'','/access#review');
    window.scrollTo(0,0);
    setupAccess();
    showLock();
    await refresh();
  } catch {
    lock();
    // A write may already have committed. Never repeat a POST on a failed fetch.
    location.replace('/access');
  } finally {moving=false;}
}
export function openAccess(key) {
  remember(key);
  return navigate('/access',null,true);
}
export function submitReview(form,tx,key) {
  form.elements.transaction.value=tx;
  if (key) remember(key);
  if (valid()) return navigate(form.action,form);
  HTMLFormElement.prototype.submit.call(form);
}
export function configure(form,rebind,onGame,onUnlocked) {
  refresh=rebind;
  if (game && $('#use-game')) {
    $('#use-game').hidden=false;
    $('#use-game').onclick=onGame;
  }
  if (!form || !valid()) return;
  if (memory.account!==form.dataset.account || memory.keyId!==form.dataset.key) return lock();
  const confirm=document.createElement('button');
  const manual=form.querySelector('button[type=submit]');
  confirm.type='button';
  confirm.id='confirm-unlocked';
  confirm.className=manual.className;
  confirm.textContent=manual.textContent.trim();
  confirm.onclick=event=>{
    if (event.isTrusted && valid() && !moving) onUnlocked(memory);
  };
  form.classList.add('unlocked');
  manual.after(confirm);
}
document.addEventListener('click',event=>{
  const a=event.target.closest('a[href]');
  if (!a || a.origin!==location.origin) return;
  if (a.pathname==='/logout') { lock(); return; }
  if (!valid() || a.pathname!=='/access' || event.defaultPrevented || event.button!==0 ||
      event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
  event.preventDefault();
  navigate(a.href);
});
document.addEventListener('submit',event=>{
  const form=event.target;
  if (event.defaultPrevented || !valid()) return;
  const url=new URL(form.action);
  if (url.origin!==location.origin) return;
  if (url.pathname==='/access/review' && form.method==='post') {
    event.preventDefault();
    navigate(url,form);
  } else if (url.pathname==='/access' && form.method==='get') {
    event.preventDefault();
    url.search=new URLSearchParams(new FormData(form));
    navigate(url);
  }
});
tabs?.addEventListener('message',lock);
window.addEventListener('pagehide',lock);
window.addEventListener('popstate',()=>{ if (session()) { lock(); location.reload(); } });
document.addEventListener('visibilitychange',valid);
if (session()) setupAccess();
