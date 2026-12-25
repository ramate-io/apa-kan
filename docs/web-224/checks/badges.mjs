import assert from 'node:assert/strict';
const viewport={width:390,height:844};
const ctx=await browser.newContext({viewport,reducedMotion:'reduce'});
const page=await ctx.newPage();
const settle=async()=>{
 const {frame}=await snap(page);
 await waitSnap(page,s=>s.frame>frame+4,'settle');
};
async function select(label){
 let s=await waitSnap(page,s=>s.buttons.some(b=>b.label.startsWith(label)),label);
 const pos=s=>s.buttons.find(b=>b.label.startsWith(label));
 for(let i=0;i<4&&(pos(s).y<60||pos(s).y>viewport.height-64);i++){
   const {x,y}=pos(s);
   await page.mouse.move(viewport.width/2,viewport.height/2);
   await page.mouse.wheel(0,y-viewport.height/2);
   s=await waitSnap(page,t=>t.frame>s.frame+2&&pos(t)?.y!==y,"scroll "+label,6000);
 }
 assert(pos(s).x>0&&pos(s).x<viewport.width&&pos(s).y>0&&pos(s).y<viewport.height,label);
 await clickButton(page,label);
}
async function grid(name){
 await waitSnap(page,s=>s.match?.setup && s.match.clicks.length, name);
 await page.mouse.move(4,4);
 await settle();
 await shot(page,name);
}
let code=0;
try {
 watch(page,'cost');
 await load(page,'/', 'cost');
 await dismiss(page);
 await clickButton(page,'Head-to-Head');
 await dismiss(page,'Duel');
 for(const n of ['Local','Untimed','View deck','Lock in deck']) await select(n);
 await grid('draft');
 await humanAction(page,'local first');
 await grid('selected');
 for(const [width,height] of [[390,930],[1280,800],[390,844],[320,640]]) {
   await page.setViewportSize({width,height});
   await waitSnap(page,s=>s.viewport[0]===width&&s.viewport[1]===height,'resize');
   await grid('selected-'+width+'-'+height);
 }
 if(failures.length) throw new Error(failures.join(','));
} catch(e) { console.error(e);code=1; } finally {
 await browser.close();
}
process.exit(code);
