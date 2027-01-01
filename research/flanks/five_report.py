"""Audit the matched five-tile study, including capture choices and exact claim survival."""
from collections import Counter, defaultdict
import csv
import gzip
import json
from pathlib import Path
import random
import sys
from statistics import median
from five import SCYTHE_BOOKS, TRIO_BOOKS, BOOKS, HORN_BOOKS, PROTOTYPES, SEEDS, STARTERS, COLLECTORS, OUT, jobs, verify_shapes

HORN = '--horn' in sys.argv
SCYTHE = '--scythe5' in sys.argv
TRIO = SCYTHE or '--trio' in sys.argv
ARMS = ('control', *(HORN_BOOKS if HORN else BOOKS))
NAMES = ('Four tiles', 'Five tiles', 'With Trident')
FAMILIES = dict(control=('seed','diamond','crown','cudgel'),
                quartet=tuple(PROTOTYPES)[:4], trident=tuple(PROTOTYPES))


if HORN:
    NAMES = ('Previous five','Full six','Reduced four')
    FAMILIES = dict(control=tuple(PROTOTYPES), six=(*PROTOTYPES, 'horn'),
                    reduced=('crown','horn','bulb','trident'))


if TRIO:
    ARMS = TRIO_BOOKS
    NAMES = ('Four','Bow trio','Seed trio')
    FAMILIES = dict(quartet=tuple(PROTOTYPES)[:4], seedtrio=('crown','seed','bulb'),
                    trio=('crown','bow','bulb'))

    if SCYTHE:
        ARMS = SCYTHE_BOOKS
        NAMES = ('Bow trio','Seed trio','Scythe trio')
        FAMILIES['scythe5'] = ('crown','scythe','bulb')


def bits(nodes):
    return sum(1 << n for n in nodes)


def family(name):
    return 'cudgel' if name == 'rim' else name


def read(key, kind):
    return json.loads(gzip.decompress((OUT / f'{key}.{kind}.gz').read_bytes()))


def tally(key, arm, g, d, traces):
    if TRIO or HORN or arm in BOOKS:
        verify_shapes(g['book'], d)
    sets = [[(family(f),bits(ns)) for f,ns in side] for side in d['masks']]
    for side in sets:
        assert {f for f,_ in side} == set(FAMILIES[arm])
        assert all(m.bit_count()==(4 if arm=='control' and not HORN else 5) for _,m in side)
    turns = g['turns']
    hit = {family(f) for f,_ in g['hits']}
    result = Counter(games=1, moves=len(turns), first=int(g['winner']==1),
                     hold=int(g['reason']=='PatternHold'), lock=int(g['reason']=='LockedOut'),
                     draw=int(not g['winner']), long=int(len(turns)>=80))
    assert bool(hit) == bool(result['hold'])
    if g['reason']=='Elimination' and g['winner']:
        result['elimination'] = 1
    assert result['hold']+result['lock']+result['elimination']+result['draw']==1
    for f in hit:
        result[f+'_wins'] = 1
        result[f+'_sole'] = int(len(hit)==1)
    for i,(t,r) in enumerate(zip(turns, d['frames'], strict=True)):
        p=t['p']-1
        if i:
            assert d['frames'][i-1]['after']==r['occ']
        own,opp=r['occ'][p],r['occ'][1-p]
        result['occupied'] += (own|opp).bit_count()
        result['captures'] += t['captures']
        result['flips'] += t['gains']
        result['capture_moves'] += bool(t['captures'])
        result['capture_offers'] += bool(r['captures'])
        choices = {idx:(bits(sites),after) for idx,sites,after in r['captures']}
        removed,after = choices.get(t['idx'],(0,r['after'][p]))
        assert removed.bit_count()==t['captures'] and after==r['after'][p]
        near = [(f,m,m & ~own) for f,m in sets[p] if (m & ~own).bit_count()==1]
        assert {f for f,_,_ in near} == set(map(family,t['near']))
        blocks = [(f,m,hole) for f,m,hole in near if hole & opp]
        result['blocked'] += bool(blocks)
        # Require removal on the blocked site, keeping all previously held sites.
        clear = {idx:{m for f,m,hole in blocks if rem & hole and (m & own) & ~post == 0}
                 for idx,(rem,post) in choices.items()}
        taken = clear.get(t['idx'],set())
        result['can_clear'] += any(clear.values())
        result['cleared'] += bool(taken)
        later = False
        if taken:
            for j in range(i,min(i+3,len(turns)-1)):
                if turns[j]['p']==t['p'] and any(bits(ns) in taken for _,ns in turns[j]['armed']):
                    later=True
            result['followup'] += later
        last = i==len(turns)-1
        lines = r['lines']
        offered = {family(l['mask'][0]) for l in lines}
        used = {family(f) for f,_ in t['armed']} if not last else set()
        assert offered==set(map(family,t['offers']))
        assert used=={family(l['mask'][0]) for l in lines if l['action']==t['action']}
        result['offers'] += bool(offered)
        result['armed'] += bool(used)
        result['multiple'] += len(used)>1
        forced = [l for l in lines if not l['breaks']]
        selected = any(l['action']==t['action'] for l in forced)
        result['forced'] += bool(forced)
        result['selected'] += selected
        result['lock_instead'] += bool(forced and not selected and last and result['lock'] and g['winner']==p+1)
        sure = {family(l['mask'][0]) for l in forced}
        for f in sure:
            result[f+'_sure'] += 1
            result[f+'_unique'] += len(sure)==1
            result[f+'_took'] += any(l['action']==t['action'] and family(l['mask'][0])==f for l in forced)
        for f in offered:
            result[f+'_offer'] += 1
            result[f+'_games'] = 1
            result[f+'_only'] += len(offered)==1
        for f in used:
            result[f+'_armed'] += 1
            result[f+'_flip'] += bool(t['gains'])
            result[f+'_capture'] += bool(removed)
        if used or taken or (forced and not selected):
            traces.append(dict(key=key,turn=i+1,player=p+1,action=t['action'],before=r['occ'],
                after=r['after'],cleared=[f for f,m,h in blocks if m in taken],followup=later,
                captures=t['captures'],gains=t['gains'],missed=bool(forced and not selected),
                claims=[l for l in lines if l['action']==t['action']],
                reply=turns[i+1]['action'] if not last else None,
                hits=g['hits'] if i==len(turns)-2 else []))
    return result


def load():
    rows, records, traces, hands = {}, [], [], {}
    for seed,swap,book in jobs(HORN,TRIO,SCYTHE):
        key = f'{seed}-{int(swap)}-{book}'
        g,d = read(key,'json'),read(key,'frames')
        assert (g['seed'],g['swapped'],g['book']) == (seed,swap,book)
        arm = book if book in ARMS else 'control'
        cohort = 'Starter' if seed in STARTERS else 'Collector'
        names = ['starter']*2 if seed in STARTERS else COLLECTORS[seed]['styles']
        first,second = names[::-1] if swap else names
        ordered = [[{k:v for k,v in t.items() if k!='owner'} for t in hand] for hand in g['hands']]
        if swap:
            ordered.reverse()
        assert hands.setdefault(seed,ordered)==ordered
        c = tally(key,arm,g,d,traces)
        rows[seed,int(swap),arm] = c
        records.append(dict(key=key,book=arm,cohort=cohort,p1=first,p2=second,winner=g['winner'],
                reason=g['reason'],winning_shapes=' + '.join(sorted({family(f) for f,_ in g['hits']})),
                **dict(c)))
    assert len(rows)==240 and len(hands)==40
    prefix = 'scythe5' if SCYTHE else 'trio' if TRIO else 'horn' if HORN else 'five'
    with open(prefix+'-games.csv','w') as stream:
        common = list(records[0])[:8]
        cols = common+sorted(set().union(*(r.keys() for r in records))-set(common))
        w = csv.DictWriter(stream,cols,restval=0,lineterminator='\n')
        w.writeheader()
        w.writerows(records)
    (OUT/(prefix+'-traces.json')).write_text(json.dumps(traces,indent=1))
    return rows,records


def cell(*values):
    print('|',' | '.join(map(str,values)),'|')


def head(*labels):
    print()
    cell(*labels)
    cell('---',*['---:']*(len(labels)-1))


def summarize(rows,cohort,seeds):
    print('\n##',cohort)
    blocks = {a:[rows[s,0,a]+rows[s,1,a] for s in seeds] for a in ARMS}
    total = {a:sum(blocks[a],Counter()) for a in ARMS}
    head('Measure',*NAMES)
    for label,key in [('Games','games'),('Decisions','moves'),('Hold wins','hold'),('Lockouts','lock'),
                      *([('Elimination wins','elimination')] if TRIO else []),
                      ('Draws','draw'),('First seat wins','first'),('Games reaching 80 actions','long'),
                      ('Opponent tiles captured','captures'),('Tiles gained by flip','flips'),
                      ('Decisions offering a capture','capture_offers'),('Decisions taking a capture','capture_moves'),
                      ('Decisions with a blocked one-away formation','blocked'),
                      ('Legal clearance available','can_clear'),('Clearance taken','cleared'),
                      ('Same formation armed by next own turn','followup'),
                      ('Decisions offering a Hold','offers'),('Holds started','armed'),
                      ('Holds with multiple families','multiple'),
                      ('Unbreakable claim available','forced'),('Unbreakable claim taken','selected'),
                      ('Immediate lockout taken instead','lock_instead')]:
        cell(label,*(total[a][key] for a in ARMS))
    cell('Median actions',*(median(rows[s,i,a]['moves'] for s in seeds for i in range(2)) for a in ARMS))
    rng = random.Random(28405)
    strata = [[i for i,s in enumerate(seeds) if (s in STARTERS)==starter] for starter in [True,False]]
    samples = [sum([rng.choices(group,k=len(group)) for group in strata if group],[]) for _ in range(10000)]
    contrasts = (('Full minus previous','Reduced minus previous','Reduced minus full') if HORN else
                 ('Five minus four', 'Trident minus four','Trident minus five'))
    if TRIO:
        contrasts = ('Bow trio minus four','Seed trio minus four','Seed trio minus Bow trio')
    if SCYTHE:
        contrasts = ('Seed minus Bow','Scythe minus Bow','Scythe minus Seed')
    head('Rate or average', *NAMES, *contrasts)
    for label,num,den,scale in [
            ('Actions per game','moves','games',1),
            ('Mean sites occupied','occupied','moves',1),
            ('Captures per game','captures','games',1),
            ('Captures per 100 decisions','captures','moves',100),
            ('Capture offered (%)','capture_offers','moves',100),
            ('Taken when offered (%)','capture_moves','capture_offers',100),
            ('Flip gains per 100 decisions','flips','moves',100),
            ('Holds per 100 decisions','armed','moves',100),
            ('Hold wins (%)','hold','games',100),('Lockout (%)','lock','games',100),
            ('Draw (%)','draw','games',100),('First seat wins (%)','first','games',100)]:
        stats = []
        for a in ARMS:
            x = [c[num] for c in blocks[a]]
            y = [c[den] for c in blocks[a]]
            stats.append([scale*sum(x)/sum(y)]+[
                scale*sum(map(x.__getitem__,p))/sum(map(y.__getitem__,p)) for p in samples])
        values = [f'{v[0]:.2f}' for v in stats]
        for i,j in [(1,0),(2,0),(2,1)]:
            z=[v-u for v,u in zip(stats[i],stats[j])]
            ci=sorted(z[1:])
            values.append(f'{z[0]:+.2f} [{ci[249]:+.2f}, {ci[9749]:+.2f}]')
        cell(label,*values)
    head('Book','Pattern','Games offering','Offer decisions','Only family available','Holds','With flip','With capture','Unbreakable offered','Only unbreakable family','Unbreakable taken','Wins','Sole family')
    for a,name in zip(ARMS,NAMES):
        for f in FAMILIES[a]:
            cell(name,f.title(),*(total[a][f+'_'+k] for k in
                ['games','offer','only','armed','flip','capture','sure','unique','took','wins','sole']))


if __name__=='__main__':
    rows,records=load()
    print('# Five-tile books at J7 and 22/22')
    print()
    if SCYTHE:
        print('240 verified games. Each trio uses Crown and Bulb with one other family. Bow and Seed are archived controls. Scythe uses both handednesses, with 10 placements per seat, compared with five for each other family.')
    elif TRIO:
        print('240 verified games. All books have Crown and Bulb. The four-pattern control adds both Bow and Seed. Each trio keeps just the named addition.')
    elif HORN:
        print('240 verified games. Previous five includes Crown, Bow, Seed, Bulb and Trident. Full six adds Horn. Reduced four removes Bow and Seed from Full six.')
    else:
        print('240 verified games. Four tiles is the previous Cudgel book. Five tiles includes Crown, Bow, Seed and Bulb. With Trident adds the fifth family. Crown and Seed change shape between the four- and five-tile books.')
    print()
    print('Paired differences include 95% intervals from 10,000 bootstrap samples of deck pairs within starter and collector groups, preserving both seats and all books. Percentage differences are points. Intervals are exploratory and unadjusted for multiple comparisons.')
    print()
    print('An unbreakable claim survives every legal response. Only unbreakable family counts decisions where all such claims belong to that family, potentially with multiple actions or rotations.')
    print()
    print('Captures count opposing tiles removed. Decisions count once even with multiple choices. Clearance removes an opponent from the last missing site while retaining every previously owned site of that formation. Follow-up checks for a Hold on that exact set by the next own turn. Wins can credit multiple patterns. Sole family counts wins where only that family survived.')
    summarize(rows,'All decks',SEEDS)
    summarize(rows,'Starter decks',STARTERS)
    summarize(rows,'Collector decks',list(COLLECTORS))
    print('\n## Collector results by style')
    print('\nEach style has 16 games per book. Results are wins / losses / draws.')
    head('Style',*NAMES)
    for style in sorted({r['p1'] for r in records if r['cohort']=='Collector'}):
        cells=[]
        for a in ARMS:
            rset=[r for r in records if r['book']==a and style in (r['p1'],r['p2'])]
            assert len(rset)==16
            wins=sum(r['winner']!=0 and r['p'+str(r['winner'])]==style for r in rset)
            draws=sum(r['draw'] for r in rset)
            cells.append(f'{wins} / {16-wins-draws} / {draws}')
        cell(style.title(),*cells)
