---
title: "Macros are expanded by lowering, in two scopes, so they are hygienic"
author: Wongjiahau
date: 2026-11-30
id: l-b01376ca
scope: repo
status: active
src: agent
---

## Decided

- `MACRO (IF (c) THEN (a) ELSE (b)) IS ⁽QUOTE (...)` with `UNQUOTE (name)`; a
  call whose name holds a keyword is a use. The user wanted `IF` as the
  first macro rather than fixed sugar, as it can't be a function: anyx
  evaluates every argument, so a function would run both branches.
- Lowering expands a use: it lowers the template with the resolver in the
  declaring file's scope and no locals, and each `UNQUOTE` back in the use's
  file and locals. No tree is rewritten and no name renamed, and both kinds
  of capture are impossible: the template's binders can't capture an
  argument's names, nor the use's locals a template's names.

## Tried and ruled out

- A pass that substitutes arguments into the template before lowering. It
  can't be hygienic without knowing what names refer to, which only
  lowering knows: renaming a template's `WHEN first` breaks it when
  `first` is a constructor. It also needed the tree cloned, as lowering
  borrows it.
- A macro's head is written in parentheses: `MACRO (IF (c) THEN ...) IS
  ⁽QUOTE (...)`. Without them the keywords join one call,
  `MACRO IF _ THEN _ ELSE _ IS QUOTE _`; check with `anyx::parse`.

## Watch out

- On an error, lowering leaves the scope switched, so the error is
  reported in the file its span is in, the template's or the use's.
- A use inside an argument is lowered in the use's scope, whose chain of
  expansions leaves out the current one, so an `IF` in an `IF`'s branch
  isn't taken for the macro using itself.
- The grammar's macro use excludes `MATCH` and `UNQUOTE` with `NOT MATCHING
  REGEX`; adding a keyword the core owns means adding it there.

In the code: `crates/anyx-core/src/macros.rs` (collecting and checking),
`macro_use` and `unquote` in `lowering.rs`, `macro`/`macro use`/`unquote` in
`core/core.grammar.anyx`, `IF` in `prelude.anyx`, tests in
`crates/anyx-core/tests/macros.rs`.
