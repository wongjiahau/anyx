---
title: "Records become structural, and the core's symbols become keywords"
author: Wongjiahau
date: 2026-12-01
id: l-7c4d20e9
scope: repo
status: active
src: agent
---

## Decided

- Consistency is a design priority (AGENTS.md). Its first use: symbol
  words belong to users, the core's constructs are UPPERCASE keywords.
  `:` is `AS`, `->` is `TO`. Punctuation (brackets, `,`, `_`, `₎`, `⁽`)
  isn't a word and stays.
- Records are structural, as a telescope: field order is part of the
  type so a field may depend on an earlier one. No subtyping and no row
  polymorphism. `RECORD Name WITH [...]` is an alias; `DATA` is the only
  nominal type.
- Records are a kernel primitive (a named Σ telescope), chosen by the
  user over elaborating each shape to a generated `DATA`. Elaboration
  can't type `{ }` with no expected type, since field types are only
  known to the checker, nor handle universes cleanly. The soundness
  argument is now per rule (formation, introduction, `MATCH`
  elimination, equality of normal forms), in TODO step 48.
- A field written as its value alone is no special case: its name is
  `_`, a mixfix name with no name parts, and `(x AS T) (y AS T)` is a
  field `_ _`. Fields may share a name, as overloads do, when some
  slot's types are ground and different; an entry fills the first, in
  order, whose types fit. Patterns tell them apart by position.
- A record type is written `RECORD { ... }`: types are values, so the
  parser must tell a binder from an ascription before checking runs.
- An unnamed field is an entry wholly in parentheses, the same in types,
  values and patterns. The user's argument: a parenthesized entry is
  visibly its own construct, as `(| |)` already is, and unnamed fields
  exist to read cleanly. `⁽` covering a whole entry is refused.
- Destructuring is `LET (pattern) BE (value) IN (body)`, a one-case
  `MATCH`. Nested in another keyword construct it is grouped,
  `IS ⁽LET ...`, since keyword runs join into one call. `ETC`, last only, ignores the rest; without it a missing
  field is an error, like Rust's `..`.

- Defaults count toward a record type's identity. If they didn't, two
  types the kernel treats as equal could fill `{ }` differently.
- No eta for records for now: it's sound but it's a new kernel rule, so
  add it only when a proof needs it.
- Generators name a shape by its first alias in file order; other
  aliases point at it. A schema needing an anonymous shape is refused,
  not named from its fields, which would be a naming heuristic.

## Tried and ruled out

- `pattern = (value) ; body`: it can be a grammar node as `_ : _` is,
  and reads well for computed values, but it would make `=` and `;` the
  core's, against the keyword rule.
- `THE`, `JUST`, `ANY`, `UNNAMED` for unnamed fields: awkward in types,
  or wordy where the point is to read cleanly.
- An editor view concealing keywords as symbols: once users may name a
  function `_ : _`, it would show the core's `AS` and theirs alike, and
  diffs, terminals and agents read raw text. Muting keywords in the one
  generic highlighting is fine.
- A formatter that turns parentheses into `₎`/`⁽`: the fewest-parentheses
  form isn't unique, and which one reads better is a judgement.
- Records without field order: no dependent fields.

## Watch out

- Universes: a record with a `Type` field is a `Kind`, and a `Kind`
  field is refused, or `Type : Type` comes back.
- A `LET` whose field pattern can fail must be refused by coverage, not
  waved through because records have one constructor.
- A `DEFAULT` may name only earlier fields of its record, never an outer
  local, so the value it fills in is the same wherever it is filled.
- Trying an entry against several fields of one name can leave an
  overload choice recorded from a failed try.

In the code: TODO step 48 in `core/TODO.md`; `kernel/record_checking.rs`
(formation, `{ }`, patterns), `Term::RecordType`/`Record`/`Fields`,
`Value::Record`, `Pattern::Record`; the generators' `Schema::records`.
