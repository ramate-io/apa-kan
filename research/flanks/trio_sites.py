"""Tactical concentration across paired games. Run after --trio pressure replay."""
from collections import Counter, defaultdict
import csv
import random
from five import jobs, TRIO_BOOKS, STARTERS, COLLECTORS
from five_report import cell, head, read

SHOULDERS = {2,5,8,11,14,17,20,23}
FLANKS = {frozenset((11,14)),frozenset((2,23))}
COMMON = {'crown','bow','bulb','seed'}


def by_shoulder(claims):
    areas = defaultdict(set)
    for name,nodes in claims:
        if name in COMMON:
            pair = frozenset(SHOULDERS.intersection(nodes))
            assert len(pair) == 2
            areas[pair].add(name)
    return areas


def measure(g, d):
    c = Counter(games=1, actions=len(g['turns']), hold=int(bool(g['hits'])))
    for i, (t, frame) in enumerate(zip(g['turns'],d['frames'],strict=True)):
        if not (i and g['turns'][i-1]['armed']):
            c['free'] += 1
        pressure = frame['pressure']
        if pressure:
            c['exposed'] += 1
            c['avoidable'] += bool(pressure['safe'])
            c['single'] += len(pressure['safe'])==1

        offered = by_shoulder(l['mask'] for l in frame['lines'])
        c['offer'] += bool(t['offers'])

        c['choice'] += len(t['offers'])>1
        c['local_choice'] += any(len(names)>1 for names in offered.values())
        if not t['armed'] or i+1==len(g['turns']):
            continue
        c['armed'] += 1
        c['family_combo'] += len(dict(t['armed']))>1
        current = by_shoulder(t['armed'])
        if i+2<len(g['turns']):
            # A broken Hold followed by another attempt on the next own turn.
            nxt = g['turns'][i+2]
            assert nxt['p']==t['p']
            c['broken'] += 1
            c['retry_offer'] += bool(nxt['offers'])
            if i+3<len(g['turns']) and nxt['armed']:
                c['retry'] += 1
                later = by_shoulder(nxt['armed'])
                shared = current.keys() & later.keys()
                c['same_area'] += bool(shared)
                c['switch'] += any(later[pair]-current[pair] for pair in shared)
    c['game_exposed'] = int(c['exposed']>0)
    c['game_armed'] = int(c['armed']>0)
    c['game_offer'] = int(c['offer']>0)
    c['game_choice'] = int(c['choice']>0)
    c['game_pressure'] = int(c['avoidable']>0)
    c['solo'] = int(len(dict(g['hits']))==1)
    c['flank'] = int(bool(by_shoulder(g['hits']).keys() & FLANKS))
    return c


blocks = defaultdict(Counter)
records = []
for seed,swap,book in jobs(trio=True):
    key = f'{seed}-{int(swap)}-{book}'
    c = measure(read(key,'json'),read(key,'frames'))
    blocks[seed,book].update(c)
    records.append(dict(key=key,**c))
with open('trio-sites.csv','w') as stream:
    w = csv.DictWriter(stream,['key']+sorted(set().union(*records)-{'key'}),restval=0,lineterminator='\n')
    w.writeheader()
    w.writerows(records)

print('# Do tactics concentrate?')
print()
print('All three books use Crown and Bulb. The control includes both Bow and Seed. Each trio keeps only the named addition.')
print()
print('All shapes use the same two shoulder sites in a given sector. The two side sectors use 11 and 14 or 2 and 23. Multiple offered families can require different moves.')
print()
print('Pressure counts decisions with no pending Hold where some move would concede a forced Hold win dependent on a particular family. Count a position just once across families. Avoidable means a safe choice exists under the short horizon in the tactical audit. Consecutive attempts require a broken Hold and a new Hold on the next turn for the same player.')
labels = [
    ('Games with Hold available','game_offer'), ('Games with Hold started','game_armed'),
    ('Games with avoidable pressure','game_pressure'), ('Decisions without pending Hold','free'),
    ('Decisions exposed','exposed'), ('Avoidable pressure','avoidable'),
    ('Just one safe action','single'), ('Hold offers','offer'),
    ('Multiple families offered','choice'), ('Multiple families offered in same sector','local_choice'),
    ('Holds started','armed'), ('Multi-family Holds','family_combo'), ('Holds broken with another turn','broken'),
    ('Next turn offers a Hold','retry_offer'), ('Next turn starts a Hold','retry'),
    ('Shapes repeated in same sector','same_area'), ('New family there','switch'),
    ('Hold wins','hold'), ('Sole-family wins','solo'), ('Side-sector wins','flank')]
groups = [STARTERS,list(COLLECTORS)]
seeds = sum(groups,[])
def totals(group):
    return [sum((blocks[s,b] for s in group),Counter()) for b in TRIO_BOOKS]

for name,group in zip(('All decks','Starters','Collectors'),[seeds,*groups]):
    print('\n##',name)
    head('Measure','Four','Bow trio','Seed trio')
    data = totals(group)
    for title,k in labels:
        cell(title,*(c[k] for c in data))

rng = random.Random(28403)
samples = [sum((rng.choices(r,k=len(r)) for r in (range(20),range(20,40))),[]) for _ in range(10000)]
print('\n## Paired changes')
print()
print('Each interval resamples 20 starter and 20 collector pairs together with both seats 10,000 times. Differences are percentage points for percentages. These are exploratory comparisons.')
head('Measure','Four','Bow trio','Seed trio','Bow trio minus four','Seed trio minus four','Seed trio minus Bow trio')
for label,n,d in [
    ('Games with a Hold (%)','game_armed','games'),('Games with avoidable pressure (%)','game_pressure','games'),
    ('Avoidable pressure per 100 free decisions','avoidable','free'),
    ('Single safe choice per 100 free decisions','single','free'),
    ('Offer decisions per 100 actions','offer','actions'),

    ('Same-sector multi-family offers per 100 actions','local_choice','actions'),
    ('Multiple families per 100 Hold offers','choice','offer'),
    ('Another Hold started after a break (%)','retry','broken'),
    ('Side-sector wins per 100 Hold wins','flank','hold')]:
    rates = []
    for b in TRIO_BOOKS:
        x = [blocks[s,b][n] for s in seeds]
        y = [blocks[s,b][d] for s in seeds]
        rates.append([100*sum(x)/sum(y)]+[100*sum(map(x.__getitem__,p))/sum(map(y.__getitem__,p)) for p in samples])
    values = [f'{r[0]:.2f}' for r in rates]
    for left,right in ((0,1),(0,2),(1,2)):
        a,b = rates[left],rates[right]
        delta = sorted(v-u for u,v in zip(a[1:],b[1:]))
        values.append(f'{b[0]-a[0]:+.2f} [{delta[249]:+.2f}, {delta[9749]:+.2f}]')
    cell(label,*values)

print('\n## How close are the two patterns in play?')
print()
print('Each pair shares four of five sites. Count each sector separately. For each declared Hold in the named family, classify the fifth site needed by its partner after the move. A conversion requires the same player to declare the partner shape in that sector on the very next turn after the opponent breaks the original Hold. Shared wins require both shapes to survive.')
head('Book','Claim','Partner','Holds','Partner also claimed','Other site open','Opponent on site','Solo attempts broken with next turn','Converted to partner','Shared wins')
for book in TRIO_BOOKS:
    pairs = [('crown','bow'),('bulb','seed')]
    if book=='trio':
        pairs=pairs[:1]
    if book=='seedtrio':
        pairs=pairs[1:]
    counts = defaultdict(Counter)
    for seed,swap,b in jobs(trio=True):
        if b!=book:
            continue
        key=f'{seed}-{int(swap)}-{b}'
        g,d=read(key,'json'),read(key,'frames')
        sectors=[]
        for side in d['masks']:
            masks=defaultdict(dict)
            for name,nodes in side:
                area=frozenset(SHOULDERS.intersection(nodes))
                masks[area][name]=set(nodes)
            assert len(masks)==5
            sectors.append(masks)
        ts=g['turns']
        for i,t in enumerate(ts[:-1]):
            p=t['p']-1
            active=by_shoulder(t['armed'])
            for area,claims in active.items():
                for a,b in pairs + [(v,u) for u,v in pairs]:
                    if a not in claims:
                        continue
                    shapes=sectors[p][area]
                    site,=shapes[b]-shapes[a]
                    c=counts[a,b]
                    c['total']+=1
                    after=d['frames'][i]['after']
                    assert (b in claims)==bool(after[p] & (1<<site))
                    if b in claims:
                        c['both']+=1
                        if i==len(ts)-2 and {a,b}<=by_shoulder(g['hits'])[area]:
                            c['both_win']+=1
                    else:
                        c['blocked' if after[1-p] & (1<<site) else 'open']+=1
                        if i+2<len(ts):
                            c['broken']+=1
                            if i+3<len(ts) and b in by_shoulder(ts[i+2]['armed'])[area]:
                                c['converted']+=1
    for (a,b),c in sorted(counts.items()):
        cell(book,a,b,*(c[k] for k in ('total','both','open','blocked','broken','converted','both_win')))
