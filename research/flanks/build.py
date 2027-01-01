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
    code = code.replace(key, """Self::BookA if std::env::var("STUDY_BOOK").as_deref() == Ok("six") =>
                &[Crown, Arc, Seed, Diamond, DoubleTriangle, Wheel],
            Self::BookA if std::env::var("STUDY_BOOK").as_deref() == Ok("reduced") =>
                &[Crown, Diamond, DoubleTriangle, Wheel],
            Self::BookA if std::env::var("STUDY_BOOK").as_deref() == Ok("trident") =>
                &[Crown, Arc, Seed, Diamond, DoubleTriangle],
            Self::BookA if std::env::var("STUDY_BOOK").as_deref() == Ok("seedtrio") =>
                &[Crown, Seed, Diamond],
            Self::BookA if matches!(std::env::var("STUDY_BOOK").as_deref(), Ok("trio" | "scythe5")) =>
                &[Crown, Arc, Diamond],
            Self::BookA if std::env::var("STUDY_BOOK").as_deref() == Ok("quartet") =>
                &[Crown, Arc, Seed, Diamond],
            Self::BookA if std::env::var_os("STUDY_FLANKS").is_some() =>
                &[Crown, DoubleTriangle, Diamond, Seed],
            """ + key)
    # Five-tile books reuse the public family slots in this disposable build.
    key = "let inner = |offset: usize| RING_I[(i + offset) % 8];"
    assert code.count(key) == 1
    code = code.replace(key, key + """
            if book == PatternBook::BookA &&
                matches!(std::env::var("STUDY_BOOK").as_deref(), Ok("scythe5" | "seedtrio" | "trio" | "quartet" | "trident" | "six" | "reduced")) {
                let [l, r] = [RING_S[prev], RING_S[i]];
                match family {
                    Crown => add(&[a, l, b, r, c]),
                    Arc if std::env::var("STUDY_BOOK").as_deref() == Ok("scythe5") => {
                        for shoulder in [l, r] {
                            add(&[b, shoulder, inner(0), 0, inner(4)]);
                        }
                    }
                    Arc => add(&[a, l, inner(0), r, c]),
                    Seed => add(&[inner(7), l, inner(0), r, inner(1)]),
                    Diamond => add(&[inner(7), l, b, r, inner(1)]),
                    DoubleTriangle => add(&[RING_S[(i+6)%8], inner(7), l, inner(0), r]),
                    Wheel => {
                        add(&[l, inner(0), r, c, b]);
                        add(&[l, inner(0), r, a, b]);
                    }
                    _ => unreachable!(),
                }
                continue;
            }""")
    # The two candidates occupy the Arc slot. Only the generated masks change.
    branch = 'Arc => {'
    assert code.count(branch) == 1
    src.write_text(code.replace(branch, """Arc if std::env::var("STUDY_BOOK").as_deref() == Ok("scythe") => {
                    add(&[a, b, c, RING_S[prev]]);
                    add(&[a, b, c, RING_S[i]]);
                }
                Arc if matches!(std::env::var("STUDY_BOOK").as_deref(), Ok("rim" | "cudgel")) => {
                    add(&[a, RING_S[prev], b, RING_S[i]]);
                    add(&[RING_S[prev], b, RING_S[i], c]);
                }
                """ + branch))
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
