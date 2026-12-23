# Machine code in the core

A typed assembly language for AArch64, as on Apple silicon, that is mostly a
library. The compiler knows no loop, `if` or variable. It knows an
instruction, a block and a repeat, and the checker knows what each needs.

```
cargo run -p anyx-core-assemble -- core/machine/examples/arithmetic.anyx > arithmetic.s
cc main.c arithmetic.s
```

`--linux` writes it for Linux instead.

## Hello, world

```
main : Function of (0) words = ⁽LAMBDA machine =
  ⁽(machine) then set (x0) to 1 since (obvious)₎
    then point (x1) at "Hello, world!\n" since (obvious)₎
    then set (x2) to 14 since (obvious)₎
    then write x2 bytes from x1 to file x0 since (obvious)₎
    then set (x0) to 0 since (obvious)₎
    then return since (obvious),
```

After `point`, the type of `x1` is `address of 14 bytes`, and after `set`,
that of `x2` is `the number 14`. So `write` can be checked: with 15, the
program is refused, as it would show whatever comes after the text.

```
cargo run -p anyx-core-assemble -- core/machine/examples/hello.anyx > hello.s
cc hello.s -o hello && ./hello
```

## A loop

```
## `0 + 1 + ... + (n - 1)`, with the count in `x1` and the total in `x2`.
sum below : Function of (1) words = ⁽LAMBDA machine =
  ⁽(machine) then set (x1) to 0 since (obvious)₎
    then set (x2) to 0 since (obvious)₎
    then forget which word is in (x1) since (obvious)₎
    then forget which word is in (x2) since (obvious)₎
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

## Pattern matching

A sum type is a state too: `one of (states) told by (x0)` is one of several
states, and `x0` holds the number of the one it is. A layout gives each kind
its state, so what `x2` holds depends on the tag:

```
holding (shape : Shape) : State = ⁽MATCH shape WITH [
  WHEN square THEN
    ((called with 3 words) with (the number 0) in (x0)) with (junk) in (x2),
  WHEN rectangle THEN (called with 3 words) with (the number 1) in (x0),
],
```

`then match` runs an arm for the kind it is. The arms are the core's own
`MATCH`, so a missing one is an error, and each starts in its kind's state:

```
then match (shapes) numbered by (LAMBDA it = number of (it)) reaching (returned)
  by (LAMBDA shape = ⁽MATCH shape WITH [
    WHEN square THEN ⁽LAMBDA it =
      ⁽(it) then put the (product) of (x1) and (x1) into (x0) since (obvious)₎
        then return since (obvious),
    WHEN rectangle THEN ⁽LAMBDA it =
      ⁽(it) then put the (product) of (x1) and (x2) into (x0) since (obvious)₎
        then return since (obvious),
  ]) since (obvious)
```

```
  cmp x0, #0
  b.ne Larea_5
  mul x0, x1, x1
  ret
Larea_5:
  mul x0, x1, x2
  ret
```

Reading `x2` for a square is refused. The last kind isn't compared with: the
only way into such a state, `then become`, has proof that the tag holds one
of the numbers. An arm may go to a label from outside the match, so a loop
can match each time around, as `collatz steps` does.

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
- **A loop's state is what stays true.** A register that counts holds the
  number 0 only the first time around, so `then forget which word is in
  (x1)` says less about it before the loop. It takes no instruction.
- **Evaluating is compiling.** The checker can already evaluate a program.
  That runs `while` and leaves instructions, so such functions cost nothing.

## Files

- `aarch64.anyx`: the state, the instructions, blocks and jumps. An
  instruction is one definition: its type and its text.
- `structured.anyx`: `while` and `if`, with nothing to trust.
- `examples/hello.anyx`: a whole program.
- `examples/arithmetic.anyx`: four functions.
- `examples/matching.anyx`: a sum type, and a loop that matches. CI runs all
  three on a Mac.

## What is trusted

The kernel, `aarch64.anyx`, `anyx-core-assemble` and the system's assembler.
A wrong type in `aarch64.anyx` would make wrong programs check. The types
are written by hand from the instructions' meaning, not checked against Arm's
machine-readable specification. `anyx-core-assemble` refuses a program that
uses another version of `aarch64.anyx`, or anything else `SERVER`, such as a
made up proof.

## What it doesn't do yet

- Memory is the stack, by push and pop, and texts that never change. There
  is none to write to through an address, nor to free, so no use after free
  to rule out yet (step 88 of `../TODO.md`).
- Only a number that is set is known; what is calculated from it is any
  word. So an index isn't proved to be in bounds, and the checker knows
  `sum below` is safe to run, not that its answer is right (step 89).
- A match compares with one kind after another, never by a table of jumps,
  and its tag stays in a register. The numbers of the kinds are written by
  hand, and checked.
- `write` may write fewer bytes, or fail; its answer in `x0` is only a word.
- On macOS it calls the system directly, whose numbers Apple doesn't promise
  to keep.
- A program can't call another (step 90), and uses only `x0` to `x7`.
- A program that never returns is accepted.
