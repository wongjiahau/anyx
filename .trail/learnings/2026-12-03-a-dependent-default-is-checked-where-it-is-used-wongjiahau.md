---
title: A record default whose type names earlier fields is checked against each record that uses it
author: wongjiahau
date: 2026-12-03
---

## Decided

- A `DEFAULT` whose type names the fields before it is checked at the
  declaration when it fits every value of them, and otherwise against each
  record that leaves its field out, with that record's values. This is
  Lean's auto-param `(h : p := by decide)`. It is sound: every record is
  still checked in full; only when an error shows up moves.
- anyx config constraints use it: a hidden value-alone field
  `(checked AS (cond) holds) DEFAULT obviously`, with
  `DATA (condition AS Boolean) holds WITH [obviously AS (true) holds]`.
  Several conditions go in one field joined with `and`: two value-alone
  fields whose types aren't ground clash.
- `Boolean` moved into the kernel, for the built-in
  `_ is the same text as _` (exact, character for character). A built-in
  can't be overloaded, so it doesn't take `_ is _`, which files declare.
- `RECORD Name WITH { ... }`: fields in braces, not the brackets of `DATA`'s
  alternatives.
- A `MATCH` takes a `[ ]` literal apart as the list constructors. The
  literal doesn't say its item type, so the item pattern must be a binding
  the case doesn't use; otherwise the match waits, as before.

## Watch out

- The evaluator recurses once per list cell and per unit of a number it
  counts down: `volume 80 percent` checked as at most 100 overflows a 2 MB
  test thread. The config tests and CLI run on a 256 MB stack, as the
  self-hosted parser tests do.
- `record_universe` checks a field's types before its default, so the
  default's type has its overloaded calls resolved.

In the code: `crates/anyx-core/src/kernel/record_checking.rs`
(`record_universe`, `check_record`, `names_slot_before`),
`CheckingError::DefaultDoesNotHold`, `kernel::TEXT_EQUALITY`,
`evaluation.rs` `match_pattern` (`unknown`), and
`config/examples/poentaro.schema.anyx` (the constraints section).

## Decided later: a constraint's messages are its problems

- A constraint's type is `(problems) are none`, with
  `obviously AS ([]) are none`. When it fails, the kernel reports each item
  of the worked-out list, written as anyx (`"X" is not a part`): the schema
  author picks the words by naming constructors. Any other failing dependent
  default reports its field and the type it doesn't fit.
- A closed list reads back as a `[ ]` literal, so `empty list of (item)`
  and `[]` compare equal. Tried keeping closed lists as literals in
  evaluation instead: that broke the self-hosted parser, whose list cases
  use the item type a literal doesn't record.

## Decided later: list functions live in the core prelude

- `_ joined with _`, `_ joined together`, `_ each as _ by _`,
  `_ keeping only _`, `_ has one where _`, `_ all pass _`, and
  `_ includes _` on `List of (Text)`, in `crates/anyx-core/prelude.anyx`,
  which every file, config schemas included, uses.
- `each as (Problem) by (LAMBDA …)` names its result type: an implicit
  parameter can't be a function type's result.

## Watch out (list functions)

- A generic list function rebuilds with its implicit `item`, never the type
  a list pattern binds, or it waits on `[ ]` literals.
- A bare `[ ]` argument doesn't say its item type: a generic call on one
  needs `([1, 2] AS List of (Natural))`. Typed fields and parameters don't.
- `₎` groups from the left edge of the whole declaration: start a body that
  uses it with `IS ⁽`.
- Termination treats overloads of one name as one group: an overload calling
  another of its name is refused as unstructured recursion, so the schema
  names `part names in all of _`, `parts named by _`, `parts chosen in _`.
- The append is `_ joined with _`, not `_ followed by _`, which
  `core/self-hosted/parser.anyx` declares for itself.
- The Rust generator skips functions whose body has a `LAMBDA`: no compiled
  form yet.
