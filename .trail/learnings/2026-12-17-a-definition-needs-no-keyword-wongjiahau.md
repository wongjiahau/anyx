---
title: "A core definition needs no keyword, and a record type is named by one"
date: 2026-12-17
author: wongjiahau
---

## Decided

- `FUNCTION` is gone: a definition is `name : Type = value`. Nothing else at
  the top of a file has that shape, and many definitions aren't functions.
- `RECORD Name WITH { ... }` is gone too. A record type is structural, so its
  name is only an alias: `Range : Type = ⁽RECORD { ... }`.
- `DATA` keeps its keyword, since it makes new constructors, which no shape
  says. `PUBLIC`, `CALLABLE` and `SERVER` mark a definition directly.

## Watch out

- A value with a keyword must be grouped, `= ⁽MATCH ...`. Ungrouped, the
  keyword splits the whole definition, so nothing in the tree looks like one.
  The parse error says so, because the generated one can't.
- Without a keyword before it, a definition's doc is the first slot of its
  head, as a constructor's is. Before a symbol name, `# Doc. ((a : T) && (b :
  T)) : T = ...`, it sits beside the grouped head instead.

In the code: `definition`, `equation` and `defined head` in
`core/core.grammar.anyx`; `parser::Definition`'s methods in
`crates/anyx-core/src/lowering.rs`; `parse` in `crates/anyx-core/src/files.rs`.
