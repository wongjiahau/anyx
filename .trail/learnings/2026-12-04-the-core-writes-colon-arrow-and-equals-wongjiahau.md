---
title: "The core writes :, -> and =, not AS, TO and IS"
date: 2026-12-04
author: wongjiahau
---

## Decided

- `(n : Natural)`, `(n : Natural) -> Vector of (n)`, and `FUNCTION f : T
  = body`, `LAMBDA x = body`, `MACRO (...) = ⁽QUOTE (...)`. The user found
  `AS` on every parameter and field hard to read, and gave up the
  2026-12-01 rule that every core construct is an UPPERCASE keyword.
- `:` and `->` are the core's alone: a file can't declare a name with
  either. `=` stays free, so a file's `_ = _` (text equality, today)
  doesn't clash: a definition is the shape `_ : _ = _`, not `_ = _`.
- The base parser is unchanged (option A). A run splits at its keywords
  first, then at all its symbol words alike. So a head or a body that is
  itself a symbol call is grouped:
  `FUNCTION ((m : Natural) <= (n : Natural)) : Boolean = ⁽MATCH ...` and
  `LAMBDA other = ⁽(other) = (text)`. A body that starts with a word or
  `⁽` needs nothing.

## Tried and ruled out

- A split level for `:`, `->` and `=` between keywords and other symbols
  in the base parser (option B): it would spare the grouping above, but
  changes the base syntax for every language on anyx, the protocol's
  `=` included. The user chose A.

## Watch out

- `anyx::format` may rewrite `((it : item) -> Boolean)` as
  `(it : item₎ -> Boolean)`: the same tree, but harder to read.
- An error column after a parameter moves left by one: `:` is shorter
  than `AS`.

In the code: `core/core.grammar.anyx` (`definition`, `typed head`,
`declared head`, `lambda definition`, `macro definition`, and the regex
keeping `:` and `->` out of names); `parser::DeclaredHead::head` and
`result` in `crates/anyx-core/src/lowering.rs`.
