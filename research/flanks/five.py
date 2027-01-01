"""Shared manifest and independent geometry checks for the five-site comparison."""
import gzip
import json
import zipfile
from pathlib import Path

BOOKS = ('quartet', 'trident')
TRIO_BOOKS = ('quartet', 'trio', 'seedtrio')
SCYTHE_BOOKS = ('trio', 'seedtrio', 'scythe5')
SCYTHES = ([15,14,16,0,3], [15,17,16,0,3])
HORN_BOOKS = ('six', 'reduced')
HORNS = ([11,12,14,15,13], [11,12,14,10,13])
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


def jobs(horn=False, trio=False, scythe=False):
    for seed in SEEDS:
        for swap in (False, True):
            books = ('trident', *HORN_BOOKS) if horn else (control(seed), *BOOKS)
            for arm in (SCYTHE_BOOKS if scythe else TRIO_BOOKS if trio else books):
                yield seed, swap, arm


def archive(seed, swap, horn=False, trio=False, reference=None):
    file = 'abc-candidates.zip' if seed in STARTERS else 'collector-games.zip'
    if horn or trio:
        file = 'five-recordings.zip'
    book = 'quartet' if trio else 'trident' if horn else control(seed)
    if reference:
        assert reference in ('trio','seedtrio')
        file, book = 'trio-recordings.zip', reference
    name = f'{seed}-{int(swap)}-{book}.json.gz'
    with zipfile.ZipFile(file) as z:
        return gzip.decompress(z.read(name))


def verify_shapes(arm, detail):
    # Rotate the user-confirmed paths by 45 degrees using the actual
    # Cartesian board, independently of the Rust ring-index construction.
    points = [complex(*p) for p in detail['positions']]
    step = complex(1,1)/2**.5
    for side,home in zip(detail['masks'], HOMES, strict=True):
        expected = set()
        paths = list(PROTOTYPES.items())
        if arm=='scythe5':
            paths = [(k,v) for k,v in paths if k in ('crown','bulb')]
            paths.extend(('scythe',path) for path in SCYTHES)
        if arm in HORN_BOOKS:
            paths.extend(('horn',path) for path in HORNS)
        for name,path in paths:
            if arm=='reduced' and name in ('bow','seed'):
                continue
            if arm=='seedtrio' and name in ('bow','trident'):
                continue
            if arm=='trio' and name in ('seed','trident'):
                continue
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
        assert len(side)==len(expected)=={'scythe5':20,'seedtrio':15,'trio':15,'quartet':20,'trident':24,'six':34,'reduced':24}[arm]
        assert expected == {(name,tuple(nodes)) for name,nodes in side}
