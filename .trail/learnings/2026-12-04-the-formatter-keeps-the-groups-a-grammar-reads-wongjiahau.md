---
title: "The formatter keeps the groups a grammar reads, and a last bracket breaks before its run"
date: 2026-12-04
author: wongjiahau
---

## Decided

- `(x)` and `x` are the same call tree, but a grammar can tell them apart
  with `PARENTHESIS`: core reads `(checked : Proof) DEFAULT obviously` as
  an unnamed field. The plain formatter can't know that, so a generated
  parser's `format` decodes the document first, and every node its decoder
  reads with `PARENTHESIS` is passed to `Layout::keep_group`, which keeps
  that grouping as written.
- Parens around a call split at an operator never become `₎` or `⁽`:
  `count : Natural₎ points` reads as if `:` reached `points`.
- A run with a `FORMAT` break that ends in a bracket, or in what `⁽`
  groups, stays on one line and lets that last part break, when it must
  break anyway, wouldn't fit on a line of its own, or the run breaks only
  once. So `RECORD Score WITH {` and `FUNCTION f : T = ⁽MATCH x WITH [`
  stay together, while a protocol `METHOD`, which breaks at `RETURNS` and
  `ERRORS`, still puts each on its own line.
- Comments above an element sit outside its first bracket, so they no
  longer force that bracket to break.
- Core's `DEFAULT` holds a plain expression, so `DEFAULT (unset)` and
  `DEFAULT unset` are the same; the formatter writes the latter.

## Tried and ruled out

- Comparing every argument's grouping strictly in the plain formatter:
  sound for any grammar, but it keeps `RETURNS ⁽y ⁽TEXT` and `1₎ f`
  everywhere no grammar cares.
- Hugging the last bracket whenever the run's head fits: it overrode the
  protocol's `METHOD` layout, which prefers `ERRORS [a, b]` on a line of
  its own.

## Watch out

- The decoder may record a group in a `ONE OF` alternative that then
  fails; keeping it as written is only more cautious.
- The two protocol tests `poentaros_schema_is_formatted` and
  `the_example_in_protocol_md_reads` failed before this change: the
  formatter already wrote `path ⁽path ⁽Text`.

In the code: `Layout::keep_group`, `Candidate`, `splits_at_operator`,
`Chain::into_doc`, `Doc::HuggingChain` and `comments_above` in
`crates/anyx/src/format.rs`; `format` and `READ_GROUPS` in
`crates/anyx-generator/src/support.rs`; the `defaulted` field's `FORMAT`
in `core/core.grammar.anyx`; tests in `crates/anyx/tests/format.rs`.
