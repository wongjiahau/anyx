# Machine code in the core

A typed assembly language for AArch64, as on Apple silicon, that is mostly a
library. The compiler knows no loop, `if` or variable. It knows an
instruction, a block and a repeat, and the checker knows what each needs.

```
cargo run -p anyx-core-assemble -- core/machine/examples/arithmetic.anyx > arithmetic.s
cc main.c arithmetic.s
```

`--linux` writes it for Linux instead.

## A program

```
## `0 + 1 + ... + (n - 1)`, with the count in `x1` and the total in `x2`.
sum below : Function of (1) words = ⁽LAMBDA machine =
  ⁽(machine) then set (x1) to 0 since (obvious)₎
    then set (x2) to 0 since (obvious)₎
    then while (LAMBDA done = ⁽LAMBDA before =
      ⁽(before) then go to (done) if (x1) (is at least) (x0) since (obvious))
      do (LAMBDA inside =
        ⁽(inside) then put the (sum) of (x2) and (x1) into (x2) since (obvious)₎
          then add 1 to (x1) since (obvious))₎
    then copy (x2) into (x0) since (obvious)₎
    then return since (obvious),
```

It is written as this, with no trace of `while` or a `LAMBDA`:

```
_sum_below:
  mov x1, #0
  mov x2, #0
Lsum_below_2:
  cmp x1, x0
  b.hs Lsum_below_1
  add x2, x2, x1
  add x1, x1, #1
  b Lsum_below_2
Lsum_below_1:
  mov x0, x2
  ret
```

## How it works

- **The machine is a value.** `Machine in (state)` is the machine stopped at
  one place, and its type says what each register and the stack hold. An
  instruction takes it and gives it back in its next state.
- **It is `ONCE`.** Using it twice would run two futures from one moment, and
  dropping it would lose the instructions before. So the instructions of a
  program are always one sequence.
- **States and proofs are `ERASED`.** `since (obvious)` proves what an
  instruction needs, such as that a register it reads holds a word. None of
  it is in the machine code.
- **One rule for jumps.** A label expects a state, and only a machine in that
  state goes to it. For a loop, that state is what stays true each time
  around.
- **Evaluating is compiling.** The checker can already evaluate a program.
  That runs `while` and leaves instructions, so such functions cost nothing.

## Files

- `aarch64.anyx`: the state, the instructions, blocks and jumps. An
  instruction is one definition: its type and its text.
- `structured.anyx`: `while` and `if`, with nothing to trust.
- `examples/arithmetic.anyx`: four functions, which CI calls from C on a Mac.

## What is trusted

The kernel, `aarch64.anyx`, `anyx-core-assemble` and the system's assembler.
A wrong type in `aarch64.anyx` would make wrong programs check. The types
are written by hand from the instructions' meaning, not checked against Arm's
machine-readable specification. `anyx-core-assemble` refuses a program that
uses another version of `aarch64.anyx`, or anything else `SERVER`, such as a
made up proof.

## What it doesn't do yet

- Memory is only the stack, by push and pop. There are no pointers, so no use
  after free to rule out yet (step 88 of `../TODO.md`).
- A state says that a register holds a word, not which. So the checker knows
  `sum below` is safe to run and returns a word, not that it is the right
  one. Bounds, and a sum type's tag deciding its payload, need that (step 89).
- A program can't call another (step 90), and uses only `x0` to `x7`.
- A program that never returns is accepted.
