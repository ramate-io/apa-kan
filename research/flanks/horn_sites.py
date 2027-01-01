"""Classify Horn placements by the outer tip of the underlying diamond."""
from collections import Counter
from five import jobs, HORN_BOOKS
from five_report import head, cell, read

DIAMONDS = {
    24: {1,2,23,24}, 4: {2,3,4,5}, 7: {5,6,7,8}, 10: {8,9,10,11},
    13: {11,12,13,14}, 15: {14,15,16,17}, 19: {17,18,19,20}, 22: {20,21,22,23},
}

def tips(claims):
    out = set()
    for name,nodes in claims:
        if name=='horn':
            tip, = [t for t,diamond in DIAMONDS.items() if diamond.issubset(nodes)]
            out.add(tip)
    return out

print('# Where does Horn finish?')
print()
print('Each location uses the tip of the four-site diamond, before adding the extension. The two side diamonds are centered on 13 and 24. Each has two eligible Horn extensions for either seat. Multiple placements with the same tip count once per decision or win.')
head('Suite','Diamond tip','Eligible seats','Offer decisions','Holds','Winning games','With flip','With capture')
for book in HORN_BOOKS:
    c=Counter()
    for seed,swap,b in jobs(horn=True):
        if b!=book:
            continue
        key=f'{seed}-{int(swap)}-{b}'
        g,d=read(key,'json'),read(key,'frames')
        for i,(t,r) in enumerate(zip(g['turns'],d['frames'],strict=True)):
            for tip in tips(l['mask'] for l in r['lines']):
                c[tip,'offer']+=1
            if i+1<len(g['turns']):
                for tip in tips(t['armed']):
                    c[tip,'hold']+=1
        for tip in tips(g['hits']):
            c[tip,'win']+=1
            c[tip,'flip']+=bool(g['turns'][-2]['gains'])
            c[tip,'capture']+=bool(g['turns'][-2]['captures'])
    for tip in DIAMONDS:
        cell(book,tip,sum(tip in tips(side) for side in d['masks']),
             *(c[tip,k] for k in ('offer','hold','win','flip','capture')))
