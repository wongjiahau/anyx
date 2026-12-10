---
title: Copying and freeing values, not evaluating, overflowed the stack
date: 2026-12-04
author: wongjiahau
---

## Decided

- The kernel's values share what they hold. A constructor's arguments, a
  list's items and a blocked call's parts are reference counted, so a
  copy is cheap and shallow. Each call copies its environment, so before
  this, checking a config was quadratic in a list's length and recursed
  once per item while copying.
- Shared values are freed in a loop, not by Rust's recursive drop.
- `evaluate` and `read_back` grow the stack on the heap when it runs low,
  with `stacker`, as rustc's `ensure_sufficient_stack` does. Evaluation
  still recurses once per item a function walks; this covers it without
  rewriting the evaluator as a machine with its own stack.
- `_ <= _` on `Natural` is defined by recursion in the prelude, and the
  kernel computes it in one step on two literals, as Lean's kernel
  computes `Nat.ble` on big integers. A body-less built-in was tried
  first, but it meant nothing on an unknown number: `(0) <= (n)` stayed
  stuck. The prelude owns the name, so a file can't redeclare `_ <= _`
  for the shortcut to answer wrongly.

## Tried and ruled out

- `stacker` alone: the overflow moved from evaluation to `Value::clone`,
  then to `drop_in_place`. Both recurse once per list item.
- Sharing only constructor arguments and list items: blocked calls
  (`Neutral::Apply`, `Neutral::Match`) still copied their arguments and
  environment deeply.
- `Value::Neutral(Rc<Neutral>)`: about 24 sites match through
  `Value::Neutral(Neutral::Local(_))`, which can't look through an `Rc`.
  Sharing the parts inside `Neutral` keeps those patterns.
- `impl Drop for Value`: it forbids moving out of a `Value` in a `match`,
  which the evaluator does everywhere. The `Drop` is on the `Values`
  wrapper instead.

## Watch out

- To find what overflows, read macOS's crash report:
  `~/Library/Logs/DiagnosticReports/<test binary>-*.ips` holds the
  overflowing thread's frames. `lldb --batch` hung.
- Without the constraints, a schema checks 5,000 parts linearly. Run a
  long list against a schema with constraints and one without, to tell
  whether checking or evaluation is slow.

In the code: `Values`, `Items` and `Neutral` in
`crates/anyx-core/src/kernel.rs`; `AT_MOST` there and `_ <= _` in `crates/anyx-core/prelude.anyx`; `deep` in
`crates/anyx-core/src/kernel/evaluation.rs`; the test
`a_long_list_checks_on_a_small_stack` in `config/tests/check.rs`.
