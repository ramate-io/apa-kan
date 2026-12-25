# Starter composition and tactical choice

Pinned candidate b8451f327cce344e42e70e74cc385c16e88d23b4, including #222’s starter v1. Main bb84b35 contains #221. Only this research branch has treatments. No player records. Never merge.

Pairs 0–1 are pilots. Pairs 2–41 are the complete scored sample. For each pair generate accounts a and b, with independent extra streams a2 and b2, and one common play seed. Reverse complete accounts for BA. Both seats use the standard palette. Every size (27, 54) and profile (natural, no beads, no braids, neither, no zags, asymmetric) gets its own C search draft. For asymmetric change a on even pairs and b on odd pairs to neither. Keep the assignment on reversal. Rescore the natural picks on each transformed collection as a static diagnostic.

The 27 natural C games double as controls for a two-by-two comparison of pressure removals and surround flips. Three additional games per order reuse each control draft. Total 40 × 2 × (2 × 6 + 3) = 1,200 scored games. Keep every result. No tuning, clock, depth probe or seed substitution. Both seats use exactplay minimax with 33,000 nodes and 650 iterations. Rebuild the draft once per block at validation and replay all actions. Do not add pilot games to scores.

Primary contrasts per 100 decisions are enemy-removal actions when disabling flips under removals, and beneficial flips when disabling removals under flips. Separate legal opportunities from choices given an opportunity. Report first announced Hold and geometric threats separately. Compare paired conditions with two-sided 95% intervals by deleting one whole pair (both orders) at a time. Other estimates are exploratory and sparse strata are inconclusive. Retain the production evaluator for every treatment.
