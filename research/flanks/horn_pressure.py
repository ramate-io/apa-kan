"""Summarize the optional STUDY_PRESSURE replay audit, once per family and decision."""
from collections import Counter, defaultdict
import csv
import sys
from five import jobs, SCYTHE_BOOKS, HORN_BOOKS, TRIO_BOOKS
from five_report import read, cell, head

scythe = '--scythe5' in sys.argv
trio = '--trio' in sys.argv
stats, games = defaultdict(Counter), defaultdict(set)
events = []
for seed, swap, book in jobs(horn=not (trio or scythe), trio=trio, scythe=scythe):
    key = f'{seed}-{int(swap)}-{book}'
    game, data = read(key,'json'), read(key,'frames')
    counts = stats[book]
    turns = game['turns']
    counts['no_hold_lockout'] += game['reason']=='LockedOut' and not any(t['armed'] for t in turns[:-1])
    for i,(turn,frame) in enumerate(zip(turns,data['frames'],strict=True)):
        assert 'pressure' in frame
        if i and turns[i-1]['armed']:
            assert frame['pressure'] is None
            continue
        counts['decisions'] += 1
        report = frame['pressure']
        if report is None:
            continue
        exposed = defaultdict(list)
        for idx,action,attack,needed in report['exposures']:
            for family in needed:
                exposed[family].append((idx,action,attack))
        for family, choices in exposed.items():
            safe = report['safe']
            played_safe = turn['idx'] in safe
            games[book,family].add(key)
            counts[family,'positions'] += 1
            counts[family,'alternatives'] += len(choices)
            counts[family,'safe'] += bool(safe)
            counts[family,'one'] += len(safe)==1
            counts[family,'played_safe'] += played_safe
            counts[family,'allowed'] += any(row[0]==turn['idx'] for row in choices)
            for idx,action,attack in choices:
                events.append([key,i+1,turn['p'],family,turn['legal'],len(safe),played_safe,
                               turn['action'],idx==turn['idx'],action,attack])

with open('scythe5-pressure.csv' if scythe else 'trio-pressure.csv' if trio else 'horn-pressure.csv','w') as stream:
    w=csv.writer(stream,lineterminator='\n')
    w.writerow(['game','turn','player','required','legal','safe','played_safe','played',
                'played_exposure','exposure','example_attack'])
    w.writerows(events)

print('# Which patterns restrict the opponent’s choices?')
print()
print('For each decision without a pending Hold, try every legal action. Credit a family if an action starts no Hold, leaves the game live and gives the opponent a forced Hold win that depends on the family. Exclude any position after that action with another immediate win independent of that family. Test every legal defense against the original claims. A fork can depend on multiple families.')
print()
print('Safe means avoiding immediate defeat and a forced win by the next Hold, within this search only. A safe choice can start its own Hold. Counts describe tactical options, without inferring bot intent. The CSV lists each exposure and an example winning response.')
head('Suite','Lockouts before any Hold','Decisions without a Hold','Required family','Games','Decisions exposed','Exposing actions','Safe choice exists','Exactly one safe choice','Chose safe','Played exposure')
for book in (SCYTHE_BOOKS if scythe else TRIO_BOOKS if trio else ('trident',*HORN_BOOKS)):
    c=stats[book]
    for family in sorted({k[0] for k in c if isinstance(k,tuple)}):
        cell(book,c['no_hold_lockout'],c['decisions'],family,len(games[book,family]),
             *(c[family,k] for k in ('positions','alternatives','safe','one','played_safe','allowed')))
