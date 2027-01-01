"""Describe the next own turn after a broken Hold under the existing rule."""
import csv
from collections import Counter
from five import TRIO_BOOKS, jobs
from five_report import head, cell, read


def labels(claims):
    return {(name,tuple(ns)) for name,ns in claims}


def kind(first, second):
    if not second:
        return 'none'
    if any(name not in {f for f,_ in first} for name,_ in second):
        return 'new family'
    if second-first:
        return 'new placement'
    return 'repeat'


records=[]
for seed,swap,book in jobs(trio=True):
    key = f'{seed}-{int(swap)}-{book}'
    g,d = read(key,'json'),read(key,'frames')
    ts=g['turns']
    for i,t in enumerate(ts[:-2]):
        if not t['armed']:
            continue
        original = labels(t['armed'])
        nxt=ts[i+2]
        assert nxt['p']==t['p']
        second=labels(nxt['armed']) if i+3<len(ts) else set()
        possible=labels(l['mask'] for l in d['frames'][i+2]['lines'])
        assert second<=possible
        records.append(dict(book=book,key=key,turn=i+1,player=t['p'],first=sorted(original),
                            defense=ts[i+1]['action'],counterclaim=bool(ts[i+1]['armed']),
                            available=kind(original,possible),chosen=kind(original,second),
                            restored=bool(second & original),
                            clean_switch=bool(second and not (second & original) and kind(original,second)=='new family'),
                            next_action=nxt['action'],next_shapes=sorted(second),
                            next_wins=bool(second and i+4==len(ts) and g['winner']==t['p'] and g['hits']),
                            eventual_winner=g['winner'],result=g['reason']))
with open('trio-replies.csv','w') as stream:
    w=csv.DictWriter(stream,list(records[0]),lineterminator='\n')
    w.writeheader()
    w.writerows(records)
print('# What happened after the defender broke a Hold?')
print()
print('Only current-rule replays are used. Count broken Holds that leave the attacker another turn. A second Hold requires a nonterminal action that arms at least one formation. Classify each opportunity once, giving priority to a new family, then a new placement of an original family, then only the original sites. A new family may come alongside a restored original. The column for immediate survival counts second Holds winning after the very next reply. These are sequences in existing games, with no changes to the rules or bots.')
head('Book','Breaks','Any offer','New family offered','Any taken','Only original sites','New placement only','New family taken','New family without restoration','Second Hold survived','Games with consecutive Holds')
for b in TRIO_BOOKS:
    rows=[r for r in records if r['book']==b]
    offers=Counter(r['available'] for r in rows)
    used=Counter(r['chosen'] for r in rows)
    cell(b,len(rows),len(rows)-offers['none'],offers['new family'],len(rows)-used['none'],used['repeat'],
         used['new placement'],used['new family'],sum(r['clean_switch'] for r in rows),sum(r['next_wins'] for r in rows),
         len({r['key'] for r in rows if r['chosen']!='none'}))
