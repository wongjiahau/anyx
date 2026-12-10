---
title: A pattern binder spelled like a constructor matches that constructor
author: wongjiahau
date: 2026-12-10
---

## Decided

Poentaro's fifteen `… style` fields moved into `metadata { styles {
title { … }, lyrics { … } } }`, a `Styles` record, as TODO step 67 asked.

## Watch out

- In a record pattern, `notes ⁽notes` doesn't bind `notes`: `notes` is a
  constructor (of `Part kind`), so the pattern matches it. Where the
  value isn't data, the error now says so ("`notes` is a constructor of
  another type, …; bind a name no constructor has"); bind `notes ⁽notes
  style`.
- The termination checker used to count a call of an overloaded name as
  a call of every overload, so the per-style check was named `problems
  in the style _`. It now groups functions with every overload, checks
  their bodies, which picks each call's overload, and then proves
  termination using only the overloads picked.

In the code: `config/examples/poentaro.schema.anyx` (`Styles`, `problems
in each of the styles _`); `crates/anyx-core/src/kernel/termination.rs`
(`call_groups`, `check_termination`), `match_checking.rs`
(`ConstructorAsBinder`).
