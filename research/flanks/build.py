"""Build in a disposable copy. No changes to the game checkout or its catalog."""
import shutil
import subprocess
import tempfile
from pathlib import Path

here = Path(__file__).resolve().parent
root = here.parents[1]
with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    for file in ['Cargo.toml', 'Cargo.lock']:
        shutil.copy(root / file, work)
    core = work / 'apa-kan/core'
    shutil.copytree(root / 'apa-kan/core', core)
    for path in (root / 'apa-kan').iterdir():
        if path.name != 'core':
            (core.parent / path.name).symlink_to(path)
    src = core / 'src/pattern_catalog.rs'
    code = src.read_text()
    key = 'Self::BookA => &[Crown, Arc, Diamond, Seed],'
    assert code.count(key) == 1
    src.write_text(code.replace(key, """Self::BookA if std::env::var_os("STUDY_FLANKS").is_some() =>
                &[Crown, DoubleTriangle, Diamond, Seed],
            """ + key))
    (core / 'examples').mkdir()
    shutil.copy(here / 'study.rs', core / 'examples/flanks.rs')
    # Never share build artifacts with a production checkout.
    target = work / "target"
    subprocess.run(['cargo', 'build', '--manifest-path', work / 'Cargo.toml', '--locked',
                    '--release', '--example', 'flanks', '-p', 'apa-kan-core',
                    '--target-dir', target], check=True)
    (here / 'out').mkdir(exist_ok=True)
    binary = here / 'out/flanks.new'
    shutil.copy(target / 'release/examples/flanks', binary)
    binary.replace(here / 'out/flanks')
