---
title: "Poentaro's settings are records whose fields default to unset"
date: 2026-12-04
author: wongjiahau
---

## Decided

- Metadata and each style are records. Every setting's type has an
  `unset` value, and its field's `DEFAULT` is `unset`, so a preset's
  `overriding { … }` changes only the settings it names, and a record
  sets each setting at most once by construction.
- What a record can't say, `checked` states: a row height, font size,
  measure count or column count is not zero.
- A value that says what it sets is written bare: `(bold)`, `(italic)`,
  `(serif)`. One that doesn't is written choice first: `((hide) resting
  parts)`, `((show) underline)`.
- Lengths are `Length` (`32 points` or `unset`), not bare numbers or `pt`
  in a name. Poentaro's own code says row height and note number width
  are points.
- A style setting left `unset` is Poentaro's default for that kind, and
  the defaults differ by kind (font size from the row height, or
  following the lyrics or notes), so the schema writes them down as a
  comment, read from Poentaro's `src/grouper` on master, not its
  `ARCHITECTURE.md`, which leaves out dynamics.
- The kernel checks a record-valued `DEFAULT` (`title style {}` reads
  back as the record's values in order), and a recursive function
  computes on a record argument as on a constructor.

## Tried and ruled out

- Lists of settings: a list can't say a setting appears once, so the
  schema needed duplicate checks (`[bold, regular]` both set the weight).
- A record with real defaults (`DEFAULT 24 points`): a preset's override
  would reset every field it leaves out, and a `DEFAULT` can't name the
  row height, which lives outside the style record.
- `Optional` fields: wordy to write (`something of (Points) is (14
  points)`).

## Watch out

- Fields of one record must bind different names, even in different
  fields: `title style (style)` and `lyrics style (style)` clash.
- `_ each as _ by _` maps without flattening: follow it with
  `joined together` for a list of problems.
- A list literal first in `joined together` or `joined with` has no type
  of its own: ascribe it.
- Two overloads where one calls the other read as recursion to the
  termination checker. That's fine when the call is on a field of the
  record taken apart, as `problems in (metadata)` calling `problems in
  (style)`.

In the code: `config/examples/poentaro.schema.anyx`, `RECORD Metadata`,
`RECORD Style` and the section `## ── sizes that aren't zero`;
`check_fields` in `crates/anyx-core/src/kernel/record_checking.rs`; the
tests `a_setting_is_set_once_and_no_size_is_zero` in `config/tests/check.rs`
and `a_default_may_be_a_record`, `a_call_on_a_record_computes` in
`crates/anyx-core/tests/records.rs`.
