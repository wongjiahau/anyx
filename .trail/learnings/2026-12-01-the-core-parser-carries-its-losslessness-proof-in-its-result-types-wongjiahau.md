---
title: "The core's parser carries its losslessness proof in its result types"
author: Wongjiahau
date: 2026-12-01
id: l-5e2c91a7
scope: repo
status: active
src: agent
---

## Decided

- The user asked for proofs in the self-hosted parser that Rust's type
  system couldn't enforce, not proofs for their own sake. Losslessness was
  picked: the tree written out, then the tokens left, are the input. The
  formatter and highlighter rely on it, and `crates/anyx` only tests it.
- Intrinsic, not a separate theorem over the parser: each result type is
  indexed by its input and holds the proof, so every return site is
  checked where it is written. A separate proof would have had to follow
  every `MATCH` of five mutually recursive fuelled functions.
- `⁽` is plain recursion (`left ⁽ (expression of the rest)`), not a stack
  of waiting left sides. Same tree, and no lemma about `around` needed.
- `Expressions` keeps each `,`: only the last element may lack one. That
  is stronger than `crates/anyx`'s `Vec<Element { comma: Option }>`, which
  allows a comma-less element in the middle.

- The lexer is proved too, with one step lemma split on state and
  character. `tokens of _ in _` uses the step's parts, `tokens emitted
  by _` and `state after _`, as matching on `(state) at (c)` in a proof
  doesn't refine the goal: the kernel abstracts only variables.

## Tried and ruled out

- Recursing through a helper on the step, `continuing (step) with (rest)`:
  the termination checker refuses the mutual pair, as only the helper's
  argument shrinks.
- One lemma name for both equalities' transitivity: overloads are picked
  by ground parameter types, and a proof's type isn't ground. So text
  uses `and in turn`, tokens `and so`.

- One equality for every type: implicits go only in a data type's slots,
  so `(a: (| T: Type |))` can't be written. Equality is on token lists.
- An implicit inside a function call in a parameter's type, such as
  `((| read |)) followed by ((| left |))`: refused, so `keeping` takes
  `read` and `left` explicitly.

## Watch out

- The proof doesn't cover fuel: the test checks nothing is left over.
- A wrong proof is often refused as "implicit arguments can't be worked
  out", not as a type mismatch: the implicit index is solved from the
  proof's type, and a wrong proof has no solution.
- Proofs are evaluated at run time, as every argument is.

In the code: `core/self-hosted/parser.anyx` (`equals`, `Parsed … from`,
`parsing _ loses no token`), `crates/anyx-core/tests/self_hosted_parser.rs`,
`shared_implicits` and `pattern` in `crates/anyx-core/src/lowering.rs`.
