"""Compare center use and overlap on matched seats, including both Scythe orientations."""
from collections import Counter, defaultdict
from itertools import combinations
import random

from five import COLLECTORS, SCYTHE_BOOKS, STARTERS, jobs
from five_report import bits, cell, head, read

counts = defaultdict(Counter)
rays = defaultdict(Counter)
overlap = {}
families = defaultdict(Counter)
variants = {'seedtrio':'seed','trio':'bow','scythe5':'scythe'}

def twin(masks):
    return any((a & b).bit_count()==4 for a,b in combinations(masks,2))

for seed, swapped, book in jobs(scythe=True):
    key = f'{seed}-{int(swapped)}-{book}'
    game, data = read(key, 'json'), read(key, 'frames')
    for masks in data['masks']:
        for (a,x),(b,y) in combinations(masks,2):
            pair = tuple(sorted([a,b]))
            overlap[pair] = max(overlap.get(pair,0),len(set(x)&set(y)))
    c = counts[seed,book]
    c['games'] += 1
    c['win'] += game['reason']=='PatternHold'
    c['candidate'] += any(f==variants[book] for f,_ in game['hits'])
    c['lock'] += game['reason']=='LockedOut'
    c['shared'] += len({f for f,_ in game['hits']})>1
    c['center_ever'] += any(any(n & 1 for n in r['after']) for r in data['frames'])
    for i,(t,r) in enumerate(zip(game['turns'],data['frames'],strict=True)):
        c['actions'] += 1
        c['center'] += any(n & 1 for n in r['occ'])
        c['changes'] += any(a & b & 1 for a,b in zip(r['occ'],r['after'][::-1]))
        own = r['occ'][t['p']-1]
        for name in ['crown',variants[book],'bulb']:
            row = families[book,name]
            masks = [bits(ns) for f,ns in data['masks'][t['p']-1] if f==name]
            one_away = [m for m in masks if (m & own).bit_count()==4]
            shared = any((a & b & own).bit_count()==4 for a,b in combinations(one_away,2))
            row['one'] += bool(one_away)
            row['pair'] += shared
            options = {bits(l['mask'][1]) for l in r['lines'] if l['mask'][0]==name}
            row['offers'] += bool(options)
            row['both'] += twin(options)
            row['multi'] += len(options)>=2
            if i==len(game['turns'])-2:
                winners = [bits(ns) for f,ns in game['hits'] if f==name]
                if winners:
                    row['wins'] += 1
                    row['twin_win'] += twin(options)
                    row['already_four'] += any((m & own).bit_count()==4 for m in winners)
                    row['win_center'] += bool(own & 1)
        if not t['armed'] or i==len(game['turns'])-1:
            continue
        c['holds'] += 1
        c['combo'] += len({f for f,_ in t['armed']})>1
        claims = [ns for f,ns in t['armed'] if f=='scythe']
        if not claims:
            continue
        player = t['p']-1
        c['scythes'] += 1
        c['center_new'] += not r['occ'][player]&1
        reply = data['frames'][i+1]['after'][player]
        survive = any(bits(ns)&reply==bits(ns) for ns in claims)
        assert survive == (i==len(game['turns'])-2 and any(f=='scythe' for f,_ in game['hits']))
        c['survive'] += survive
        c['lost_center'] += not reply&1
        for ns in claims:
            assert 0 in ns
            rays[tuple(ns)]['held'] += 1
            rays[tuple(ns)]['won'] += bits(ns)&reply==bits(ns)

print('# Shared sites and center use')
print()
print('Maximum common sites between distinct legal placements for one player. Home exclusions apply.')
head('First','Second','Sites')
for (a,b),n in sorted(overlap.items()):
    cell(a,b,n)
head('Book','Center used in games','Occupied before action','Direct changes of owner','Multi-family Holds','Multi-family wins')
for book in SCYTHE_BOOKS:
    c = sum((counts[s,book] for s in [*STARTERS,*COLLECTORS]),Counter())
    cell(book, f"{c['center_ever']} / {c['games']}",f"{c['center']} / {c['actions']}",c['changes'],
         f"{c['combo']} / {c['holds']}",f"{c['shared']} / {c['win']}")
print()
print(f"Of {c['scythes']} Scythe Holds, {c['center_new']} acquired the center on that action. "
      f"{c['survive']} survived. Of {c['scythes']-c['survive']} that failed, {c['lost_center']} lost the center on the reply.")
print()
print('Counts below credit each individual placement, including simultaneous claims.')
head('Scythe sites','Claims','Survived')
for ns,record in sorted(rays.items()):
    cell(', '.join(map(str,ns)),record['held'],record['won'])

print()
print('Scythe minus Seed in percentage points. Resample 20 starter and 20 collector pairs within groups, retaining both seats, 10,000 times. Intervals are exploratory.')
rng = random.Random(28405)
groups = [STARTERS, list(COLLECTORS)]
draws = [sum((rng.choices(g,k=len(g)) for g in groups),[]) for _ in range(10000)]
head('Measure','Seed','Scythe','Difference','95% interval')
for label,num,den in [('Center occupied before action','center','actions'),
                      ('Direct center ownership changes per 100 actions','changes','actions'),
                      ('Games won with the candidate','candidate','games'),
                      ('Share of Hold wins involving the candidate','candidate','win'),
                      ('Hold wins','win','games'),('Lockouts','lock','games')]:
    def rate(book, seeds):
        return 100*sum(counts[s,book][num] for s in seeds)/sum(counts[s,book][den] for s in seeds)
    a,b = SCYTHE_BOOKS[1:]
    x,y = [rate(book, sum(groups,[])) for book in (a,b)]
    delta = sorted(rate(b,draw)-rate(a,draw) for draw in draws)
    cell(label, f'{x:.2f}',f'{y:.2f}',f'{y-x:+.2f}',f'[{delta[249]:+.2f}, {delta[9749]:+.2f}]')

print()
print('Count each pre-action position once per family. Shared four requires owning four sites common to two placements. Two finishes requires legal moves to complete two different placements, possibly by different actions. Overlapping options share four sites, whether or not those sites are already held. Winning columns use the position just before the winning Hold was formed.')
head('Book','Family','One short','Shared four','Offered','Two finishes','Overlapping options','Wins','Wins with overlapping options','Wins from four','Wins already holding center')
for (book,name),row in sorted(families.items()):
    cell(book,name,*(row[k] for k in ['one','pair','offers','multi','both','wins','twin_win','already_four','win_center']))
