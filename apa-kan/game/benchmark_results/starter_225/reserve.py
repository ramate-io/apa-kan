"""Hold two worker slots while the release browser uses software rendering."""
import sys
from pathlib import Path
from time import sleep
from argparse import Namespace

study, binary, out, ready = map(Path, sys.argv[1:])
sys.path.insert(0, str(study.resolve()))
import run

def reserve():
    while not ready.exists():
        sleep(2)
    print(run.now(), "browser reservation released", flush=True)

class ReservedPool(run.ThreadPoolExecutor):
    def __enter__(self):
        super().__enter__()
        self.submit(reserve)
        self.submit(reserve)
        print(run.now(), "two of four slots reserved for acceptance", flush=True)
        return self

run.ThreadPoolExecutor = ReservedPool
run.run(Namespace(stage="score", jobs=4, binary=binary, out=out, references=study / "references"))
