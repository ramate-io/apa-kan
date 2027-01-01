"""Build the Cudgel manifest once with SciPy 1.17.0. Scoring uses the frozen file."""
import itertools
import json
import random
import subprocess
import warnings
from pathlib import Path

import numpy as np
from scipy.optimize import Bounds, LinearConstraint, milp
from scipy.sparse import csc_matrix

styles = ['normal', 'braid', 'attack', 'emblems', 'balanced']
marks = ['crescent', 'zs', 'blocker', 'rosette']


def design(seed, seat, style):
    key = seed + seat
    tiles = json.loads(subprocess.check_output(['out/flanks', 'inventory', str(key)]))
    assert len(tiles) == 4096
    rng = random.Random(key)
    a, b = rng.sample('gboptm', 2)
    rows, weights = [], []
    for t in tiles:
        t['owner'] = seat + 1
        n, m, d = t['n_rings'], t['normal_rings'], t['dots']
        z, r, h = [t.get(k+'_rings', 0) for k in ('zag', 'braid', 'bead')]
        colors = [q['c'] for q in t['rings']]
        assert set(colors) <= set('gboptm')
        e = t.get('emblem')
        assert not e or e in marks
        cost = n + (-1 if e == 'rosette' else int(bool(e)))
        single = int(n == m == 1)
        fit = {'normal': 6*single + 2*m + 1.6*(single and d == 3),
               'braid': 7*r + 2.6*n + 1.1*(n == 3),
               'attack': 5*(h+z) + 2*(h*z > 0),
               'emblems': 3*single + 2*(n == 1),
               'balanced': 1.3*m + .7*(n == 2) + 1.3*(n == 3)}[style]
        affinity = dict(normal='crescent', attack='zs', braid='blocker')
        special = e in marks[:3]
        utility = 1.65*special + (5.5*special if style == 'emblems'
                                 else 1.8*(e is not None and affinity.get(style) == e))
        weights.append(fit + utility + 1.8*colors.count(a) + 1.1*colors.count(b) +
                       4*d + .55*(d == 3) + 1.5*n + .9*(t['capture'] == 'triangle') + rng.random()*1.45)
        rows.append([1, cost, d, z, r, h, *[colors.count(c) for c in 'gboptm'],
                     *[-int(e == mark) for mark in marks[:3]]])
    # A bonus for the first copy of each active ability. Rosette only reduces cost.
    matrix = np.hstack([np.array(rows).T, np.vstack([np.zeros((12, 3)), np.eye(3)])])
    lo = np.full(15, -np.inf)
    lo[0] = 11
    if style == 'attack':
        lo[3] = lo[5] = 2
    if style == 'braid':
        lo[4] = 4
    if style == 'balanced':
        lo[3:6] = 1
    hi = [11, 22, 22, 6, 6, 6, *([5]*6), 0, 0, 0]
    with warnings.catch_warnings():
        warnings.filterwarnings('ignore', message='Unrecognized options detected.*')
        result = milp(-np.array(weights + [3 if style == 'emblems' else 1.25]*3),
                      integrality=1, bounds=Bounds(0, 1),
                      constraints=LinearConstraint(csc_matrix(matrix), lo, hi),
                      options={'threads': 1, 'random_seed': 1, 'mip_rel_gap': .0005})
    assert result.success, result.message
    hand = [tiles[i] for i in np.flatnonzero(result.x[:len(tiles)] > .5)]
    rng.shuffle(hand)
    assert len(hand) == 11
    return hand


def pair(seed, styles):
    hands = [design(seed, seat, style) for seat, style in enumerate(styles)]
    assert len({t['id'] for hand in hands for t in hand}) == 22
    return dict(seed=seed, styles=styles, hands=hands)


if __name__ == '__main__':
    pairs = list(itertools.combinations(styles, 2))*2
    data = dict(pilot=pair(87100000, ['attack', 'braid']),
                scored=[pair(87100200+2*i, names) for i, names in enumerate(pairs)])
    Path('collectors.json').write_text(json.dumps(data, separators=(',', ':')).replace('},{"seed":', '},\n{"seed":')+'\n')
