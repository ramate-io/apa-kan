"""Audit the matching, count opportunities and bootstrap whole deck pairs."""
import csv
import gzip
import json
import random
import sys
from statistics import median
from collections import Counter, defaultdict
from pathlib import Path

out = Path('out')
abc = '--abc' in sys.argv
collectors = '--collectors' in sys.argv
if collectors:
    pairs = {r['seed']: r for r in json.loads(Path('collectors.json').read_text())['scored']}
assert not (collectors and abc)
arms = ('arc', 'cudgel') if collectors else (('arc', 'scythe', 'rim') if abc else ('arc', 'flanks'))
prefix = 'collector-' if collectors else 'abc-' if abc else ''
titles = dict(cudgel='Cudgel', arc='Book A', scythe='Book B · Scythe', rim='Book C · Rim', flanks='Flanks book')
# Independent check against the perimeter in board order, including the seam.
rim = [24,2,4,5,7,8,10,11,13,14,15,17,19,20,22,23]*2
homes = [{17,18,19,20}, {5,6,7,8}]
tips = set(rim[::2])
shared = {}


def check_geometry(side, seat, arm):
    counts = dict(arc=14, scythe=10, rim=10, cudgel=10, flanks=5)
    assert Counter(f for f,_ in side) == {arm:counts[arm], 'crown':5, 'diamond':5, 'seed':6}
    fixed = [(f,n) for f,n in side if f != arm]
    assert shared.setdefault(seat, fixed) == fixed
    assert not any(homes[seat].intersection(n) for _,n in side)
    if arm in ('rim','cudgel','scythe'):
        windows = [rim[i:i+4] for i in range(16)] if arm!='scythe' else [
            rim[i:i+5:2]+[rim[i+offset]] for i in range(0,16,2) for offset in (1,3)]
        expected = {tuple(sorted(w)) for w in windows if not homes[seat].intersection(w)}
        assert {tuple(sites) for f,sites in side if f==arm} == expected


def tip_counts(counts, own, frame, arm, sites, player):
    # Count at most once per decision. A fork requires two legal continuations
    # from the same three already occupied tips, before this action.
    ready = [group for group in sites if all(own & (1<<n) for n in group)]
    lines = [(line['mask'][0], set(line['mask'][1])) for line in frame['lines']]
    paired = any({arm,'crown'} <= {f for f,ns in lines if g <= ns} for g in ready)
    finish = any(g <= ns for g in ready for _,ns in lines)
    fork = any(len({tuple(sorted(ns)) for _,ns in lines if g <= ns}) >= 2 for g in ready)
    active = any(f == arm for f,_ in lines)
    only = active and all(f==arm for f,_ in lines)
    side_offer = any(f==arm and not ns & homes[1-player] for f,ns in lines)
    for k, event in dict(ready=bool(ready), ready_finish=finish, fork=fork,
                         paired=paired, independent=only, lateral=side_offer,
                         overlap=active and any(f=='crown' for f,_ in lines)).items():
        if event:
            counts[k]+=1
            counts[k+'_games']=1

families = ['crown', 'diamond', 'seed']
rows = {}
games = []
matches = {}
evidence = defaultdict(list)
placements = defaultdict(Counter)
for seed in (pairs if collectors else range(87021100, 87021140, 2)):
    for swap in (0,1):
        for arm in arms:
            key = f'{seed}-{swap}-{arm}'
            def read(kind):
                return json.loads(gzip.decompress((out / f'{key}.{kind}.gz').read_bytes()))
            game, detail = read('json'), read('frames')
            assert (game['seed'],game['swapped'],game['flanks']) == (seed,bool(swap),arm=='flanks')
            assert game.get('book', 'flanks' if game['flanks'] else 'arc') == arm
            hands = [[{k:v for k,v in tile.items() if k!='owner'} for tile in h] for h in game['hands']]
            if swap:
                hands.reverse()
            assert matches.setdefault(seed,hands) == hands
            if collectors:
                assert hands == [[{k:v for k,v in tile.items() if k!='owner'} for tile in h]
                                 for h in pairs[seed]['hands']]
            masks = detail['masks']
            for seat,side in enumerate(masks):
                check_geometry(side,seat,arm)
            groups = [[tips.intersection(n) for f,n in side if f=='crown'] for side in masks]
            turns = game['turns']
            assert len(turns)==len(detail['frames'])
            counts = Counter(actions=len(turns), games=1, p1=int(game['winner']==1),
                             holds=int(game['reason']=='PatternHold'), lockouts=int(game['reason']=='LockedOut'),
                             draws=int(not game['winner']))
            assert counts['holds'] == bool(game['hits'])
            wins = {f for f,_ in game['hits']}
            if abc or collectors:
                if wins:
                    enemy_home = homes[2 - game['winner']]
                    counts['edge_win'] = int(any(f==arm and enemy_home.isdisjoint(ns)
                                                 for f,ns in game['hits']))
                counts['long'] = len(turns) >= 80
                counts['edge_family'] = bool(wins & {arm, 'crown'})
                counts['outside_seed'] = int(bool(wins) and 'seed' not in wins)
            for f in wins:
                counts[f+'_win'] = 1
                counts[f+'_sole'] = int(len(wins)==1)
            if collectors:
                for seat, side in enumerate(masks, 1):
                    for f,sites in side:
                        if f==arm:
                            placements[arm, seat, tuple(sites)]['games'] += 1
            for i,(t,frame) in enumerate(zip(turns,detail['frames']),1):
                counts.update({k:t[k] for k in ['captures','gains']})
                counts['gain_moves'] += bool(t['gains'])
                counts['capture_moves'] += bool(t['captures'])
                # The final move may leave a mask on a lockout with no reply.
                # Count claims only when a defending turn actually follows.
                claims = t['armed'] if i < len(turns) else []
                counts['terminal_masks'] += bool(t['armed']) and i==len(turns)
                counts['arms'] += bool(claims)
                counts['multi'] += len(claims) > 1
                forced_lines = [line for line in frame['lines'] if not line['breaks']]
                counts['any_forced'] += bool(forced_lines)
                counts['played_forced'] += any(l['action']==t['action'] for l in forced_lines)
                player = t['p']-1
                own = frame['occ'][player]
                enemy = frame['occ'][1-player]
                counts['occupied'] += (own|enemy).bit_count()
                if abc or collectors:
                    tip_counts(counts, own, frame, arm, groups[player], player)
                for f in [arm]+families:
                    lines = [l for l in frame['lines'] if l['mask'][0]==f]
                    assert bool(lines) == (f in t['offers'])
                    taken = [l for l in lines if l['action']==t['action']]
                    assert bool(taken)==any(f==family for family,_ in claims)
                    forced = [l for l in lines if not l['breaks']]
                    near = f in t['near']
                    events = dict(near=near, offer=bool(lines), chosen=bool(taken),
                                  forced=bool(forced), selected_forced=any(l in forced for l in taken),
                                  surprise=bool(taken) and not near, flip=bool(taken and t['gains']),
                                  solo_offer=bool(lines) and len(t['offers'])==1)
                    for label,value in events.items():
                        if value:
                            counts[f+'_'+label] += 1
                            counts[f+'_'+label+'_games'] = 1
                    if collectors and f == arm and lines:
                        winning_turn = f in wins and i == len(turns)-1
                        counts['only_finish_win'] += int(winning_turn and len(t['offers'])==1)
                        counts['only_forced_win'] += int(winning_turn and
                            {l['mask'][0] for l in forced_lines}=={f})
                        for sites in {tuple(l['mask'][1]) for l in lines}:
                            slot = placements[arm, t['p'], sites]
                            slot['offers'] += 1
                            slot['armed'] += any(tuple(l['mask'][1])==sites for l in taken)
                            slot['wins'] += winning_turn and [f,list(sites)] in game['hits']
                    if f == arm and lines:
                        evidence[f].append(dict(game=key, turn=i, seat=t['p'], played=t['action'],
                            armed=bool(taken), gains=t['gains'], near=near, win=f in wins and i==len(turns)-1,
                            offer=lines, before=frame['occ']))
                target = [sum(1<<n for n in sites) for f,sites in masks[player] if f==arm]
                near_targets = [m for m in target if (m & ~own).bit_count()==1]
                assert bool(near_targets)==(arm in t['near'])
                counts['blocked'] += bool(near_targets) and all(m & enemy for m in near_targets)
            rows[seed,swap,arm]=counts
            styles = {}
            if collectors:
                first, second = pairs[seed]['styles'][::1-2*swap]
                styles = dict(p1_style=first, p2_style=second)
            games.append(dict(key=key,**styles,reason=game['reason'],winner=game['winner'],
                              surviving=' + '.join(sorted(wins)),**dict(counts)))
assert len(matches)==20 and len(games)==40*len(arms)
with open(prefix+'games.csv','w') as stream:
    keys=list(dict.fromkeys(k for row in games for k in row))
    table=csv.DictWriter(stream,keys,restval=0,lineterminator="\n")
    table.writeheader()
    table.writerows(games)
(out/(prefix+'opportunities.json')).write_text(json.dumps(evidence,indent=1))
blocks = {a:[rows[s,0,a]+rows[s,1,a] for s in matches] for a in arms}
totals = {a:sum(blocks[a],Counter()) for a in arms}
rng = random.Random(283284)
samples = [rng.choices(range(len(matches)),k=len(matches)) for _ in range(10000)]

def metric(num,den,scale):
    value=[]
    for a in arms:
        n = num.replace('target',a)
        x = [r[n] for r in blocks[a]]
        y = [r[den] for r in blocks[a]]
        value.append([scale*sum(x)/sum(y)] + [
            scale*sum(map(x.__getitem__,p))/sum(map(y.__getitem__,p)) for p in samples])
    cells = [f'{v[0]:.2f}' for v in value]
    for left,right in ([(1,0),(2,0),(1,2)] if abc else [(1,0)]):
        delta = [z-b for z,b in zip(value[left],value[right])]
        ordered = sorted(delta[1:])
        cells.append(f'{delta[0]:+.2f} [{ordered[249]:+.2f}, {ordered[9749]:+.2f}]')
    return ' | '.join(cells)

print('# Matched results')
print()
if collectors:
    print('80 verified games, 40 per book. Both use J7, 22/22, Crown, Diamond and Seed. Differences are Cudgel minus Short Arc. Paired 95% intervals resample 20 independent deck pairs 10,000 times, preserving both seats and books. Percent differences are percentage points.')
    print()
    print('| Metric | Short Arc | Cudgel | Difference and 95% interval |')
    print('|---|---:|---:|---:|')
elif abc:
    print('A uses Short Arc, B uses Scythe and C uses four consecutive perimeter sites (Rim). All include Crown, Diamond and Seed.')
    print()
    print('120 verified games, 40 per book. Paired 95% intervals use 10,000 bootstrap samples of the 20 independent deck pairs, preserving seats and treatments. Percent differences are percentage points.')
    print()
    print('| Metric | A | B | C | B − A | C − A | B − C |')
    print('|---|---:|---:|---:|---:|---:|---:|')
else:
    print('80 scored and replayed games, 40 per book. Intervals resample the 20 independent deck pairs 10,000 times, keeping both seats and books together. Differences are Flanks book minus Book A. Percent differences are in percentage points.')
    print()
    print('| Metric | Book A | Flanks book | Difference and 95% interval |')
    print('|---|---:|---:|---:|')
for label,num,den,scale in [
    ('Actions per game','actions','games',1),('Mean occupied sites before play','occupied','actions',1),
    ('Opponent tiles captured per 100 actions','captures','actions',100),
    ('Tiles gained by flip per 100 actions','gains','actions',100),
    ('Holds armed per 100 actions','arms','actions',100),
    ('Multiple masks armed per 100 actions','multi','actions',100),
    ('Short Arc or Flanks finish offers per 100 actions','target_offer','actions',100),
    ('Short Arc or Flanks Holds per 100 actions','target_chosen','actions',100),
    ('Short Arc or Flanks win (%)','target_win','games',100),
    ('Short Arc or Flanks sole family win (%)','target_sole','games',100),
    ('Crown win (%)','crown_win','games',100),
    ('Diamond win (%)','diamond_win','games',100),
    ('Seed win (%)','seed_win','games',100),
    ('Lockout (%)','lockouts','games',100),('First seat win (%)','p1','games',100)]:
    if abc or collectors:
        label = label.replace('Short Arc or Flanks','Tested family')
    print('|',label,'|',metric(num,den,scale),'|')
if abc or collectors:
    for label,num in [('Games offering tested family','target_offer_games'),
                      ('Games offering only tested family at least once','independent_games'),
                      ('Games with a tested-family win clear of both homes','edge_win'),
                      ('Games with a Hold win excluding Seed','outside_seed'),
                      ('Games won with Crown or tested family','edge_family'),
                      ('Games reaching 80 actions','long')]:
        print('|',label+' (%)','|',metric(num,'games',100),'|')
    if collectors:
        print('| Games starting a Hold with tested family (%) |',metric('target_chosen_games','games',100),'|')
        print('| Games offering an unbreakable tested claim (%) |',metric('target_forced_games','games',100),'|')
        print('| Wins where only the tested family could start a Hold (%) |',metric('only_finish_win','games',100),'|')
        print('| Wins where only the tested family offered an unbreakable claim (%) |',metric('only_forced_win','games',100),'|')
    print()
    print('## Outer tips and independent finishes')
    print()
    print('Each cell counts decisions / distinct games. A lateral offer uses no home sites on either side. Independent means no other family could be completed by any legal action at that decision.')
    print()
    print('| Event | Short Arc | Cudgel |' if collectors else '| Event | A | B | C |')
    print('|---|' + '---:|'*len(arms))
    for label,k in [('Independent finish available','independent'),('Lateral finish available','lateral'),
                    ('Crown and tested family both available','overlap'),
                    ('Three eligible tips already held','ready'),
                    ('Can finish through those tips','ready_finish'),
                    ('Two or more distinct finishes through the same held tips','fork'),
                    ('Can choose Crown or tested family through the same held tips','paired')]:
        print('|',label,'|',' | '.join(f"{totals[a][k]} / {totals[a][k+'_games']}" for a in arms),'|')
for a in arms:
    r=totals[a]
    print()
    print('##', 'Short Arc' if collectors and a=='arc' else titles[a])
    print()
    print(f"{r['actions']} decisions, {r['captures']} opponent tiles captured and {r['gains']} gained by flip. {r['holds']} Hold wins, {r['lockouts']} lockout{"" if r["lockouts"] == 1 else "s"} and {r['draws']} draw{"" if r["draws"] == 1 else "s"}. The Hold counts exclude terminal moves without a reply ({r['terminal_masks']} with a pending mask).")
    print()
    if abc or collectors:
        lengths = [row['actions'] for row in games if row['key'].endswith('-'+a)]
        print(f"Median length was {median(lengths):g} actions, ranging from {min(lengths)} to {max(lengths)}. {r['long']} games lasted at least 80 actions. P1 won {r['p1']} times.")
        print()
    print('| Family | One away | Finish offered | Holds armed | Unbreakable offered → taken | Games with offer | Games armed | Games won | Sole family |')
    print('|---|---:|---:|---:|---:|---:|---:|---:|---:|')
    for f in [a]+families:
        def v(m):
            return r[f+'_'+m]
        print(f"| {'Short Arc' if f=='arc' else f.title()} | {v('near')} | {v('offer')} | {v('chosen')} | {v('forced')} → {v('selected_forced')} | {v('offer_games')} | {v('chosen_games')} | {v('win')} | {v('sole')} |")
    print()
    print(f"Across all families the bot chose an unbreakable placement on {r['played_forced']} of {r['any_forced']} decisions with one available. Several winning choices can coexist.")
    print()
    print(f"On {r['blocked']} of {r[a+'_near']} decisions one site short of the tested family, opponents occupied every candidate gap. Of {r[a+'_chosen']} Holds armed in that family, {r[a+'_flip']} included a flip gain and {r[a+'_surprise']} started without any one-away placement in the family.")
print()
cohort = 'collector decks' if collectors else 'starters'
print(f'One away counts geometry before play. A legal finish can also arise by flipping a tile during a move. Unbreakable means no legal reply removes that particular claim. Family counts can overlap. Sole family means every surviving claim belongs to that family. Intervals describe sampling variation for these bots and {cohort}. They are exploratory, with no adjustment for multiple comparisons.')

if collectors:
    print('\n## Collector styles\n')
    print('Each style faced the other four with two fresh deck pairs per matchup, in both seats. Each row covers 16 games per book. The final column in each book counts victories that included the tested pattern.')
    print()
    print('| Style | Short Arc W–L–D | With Arc | Cudgel W–L–D | With Cudgel |')
    print('|---|---:|---:|---:|---:|')
    for style in sorted({row['p1_style'] for row in games}):
        cells = [style.title()]
        for a in arms:
            group = [g for g in games if g['key'].endswith('-'+a)
                     and style in (g['p1_style'],g['p2_style'])]
            assert len(group) == 16
            victories = [g for g in group if g['winner'] and g[f"p{g['winner']}_style"] == style]
            w = len(victories)
            d = sum(g['draws'] for g in group)
            cells.extend([f'{w}–{16-w-d}–{d}', str(sum(g.get(a+'_win',0) for g in victories))])
        print('|', ' | '.join(cells), '|')
    print('\n### Sensitivity to emblem specialists\n')
    print('This exploratory split removes games involving the emblem style. Other deck styles can still use emblems. Each cell counts wins including the tested family over games in the group.')
    print()
    print('| Matchups | Short Arc | Cudgel |')
    print('|---|---:|---:|')
    for include in (True, False):
        cells = ['With emblem specialist' if include else 'Without emblem specialist']
        for a in arms:
            group = [g for g in games if g['key'].endswith('-'+a) and
                     ('emblems' in (g['p1_style'], g['p2_style'])) == include]
            cells.append(f"{sum(g.get(a+'_win',0) for g in group)}/{len(group)}")
        print('|', ' | '.join(cells), '|')

    print('\n## Matched outcomes\n')
    print('Each row compares the same 40 seat assignments across both books. The two columns for a single book count games that met the condition under that book alone.')
    print()
    print('| Event | Both books | Short Arc book only | Cudgel book only | Neither |')
    print('|---|---:|---:|---:|---:|')
    for label,key in [('Tested family','target_win'),('Crown or tested family','edge_family'),
                      ('Unbreakable tested claim available','target_forced_games'),
                      ('Seed','seed_win'),('Lockout','lockouts')]:
        counts = Counter(tuple(bool(rows[seed,swap,a][key.replace('target',a)]) for a in arms)
                         for seed in pairs for swap in (0,1))
        print('|',label,'|',' | '.join(str(counts[t]) for t in [(1,1),(1,0),(0,1),(0,0)]),'|')


    print('\n## Winning placements\n')
    print('Counts are per exact placement. The same game can credit several placements. Offers count distinct decisions, including alternatives the player passed up. The CSV lists all placements, including those with zero wins.')
    print()
    print('| Family | Seat | Sites | Offers | Holds | Wins |')
    print('|---|---:|---|---:|---:|---:|')
    with open('collector-placements.csv','w') as stream:
        table = csv.writer(stream, lineterminator='\n')
        table.writerow(['family','seat','sites','offers','holds','wins'])
        assert len(placements)==48
        for (a,seat,sites), counts in sorted(placements.items()):
            assert counts['games']==40
            row = ['Short Arc' if a=='arc' else 'Cudgel',seat,' '.join(map(str,sites)),
                   counts['offers'],counts['armed'],counts['wins']]
            table.writerow(row)
            if counts['wins']:
                print('|',' | '.join(map(str,row)),'|')
