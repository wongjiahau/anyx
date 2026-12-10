---
title: Records stay, as syntax; a list of settings doesn't replace them
author: wongjiahau
date: 2026-12-08
---

## Decided

Optional fields need a record-like construct: leaving something out
needs units with edges that don't depend on order, and those come only
from optional parts of a name (ruled out earlier), comma-separated
phrases (a record, however spelled), or a list of settings. Records stay
in the surface language. Following Koka's min-gen (minimal but general),
the most we take out is the kernel's part: TODO step 75 proposes lowering
a record to nested dependent pairs of labelled parts in the elaborator.

## Tried and ruled out

- Phrase groups in a head, `layout { title (Text = ""), … }`: a record
  type written inline, so a rename, not a removal.
- A list of settings folded over a default, `layout [title "Demo",
  (hide) resting parts]`. Four general mechanisms make it light: list
  literals read by expected type, proof holes filled by evaluation,
  custom type errors, and one generic settings type indexed by the
  constructors used. But a field whose type names an earlier field
  needs each setting indexed by the settings before it, which is
  induction–recursion in the kernel (only Agda has it), and makes
  settings ordered. Not worth it to drop `RECORD`.

## Watch out

The four mechanisms are still worth having on their own: typed list
literals serve tables (step 70), auto-filled proofs remove `obviously`,
and custom errors help any indexed type.

In the code: `core/TODO.md` step 75; the kernel's record checking is
`crates/anyx-core/src/kernel/record_checking.rs`.
