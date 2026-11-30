---
title: "Macros expand when a file is loaded, so lowering and the kernel never see one"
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
- Expansion is a pass over the parse tree right after loading, not part of
  lowering: lowering borrows the tree for its whole run, so it can't lower a
  tree it builds itself. Lowering refuses a `MacroUse` it is handed.
- A macro's head is written in parentheses: `MACRO (IF (c) THEN ...) IS
  ⁽QUOTE (...)`. Without them the keywords join one call,
  `MACRO IF _ THEN _ ELSE _ IS QUOTE _`; check with `anyx::parse`.

## Watch out

- Not hygienic: template names resolve at the use.
- Arguments are expanded before the template, so an `IF` inside an `IF`'s
  branch isn't taken for the macro using itself.
- The grammar's macro use excludes `MATCH` and `UNQUOTE` with `NOT MATCHING
  REGEX`; adding a keyword the core owns means adding it there.

In the code: `crates/anyx-core/src/macros.rs`, `load` and
`lower_expression` in `files.rs`, `macro`/`macro use`/`unquote` in
`core/core.grammar.anyx`, `IF` in `prelude.anyx`, tests in
`crates/anyx-core/tests/macros.rs`.
