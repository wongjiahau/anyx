---
title: "Implicit parameters are declared inside the parameter type that determines them, as (| name: Type |)"
author: Wongjiahau
date: 2026-11-30
id: l-3e8e8575
scope: repo
status: active
src: agent
---

## Decided

- `(| access: Access |)` in a slot of a data type, in a declaration
  parameter's type, declares a parameter a call never writes. The checker
  works it out by matching that parameter's type against its argument's
  synthesized type, and records the value by id, as overloads are.
- `(| |)` because a custom bracket needs no keyword and it is
  mirror-symmetric; the user turned down `(? ?)` for not being.
- No way to pass one explicitly. Since each implicit sits in a data type's
  slot of a later parameter's type, a call can always work it out; an
  argument with no type of its own is ascribed, `([] : List of (Text))`.

## Tried and ruled out

- Agda's `{name : Type}` clashes with `{ }` record values; Haskell's
  unbound names turn a typo into a parameter.
- An implicit inside a function call, such as `Shape of ((| pick |))`,
  is refused: the normalized type can't say which value made it.

## Watch out

- Adding the `(| |)` alternative made the parser generator's overlap
  analysis hang: it re-compared the same rule pairs exponentially. It now
  keeps each pair's answer, except a `false` found while a recursive pair
  was cut short.

In the code: `core/core.grammar.anyx` (`implicit`), `implicits` and
`implicit_scope` in `crates/anyx-core/src/lowering.rs`,
`solve_implicits` in `kernel/checking.rs`, `kernel/implicit.rs`,
`found` in `crates/anyx-generator/src/overlap.rs`, tests in
`crates/anyx-core/tests/implicit.rs`.
