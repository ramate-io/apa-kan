# RFCs

This directory contains Request for Comments (RFCs) for Apa Kan game features and technical designs.

Live play is the locked ruleset in the [root README How to play](../README.md) (ratchet reward + 2-2-1-1 on the additive braid-only-exact package). RFCs below are the design history; CLI flags they name may have been removed.

## Structure

Each RFC should be placed in its own directory with the naming convention:
```
rfc-NNN-NNN-NNN-descriptive-name/
```

Each RFC directory should contain:
- `README.md` - The main RFC document
- Supporting files, diagrams, and assets as needed

## Creating an RFC

1. Create a new directory following the naming convention
2. Copy the RFC template or create a README.md with:
   - Problem statement
   - Proposed solution
   - Implementation details
   - Alternatives considered
   - Open questions
3. Submit for review via pull request

## Index

- [rfc-001-001-001-rosette-redesign](./rfc-001-001-001-rosette-redesign/README.md) — 8-petal rosette board, color overwhelm, bench/bag, exact-`d` MOVE, stall-prevention RuleSet options
- [rfc-001-001-002-independent-channels](./rfc-001-001-002-independent-channels/README.md) — independent additive normal / zag / braid / bead edge channels; `--channel-mode additive` restores this stacking
- [rfc-001-001-008-independent-max-channels](./rfc-001-001-008-independent-max-channels/README.md) — experimental default: max match / max mismatch of any one channel; beads are light 5:3:1; braids remain the only heavy group
- [rfc-001-001-009-extremum-channels](./rfc-001-001-009-extremum-channels/README.md) — opt-in `--channel-mode extremum`: one winning effect per contact (or a dead contact on a tie)
- [rfc-001-001-010-capture-simple](./rfc-001-001-010-capture-simple/README.md) — `--ruleset capture-simple`: Capture E + extremum + combined draft caps (17 rings, 5 per color, 6 per zag/braid/bead)
- [rfc-001-001-011-extinction](./rfc-001-001-011-extinction/README.md) — `--ruleset extinction`: restore both capture marks by the end of a deficient reply
- [rfc-001-001-003-deck-building](./rfc-001-001-003-deck-building/README.md) — 27-tile collections, 7+4 public bench, reserves never usable, 6-ring-per-type cap (zag, braid, bead; braids count by slots)
- [rfc-001-001-004-beads](./rfc-001-001-004-beads/README.md) — fourth ring type: beads as a bomb against non-matching colors; unmatched bead rings +1 each, single match −1 per edge
- [rfc-001-001-005-capture-modifiers](./rfc-001-001-005-capture-modifiers/README.md) — every tile is a dot or a triangle: captures from that tile go to the mover's bench or to spawn tokens
- [rfc-001-001-006-emblems](./rfc-001-001-006-emblems/README.md) — one optional emblem slot per tile (Crescent Moon, Two Zag Zs); +1 deck cost; rare generation (200/1/1)
- [rfc-001-001-007-character-library](./rfc-001-001-007-character-library/README.md) — twenty-five named character medallion PNGs plus explicit `faceless`; ids and a Bevy asset manifest
- [rfc-000-000-00n-generation](./rfc-000-000-00n-generation/README.md) — two-pass tile generation; versioned character assignment (specific map, aesthetic embedding, fallback)
- [rfc-002-001-001-core-split](./rfc-002-001-001-core-split/README.md) — extract `apa-kan-core` (rules, bots, JSONL, clocks) from the Bevy client; dependency direction
- [rfc-002-001-002-accounts-ml-dsa](./rfc-002-001-002-accounts-ml-dsa/README.md) — account id, ML-DSA keys, link/approve, recovery cooldowns, signed envelopes (M1/M9)
- [rfc-002-001-003-store](./rfc-002-001-003-store/README.md) — storage traits, SQLite/Postgres backends, migrations, hybrid state tables (M1/M3+)
