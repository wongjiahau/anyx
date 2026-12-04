---
title: "Poentaro's settings stay lists, and constraints say what a list can't"
date: 2026-12-04
author: wongjiahau
---

## Decided

- Metadata and each style stay lists of settings. A preset overrides only
  the settings it names; a record would fill every field it leaves out
  with its default and so override everything.
- What a list can't say, `checked` states: a setting is set at most once
  (in the metadata, a preset's metadata and each style, where `bold` and
  `regular` both set "font weight"), and a row height, font size, measure
  count or column count is not zero.
- A value that says what it sets is written bare: `bold`, `italic`,
  `serif`. One that doesn't is written choice first: `(hide) resting
  parts`, `(show) underline`, `(merge) duplicate measures across parts`.
- Lengths are `Points` (`32 points`), not bare numbers or `pt` in a name.
  Poentaro's own code says row height and note number width are points.
- A style setting left out is Poentaro's default for that kind, and the
  defaults differ by kind (font size from the row height, or following
  the lyrics or notes), so the schema writes them down as a comment, read
  from Poentaro's `src/grouper` on master, not its `ARCHITECTURE.md`,
  which leaves out dynamics.

## Tried and ruled out

- A record per kind of text with each default as a `DEFAULT`: a preset's
  override would reset the fields it doesn't name, and a `DEFAULT` can't
  name the row height, which lives outside the record.
- One `Style` record with `Optional` fields: wordy to write
  (`something of (Points) is (14 points)`), and it keeps the duplicate
  problem for the metadata list around it.

## Watch out

- `_ each as _ by _` maps without flattening: follow it with
  `joined together` for a list of problems.
- A list literal first in `joined together` or `joined with` has no type
  of its own: ascribe it.
- Two overloads where one calls the other read as recursion to the
  termination checker: give them different names.

In the code: `config/examples/poentaro.schema.anyx`, the section after
`## ── settings set once`; the test `a_setting_is_set_once_and_no_size_is_zero`
in `config/tests/check.rs`.
