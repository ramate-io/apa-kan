# Freeze and timing

Engine `727830aae1a1920ce8cadb3e282ef771594b6aa8` on Linux x86-64, AMD EPYC 9V74, four CPUs of quota. Rust 1.95.0, locked release, no default features. Both binaries were copied aside before the run. See [smoke archive](smoke.tar.gz) for their SHA-256 digests, the full command lines, effective rules, drafts, collection and mask fingerprints.

Seed 80300 only, 2026-12-24 18:08:49–18:12:52 UTC. Two jobs during other builds and desktop checks. All twelve games passed replay and the paired collection check. The 242.4 seconds of wall time include replay. Mean time per job was 40.30 seconds with 56.58 seconds for the slowest. At four jobs that suggests about 81 + 40 minutes for the full 480 + 240 games, or 113 + 57 minutes if every game took the longest observed time. One seed cannot bound the tail. Keep all scheduled seeds and the full budget.

| Cell | Palette | Turns | Mean depth | Hit limit | Zero depth | Nodes | Play s | Replay s |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| I-A | permute | 121 | 5.53 | 119 | 0 | 3978320 | 47.48 | 3.086 |
| I-A | standard | 105 | 4.7 | 104 | 0 | 3432160 | 54.069 | 2.514 |
| I-B | permute | 61 | 5.46 | 60 | 0 | 1980160 | 31.067 | 1.297 |
| I-B | standard | 86 | 6.3 | 86 | 0 | 2838000 | 42.051 | 1.152 |
| I-C | permute | 104 | 4.92 | 102 | 0 | 3397684 | 45.285 | 1.43 |
| I-C | standard | 74 | 4.85 | 73 | 0 | 2409208 | 41.542 | 1.231 |
| II-A | permute | 126 | 5.38 | 126 | 0 | 4158000 | 44.924 | 1.092 |
| II-A | standard | 138 | 5.23 | 137 | 0 | 4547736 | 53.707 | 1.093 |
| II-B | permute | 65 | 5.71 | 64 | 0 | 2112096 | 21.059 | 1.062 |
| II-B | standard | 105 | 6.15 | 105 | 0 | 3465000 | 28.319 | 2.02 |
| II-C | permute | 54 | 4.59 | 53 | 0 | 1749240 | 24.339 | 1.135 |
| II-C | standard | 70 | 4.64 | 69 | 0 | 2277096 | 31.596 | 1.086 |

Mean depth 5.32, 36,344,700 nodes or about 78,100 per summed play-second including draft, 1,098/1,109 at the node limit. These are budget-limited searches. The defenders broke all 11 of 17 answered episodes that admitted a break. No systematic one-reply miss appeared here or in the six pinned SWAP fixtures. This small check does not establish search strength. Smoke, development probes and historical games contribute zero observations to selection.
