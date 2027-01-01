"""Audit the matching, count opportunities and bootstrap whole deck pairs."""
import csv
import gzip
import json
import random
from collections import Counter, defaultdict
from pathlib import Path

out = Path('out')
arms = ('arc', 'flanks')
families = ['crown', 'diamond', 'seed']
rows = {}
games = []
matches = {}
evidence = defaultdict(list)
for seed in range(87021100, 87021140, 2):
    for swap in (0,1):
        for arm in arms:
            key = f'{seed}-{swap}-{arm}'
            def read(kind):
                return json.loads(gzip.decompress((out / f'{key}.{kind}.gz').read_bytes()))
            game, detail = read('json'), read('frames')
            assert (game['seed'],game['swapped'],game['flanks']) == (seed,bool(swap),arm=='flanks')
            hands = [[{k:v for k,v in tile.items() if k!='owner'} for tile in h] for h in game['hands']]
            if swap:
                hands.reverse()
            assert matches.setdefault(seed,hands) == hands
            masks = detail['masks']
            for side in masks:
                assert Counter(f for f,_ in side) == {arm:14 if arm=='arc' else 5,'crown':5,'diamond':5,'seed':6}
            turns = game['turns']
            assert len(turns)==len(detail['frames'])
            counts = Counter(actions=len(turns), games=1, p1=int(game['winner']==1),
                             holds=int(game['reason']=='PatternHold'), lockouts=int(game['reason']=='LockedOut'),
                             draws=int(not game['winner']))
            assert counts['holds'] == bool(game['hits'])
            wins = {f for f,_ in game['hits']}
            for f in wins:
                counts[f+'_win'] = 1
                counts[f+'_sole'] = int(len(wins)==1)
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
                    if f == arm and lines:
                        evidence[f].append(dict(game=key, turn=i, seat=t['p'], played=t['action'],
                            armed=bool(taken), gains=t['gains'], near=near, win=f in wins and i==len(turns)-1,
                            offer=lines, before=frame['occ']))
                target = [sum(1<<n for n in sites) for f,sites in masks[player] if f==arm]
                near_targets = [m for m in target if (m & ~own).bit_count()==1]
                assert bool(near_targets)==(arm in t['near'])
                counts['blocked'] += bool(near_targets) and all(m & enemy for m in near_targets)
            rows[seed,swap,arm]=counts
            games.append(dict(key=key,reason=game['reason'],winner=game['winner'],
                              surviving=' + '.join(sorted(wins)),**dict(counts)))
assert len(matches)==20 and len(games)==80
with open('games.csv','w') as stream:
    keys=list(dict.fromkeys(k for row in games for k in row))
    table=csv.DictWriter(stream,keys,restval=0,lineterminator="\n")
    table.writeheader()
    table.writerows(games)
(out/'opportunities.json').write_text(json.dumps(evidence,indent=1))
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
    delta=[z-b for b,z in zip(*value)]
    ordered=sorted(delta[1:])
    return f'{value[0][0]:.2f} | {value[1][0]:.2f} | {delta[0]:+.2f} [{ordered[249]:+.2f}, {ordered[9749]:+.2f}]'

print('# Matched results')
print()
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
    print('|',label,'|',metric(num,den,scale),'|')
for a in arms:
    r=totals[a]
    print()
    print('##', 'Book A' if a=='arc' else 'Flanks book')
    print()
    print(f"{r['actions']} decisions, {r['captures']} opponent tiles captured and {r['gains']} gained by flip. {r['holds']} Hold wins, {r['lockouts']} lockouts and {r['draws']} draws. The Hold counts exclude terminal moves without a reply ({r['terminal_masks']} with a pending mask).")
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
print('One away counts geometry before play. A legal finish can also arise by flipping a tile during a move. Unbreakable means no legal reply removes that particular claim. Family counts can overlap. Sole family means every surviving claim belongs to that family. Intervals describe sampling variation for these bots and starters. They are exploratory, with no adjustment for multiple comparisons.')
