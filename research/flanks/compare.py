"""Build an offline, interactive pattern comparison directly from the replay geometry."""
import gzip
import json
from pathlib import Path

out = Path('out')
def read(arm):
    return json.loads(gzip.decompress((out / f'87021100-0-{arm}.frames.gz').read_bytes()))

old, new = read('arc'), read('flanks')
assert old['positions'] == new['positions']
cards = {}
for key in ('arc','crown','flanks'):
    cards[key] = [ns for f,ns in (old if key=='arc' else new)['masks'][0] if f==key]
    cards[key].sort(key=lambda sites: sum(new['positions'][n][0] for n in sites))
assert cards['flanks'][0] == [10,11,13,14,15]
trace = '87021106-0-flanks'
frames = json.loads(gzip.decompress((out/f'{trace}.frames.gz').read_bytes()))['frames']
turns = json.loads(gzip.decompress((out/f'{trace}.json.gz').read_bytes()))['turns']
offer = frames[40]['lines'][0]
assert (offer['action'], offer['breaks'], offer['replies']) == ('Move { from: 1, to: 4 }', 0, 7)
assert turns[40]['armed'] == [['flanks', [2,4,22,23,24]]] and turns[40]['gains']==1
data = json.dumps(dict(cards=cards, nodes=new['positions'], centers=new['circles'],
                       trace=[f['occ'] for f in frames[40:]], target=offer['mask'][1]))
html = """<!doctype html>
<html lang=en><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1">
<title>Ododo · Along the edge</title>
<style>
*{box-sizing:border-box}body{background:#f9f7ef;color:#153e36;font:16px/1.5 system-ui;margin:0 auto;max-width:1170px;padding:32px 3%}
header,nav,footer{display:flex;align-items:center;justify-content:space-between;gap:10px;flex-wrap:wrap}
header{border-bottom:1px solid #bdcdc4;padding-bottom:14px;font: bold 25px Georgia}
small{font:600 12px monospace;text-transform:uppercase;letter-spacing:1.4px;color:#486d60}
h1,h2{font: bold clamp(32px,5vw,54px)/1.05 Georgia;margin:26px 0 10px;letter-spacing:-1px}
h2{font-size:32px;margin:10px 0}p{margin:0 0 12px;max-width:760px}
main{display:grid;grid-template-columns:repeat(3,1fr);gap:16px;margin-top:22px}
article{display:flex;flex-flow:column;background:#fffef8;padding:20px;border-radius:18px;border:1px solid #c7d6cd}
article:first-child{border-color:#659889}article p{font-size:15px;min-height:72px}
svg{width:100%;margin:auto 0 12px}button{font:24px Georgia;color:inherit;background:#fffef8;cursor:pointer;width:44px;height:44px;border-radius:50%;border:1px solid #aec9bc}
button:hover,button:focus-visible{background:#e0ece3}footer{font-size:14px;margin-top:16px}
input{accent-color:#046557}span{display:inline-block;background:#08695c;width:12px;height:12px;border-radius:50%;margin-right:5px}
@media(max-width:820px){main{grid-template-columns:1fr}article{max-width:480px;margin:auto;width:100%}article p{min-height:0}body{padding:16px}}
section{border-top:1px solid #b5cabf;display:grid;grid-template-columns:1fr minmax(320px,40%);align-items:center;gap:22px;margin-top:30px;padding:18px 0}
section p{max-width:490px}section nav{justify-content:start;margin:21px 0}section button{width:auto;font:600 15px system-ui;border-radius:24px;padding:0 22px}
button[aria-pressed=true]{background:#07574e;color:white}section svg{background:#fffef8;border-radius:18px;border:1px solid #c7d6cd}
#story{min-height:90px;font-size:17px}section small{display:block;margin:18px 0}section footer{justify-content:start}
@media(max-width:720px){section{display:block}section svg{margin-top:18px}}
</style>
<header>Ododo <small>J7 &nbsp; / &nbsp; Rosette 8</small></header>
<h1>Along the edge</h1>
<nav><p>Flanks follows the perimeter from tip to tip. Crown reaches one site inward.<br>
Short Arc follows a printed circle, which can take the line back inside the board.</p>
<label><input id=ids type=checkbox> Site numbers</label></nav>
<main></main>
<footer><div><span></span>Required site &nbsp; <span style="background:#d2dad3"></span>Your home</div>Player 1 · Keep the same sites through one reply.</footer>
<section><div><small>Game 87021106 &nbsp; / &nbsp; Move 41</small>
<h2>Three sites to five in one move</h2>
<p>The gold rings mark Flanks on the right edge. Player 1 owns sites 2, 22 and 23. Player 2 holds the middle tip.</p>
<nav><button id=before>Before</button><button id=after>After</button></nav>
<p id=story></p><footer><div><span style="background:white;border:1px solid #174436"></span>Player 1</div><div><span style="background:#152f2b"></span>Player 2</div><div><span style="background:transparent;border:2px solid #cb8020"></span>Flanks</div></footer>
</div><svg viewBox="0 0 320 320" role="img" aria-label="Right flank before and after the move"></svg></section>
<script>
const {cards,nodes,centers,trace,target}=DATA;
const style=[
 ['flanks','Flanks','Candidate','Take three neighboring outer tips and both shoulders between them.'],
 ['crown','Crown','Shared','Take the same three outer tips and the inner site below the middle tip.'],
 ['arc','Short Arc','Book A','Take four consecutive sites on one printed circle. Skip any run that includes the center.']
];
const indices={flanks:0,crown:0,arc:0}, main=document.querySelector('main');
const pt=([x,y])=>[160+x*72,160-y*72];
function draw(){
for(const [key,title] of style){
 const item=document.querySelector('#'+key), sites=cards[key][indices[key]];
 item.querySelector('output').textContent=(indices[key]+1)+' of '+cards[key].length;
 let svg='';
 centers.forEach((p,i)=>{
 const [x,y]=pt(p);
 const arc=key==='arc'&&sites.every(n=>Math.abs(Math.hypot(nodes[n][0]-p[0],nodes[n][1]-p[1])-1)<1e-6);
 svg+='<circle cx="'+x+'" cy="'+y+'" r="72" stroke="'+(arc?'#c88334':i%2?'#ccafa3':'#aac4b6')+'" stroke-width="'+(arc?2.5:1)+'" fill="none"/>';
 });
 nodes.forEach((p,i)=>{
 const [x,y]=pt(p), home=[17,18,19,20].includes(i), on=sites.includes(i), ids=document.querySelector('#ids').checked;
 svg+='<circle cx="'+x+'" cy="'+y+'" r="'+(on?12:ids?10:7)+'" fill="'+(on?'#08695c':home?'#d2dad3':'#fffef8')+'" stroke="'+(on?'#fffef8':'#87a79c')+'"/>';
 if(ids||home)svg+='<text x="'+x+'" y="'+(y+4)+'" text-anchor="middle" font-size="11" fill="'+(on?'white':'#153e36')+'">'+(ids?i:'−')+'</text>';
 });
 item.querySelector('svg').innerHTML=svg;
 item.querySelector('svg').setAttribute('aria-label',title+' on sites '+sites.join(', '));
}}
for(const [key,title,book,rule] of style){
 const el=document.createElement('article');el.id=key;
 el.innerHTML='<small>'+book+' &nbsp; / &nbsp; '+cards[key][0].length+' tiles</small><h2>'+title+'</h2><p>'+rule+'</p><svg viewBox="0 0 320 320" role="img"></svg><nav><button aria-label="Previous '+title+'">‹</button><output></output><button aria-label="Next '+title+'">›</button></nav>';
 el.querySelectorAll('button').forEach((b,i)=>b.onclick=()=>{
 indices[key]=(indices[key]+2*i-1+cards[key].length)%cards[key].length;
 if(key!=='arc')indices.flanks=indices.crown=indices[key];
 draw();
 });
 main.append(el);
}
document.querySelector('#ids').onchange=draw;draw();
function show(t){
 const [white,pine]=trace[t];
 document.querySelector('#before').setAttribute('aria-pressed',t===0);
 document.querySelector('#after').setAttribute('aria-pressed',t===1);
 document.querySelector('#story').textContent=t?
 'The move from 1 to 4 surrounded and flipped site 24. None of the seven legal replies could break Flanks. Player 2 added at 6 and Player 1 won.':
 'Site 4 is empty. Moving the white tile from 1 to 4 would fill that gap. Look at the black tile on 24 and the two white tiles beside it.';
 let svg=centers.map((c,i)=>{const [x,y]=pt(c);return '<circle cx="'+x+'" cy="'+y+'" r="72" fill="none" stroke="'+(i%2?'#ceb4a6':'#a5c4b5')+'"/>'}).join('');
 nodes.forEach((node,i)=>{
 const [x,y]=pt(node), dark=pine>>i&1,solid=dark||(white>>i&1);
 if(target.includes(i))svg+='<circle cx="'+x+'" cy="'+y+'" r="15" stroke="#cb8020" stroke-width="2" fill="none"/>';
 svg+='<circle cx="'+x+'" cy="'+y+'" r="'+(solid?11:9)+'" fill="'+(dark?'#152f2b':solid?'white':'#f7f5ec')+'" stroke="'+(solid?'#152f2b':'#abc2b5')+'" stroke-width="'+(solid?1.8:1)+'"/><text x="'+x+'" y="'+(y+3.5)+'" text-anchor="middle" font-size="10" fill="'+(dark?'white':'#163932')+'">'+i+'</text>';
 });
 document.querySelector('section svg').innerHTML=svg;
}
document.querySelector('#before').onclick=()=>show(0);
document.querySelector('#after').onclick=()=>show(1);show(0);
</script></html>"""
(out/'Flanks.html').write_text(html.replace('DATA',data))
