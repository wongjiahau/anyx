---
title: A record field's default goes on its slots, and only records have optional things
author: wongjiahau
date: 2026-12-07
---

## Decided

- A field's default is written on each slot, as `_ : _ = _`:
  `between (low : Natural = 1) and (high : Natural = 2)`,
  `(restarts : Restart policy = always restart)`. The old
  `… DEFAULT between 1 and 2` repeated the field's words.
- Every slot of a field has a default, or none does: a value writes the
  whole field or leaves it out.
- Only a record has optional things. Optional parts `[ … ]` of functions,
  constructors and `DATA` are to go (step 69's second half): a call writes
  every part, and what may be left out is a field of a record argument,
  whose braces give the commas, as in
  `fd / find [file] { matching "\\.rs$", in ["src"], (including hidden ones) }`.
  Two declarations, `search _` and `search _ under _`, cover a short call
  with one option; `duration { 1 hours, 30 minutes }` covers `Duration`.

## Tried and ruled out

- Records as one-constructor `DATA` with optional parts, to drop `RECORD`:
  the user preferred records with optional fields, so functions lose
  optional parts instead.
- Settings wrapped in a dummy word, `with (search (hidden) only [file])`:
  key-value thinking. Settings read as phrases of the sentence.

## Watch out

- A type ending in `⁽` must become parentheses before `= value`:
  `(parts : List of ⁽Part = [])` puts `= []` inside the group.

In the code: `parameter` in `core/core.grammar.anyx` (an `OPTIONAL` `=`
group); `Resolver::record_type`, `parameter` and `slot` in
`crates/anyx-core/src/lowering.rs`; tests in
`crates/anyx-core/tests/records.rs`.
