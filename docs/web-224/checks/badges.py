"""Check interior glyph contrast for the 27 cost badges. Use as a supplement to visual checks."""
import sys,math,statistics
from pathlib import Path
from PIL import Image
def inspect(filename):
    img=Image.open(filename).convert('RGB')
    w,h=img.size
    if w<790:
        split=w
        top=56+min(max(h*.11,70),102)+8+116
        end=h-164
        cols=5
    else:
        split=max(.46*w,min(.62*w,w-306))
        top=min(max(h*.105,66),92)+min(max(h*.15,74),124)+12
        end=h-20
        cols=7
    rows=math.ceil(27/cols)
    step=max(18,min(104,(split-32)/cols,(end-top)/rows))
    r=step*.36
    badge=max(8,min(13,r*.38))
    shown=0
    for i in range(27):
        row=i//cols
        n=min(cols,27-row*cols)
        x=split/2+(i%cols-(n-1)/2)*step+r*.84
        y=(top+end)/2+(row-(rows-1)/2)*step+r*.84
        interior=badge-2.2
        pixels=[img.getpixel((xx,yy))[0] for xx in range(int(x-badge),math.ceil(x+badge)) for yy in range(int(y-badge),math.ceil(y+badge)) if (xx+.5-x)**2+(yy+.5-y)**2<interior**2]
        mid=statistics.median(pixels)
        shown+=sum(abs(v-mid)>50 for v in pixels)>=3
    print(filename,shown,'of 27 badge interiors show contrast')
    return shown
fail=False
for f in sys.argv[1:]:
    p=Path(f)
    files=[p] if p.is_file() else [p/'draft.png',*sorted(p.glob('selected*.png'))]
    for name in files:
        if inspect(name)!=27:fail=True
sys.exit(int(fail))
