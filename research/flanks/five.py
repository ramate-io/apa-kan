"""Shared manifest and independent geometry checks for the five-site comparison."""
import gzip
import json
import zipfile
from pathlib import Path

BOOKS = ('quartet', 'trident')
PROTOTYPES = {
    'crown': [10,11,13,14,15],
    'bow': [10,11,12,14,15],
    'seed': [9,11,12,14,16],
    'bulb': [9,11,13,14,16],
    'trident': [8,9,11,12,14],
}
HOMES = [{17,18,19,20}, {5,6,7,8}]
STARTERS = list(range(87021100,87021140,2))
COLLECTORS = {r['seed']:r for r in json.loads(Path('collectors.json').read_text())['scored']}
assert len(COLLECTORS) == 20
SEEDS = [s for pair in zip(STARTERS,COLLECTORS) for s in pair]
OUT = Path('out')


def control(seed):
    return 'rim' if seed in STARTERS else 'cudgel'


def jobs():
    for seed in SEEDS:
        for swap in (False, True):
            for arm in (control(seed), *BOOKS):
                yield seed, swap, arm


def archive(seed, swap):
    file = 'abc-candidates.zip' if seed in STARTERS else 'collector-games.zip'
    name = f'{seed}-{int(swap)}-{control(seed)}.json.gz'
    with zipfile.ZipFile(file) as z:
        return gzip.decompress(z.read(name))


def verify_shapes(arm, detail):
    # Rotate the five user-confirmed paths by 45 degrees using the actual
    # Cartesian board, independently of the Rust ring-index construction.
    points = [complex(*p) for p in detail['positions']]
    step = complex(1,1)/2**.5
    for side,home in zip(detail['masks'], HOMES, strict=True):
        expected = set()
        for name,path in PROTOTYPES.items():
            if name=='trident' and arm=='quartet':
                continue
            for r in range(8):
                nodes = []
                for n in path:
                    x = points[n]*step**r
                    hit, = [j for j,z in enumerate(points) if abs(x-z)<1e-5]
                    nodes.append(hit)
                if home.isdisjoint(nodes):
                    expected.add((name,tuple(sorted(nodes))))
        assert len(side)==len(expected)==(20 if arm=='quartet' else 24)
        assert expected == {(name,tuple(nodes)) for name,nodes in side}
