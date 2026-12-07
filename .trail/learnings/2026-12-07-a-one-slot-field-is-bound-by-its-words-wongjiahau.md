---
title: A one-slot field is bound by its words
author: wongjiahau
date: 2026-12-07
---

## Decided

A record field of one slot may leave out its binder: `title (Text = "")`
binds `title`, and `(Visibility) resting parts` binds `resting parts`. The
binder is the field's words with the slot left out, as one rule wherever
the slot stands (prefix, postfix or circumfix), so `at most (Measures) per
system` binds `at most per system`. When those words read poorly as a
binder, the field names it, as before. A field of several slots, an
unnamed field, and every function or constructor head still name each
binder.

## Tried and ruled out

- Punning only when the slot is last (`title (Text)`): a postfix or
  circumfix field would need a second rule, and the user wanted one.

## Watch out

- The grammar reads a head's slot written as a type alone anywhere a head
  is, so `FUNCTION f (Natural) : …` parses; lowering refuses it ("only a
  record field of one slot may leave out its binder"). The generator warns
  that `doc` and `type alone` overlap: a doc string is an expression too,
  and `doc`, first, wins it, as intended.
- Changing a field's binder changes the generated code's field name, so
  the schemas were punned only where the binder already equalled the
  field's words.

In the code: `core/core.grammar.anyx` (`head argument`: `defaulted type`,
`type alone`); `crates/anyx-core/src/lowering.rs` (`Slot`, `field_parts`,
`slot_without_binder`, `record_type`); tests in
`crates/anyx-core/tests/records.rs`.
