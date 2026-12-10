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
  constructor (of `Part kind`), so the pattern matches it, and the error
  is the unhelpful "MATCH and constructor patterns need a fully applied
  declared data type". Bind a name no constructor has, `notes ⁽notes
  style`.
- The termination checker counts an overloaded call as a call of every
  overload. `problems in (styles : Styles)` calling `problems in ⁽title`
  (meant for `Style`) looked like recursion through `problems in
  (metadata : Metadata)`, so the per-style check got its own name,
  `problems in the style _`.

In the code: `config/examples/poentaro.schema.anyx` (`Styles`, `problems
in each of the styles _`).
