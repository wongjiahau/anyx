//! Machine programs: which the checker refuses, what the rest are written
//! as, and, on an AArch64 computer, what running them answers.

use anyx_core::files::{self, Files};
use anyx_core_assemble::{Function, MACHINE, Platform, assemble, file};
use std::{fs, path::Path, process::Command};

const STRUCTURED: &str = include_str!("../../../core/machine/structured.anyx");
const ARITHMETIC: &str = include_str!("../../../core/machine/examples/arithmetic.anyx");

fn load(source: &str, machine: &str) -> Result<Files, String> {
    files::load("machine/examples/main.anyx", |path: &str| match path {
        "machine/examples/main.anyx" => Ok(source.to_owned()),
        "machine/aarch64.anyx" => Ok(machine.to_owned()),
        "machine/structured.anyx" => Ok(STRUCTURED.to_owned()),
        path => Err(format!("no {path}")),
    })
    .map_err(|error| error.message)
}

fn written_on(source: &str, machine: &str, platform: Platform) -> Result<Vec<Function>, String> {
    let files = load(source, machine)?;
    let checked = files.check().map_err(|error| error.message)?;
    assemble(&files, &checked, platform)
}

/// `steps`, on `(machine)`, as the one program of a file.
fn program(count: usize, steps: &str) -> String {
    format!(
        "USE \"../aarch64.anyx\",\nUSE \"../structured.anyx\",\n\
         f : Function of ({count}) words = ⁽LAMBDA machine = {steps},\n"
    )
}

#[track_caller]
fn body(count: usize, steps: &str) -> String {
    let functions = written_on(&program(count, steps), MACHINE, Platform::MacOs)
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(functions.len(), 1);
    assert_eq!(functions[0].arguments, count as u128);
    let (_, body) = functions[0].assembly.split_once("_f:\n").expect("a symbol");
    body.to_owned()
}

#[track_caller]
fn refuses(count: usize, steps: &str, expected: &str) {
    match written_on(&program(count, steps), MACHINE, Platform::MacOs) {
        Ok(functions) => panic!("accepted:\n{}", file(&functions, Platform::MacOs)),
        Err(message) => assert!(message.contains(expected), "{message}"),
    }
}

/// What a wrong proof is: `obvious` proves only what is true.
const FALSE_PROOF: &str =
    "`obvious` is `Proof that (true)`, where `Proof that (false)` is expected";

/// What two places that disagree about the machine are.
const WRONG_STATE: &str = "this is `Machine in ((registers (word) (junk)";

#[test]
fn a_program_is_written_in_order() {
    assert_eq!(
        body(
            2,
            "⁽(machine) then push (x1) since (obvious)₎
               then add 7 to (x0) since (obvious)₎
               then pop into (x3) since (obvious)₎
               then return since (obvious)"
        ),
        "  str x1, [sp, #-16]!\n  add x0, x0, #7\n  ldr x3, [sp], #16\n  ret\n"
    );
}

/// Checking or reading a step twice would double the time for each step
/// before it, so this would never end.
#[test]
fn a_long_program_is_checked_step_by_step() {
    let steps = "₎ then add 1 to (x0) since (obvious)".repeat(60);
    let steps = format!(
        "⁽(machine) then copy (x0) into (x1) since (obvious){steps}₎ then return since (obvious)"
    );
    assert_eq!(body(1, &steps).lines().count(), 62);
}

#[test]
fn a_loop_leaves_only_its_jumps() {
    let functions =
        written_on(ARITHMETIC, MACHINE, Platform::MacOs).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(
        functions[0],
        Function {
            symbol: "sum_below".into(),
            arguments: 1,
            assembly: "\
.globl _sum_below
.p2align 2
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
"
            .into(),
        }
    );
}

#[test]
fn a_register_is_read_only_when_it_holds_a_word() {
    refuses(
        1,
        "⁽(machine) then copy (x1) into (x0) since (obvious)₎ then return since (obvious)",
        FALSE_PROOF,
    );
    refuses(0, "⁽(machine) then return since (obvious)", FALSE_PROOF);
}

#[test]
fn the_stack_is_left_as_it_was() {
    refuses(
        1,
        "⁽(machine) then push (x0) since (obvious)₎ then return since (obvious)",
        FALSE_PROOF,
    );
    refuses(
        1,
        "⁽(machine) then pop into (x0) since (obvious)₎ then return since (obvious)",
        FALSE_PROOF,
    );
    // A loop that pushes each time around doesn't come back to its state.
    refuses(
        1,
        "⁽(machine) then while (LAMBDA done = ⁽LAMBDA before =
             ⁽(before) then go to (done) if (x0) (equals) (x0) since (obvious))
           do (LAMBDA inside = ⁽(inside) then push (x0) since (obvious))₎
           then return since (obvious)",
        WRONG_STATE,
    );
}

#[test]
fn a_number_fits_its_instruction() {
    refuses(
        0,
        "⁽(machine) then set (x0) to 65536 since (obvious)₎ then return since (obvious)",
        FALSE_PROOF,
    );
    refuses(
        1,
        "⁽(machine) then add 4096 to (x0) since (obvious)₎ then return since (obvious)",
        FALSE_PROOF,
    );
}

#[test]
fn both_ways_reach_the_same_state() {
    // Only one of them sets `x1`.
    refuses(
        1,
        "⁽(machine) then reach (called with 2 words)
             if (LAMBDA no = ⁽LAMBDA before =
               ⁽(before) then go to (no) if (x0) (equals) (x0) since (obvious))
             by (LAMBDA yes = ⁽(yes) then set (x1) to 1 since (obvious))
             otherwise by (LAMBDA it = it)₎
           then return since (obvious)",
        WRONG_STATE,
    );
}

#[test]
fn a_machine_is_used_once() {
    // `set` is written, then forgotten.
    refuses(
        1,
        "⁽LET lost BE ((machine) then set (x1) to 1 since (obvious)) IN
           ((machine) then return since (obvious))",
        "`ONCE`",
    );
    // A block's body can't go back to the machine from before it.
    refuses(
        1,
        "⁽(machine) then block up to (returned) (LAMBDA done = ⁽LAMBDA inside =
           ⁽(machine) then return since (obvious))",
        "`ONCE`",
    );
}

#[test]
fn a_program_that_never_returns_is_one() {
    assert_eq!(
        body(
            0,
            "⁽(machine) then repeat up to (returned) (LAMBDA again = ⁽LAMBDA inside =
               ⁽(inside) then go to (again) leaving (returned))"
        ),
        "Lf_1:\n  b Lf_1\n"
    );
}

#[test]
fn only_the_machine_is_trusted() {
    let source = program(1, "⁽(machine) then return since (obvious)");
    // A made up proof would let any instruction through.
    let forged = format!("{source}SERVER forged : Natural,\n");
    let message = written_on(&forged, MACHINE, Platform::MacOs).unwrap_err();
    assert!(message.contains("can't use what is `SERVER`"), "{message}");
    // So would a machine with other types.
    let changed = MACHINE.replace("number <= 65535", "number <= 99999");
    assert_ne!(changed, MACHINE);
    let message = written_on(&source, &changed, Platform::MacOs).unwrap_err();
    assert!(message.contains("can't use what is `SERVER`"), "{message}");
    // Another file can't write an instruction of its own.
    let message = written_on(
        &program(0, "⁽(machine) writing \"brk #0\" [] into (returned)"),
        MACHINE,
        Platform::MacOs,
    )
    .unwrap_err();
    assert!(message.contains("PUBLIC"), "{message}");
}

/// The examples, called from C, against C's own answers.
const CALLS: &str = r#"
#include <stdint.h>
#include <stdio.h>
typedef uint64_t word;
word sum_below(word);
word larger(word, word);
word sum_of_squares(word, word);
word greatest_common_divisor(word, word);
static word gcd(word a, word b) { while (b) { word r = a % b; a = b; b = r; } return a; }
static int wrong = 0;
static void check(const char *name, word a, word b, word found, word expected) {
  if (found == expected) return;
  printf("%s(%llu, %llu) is %llu, not %llu\n", name, (unsigned long long)a,
    (unsigned long long)b, (unsigned long long)found, (unsigned long long)expected);
  wrong = 1;
}
int main(void) {
  word values[] = {0, 1, 2, 12, 18, 1000, 1ull << 32, 1ull << 63, ~0ull};
  int count = sizeof values / sizeof *values;
  for (word n = 0; n < 1000; n++) check("sum_below", n, 0, sum_below(n), n ? n * (n - 1) / 2 : 0);
  for (int i = 0; i < count; i++) for (int j = 0; j < count; j++) {
    word a = values[i], b = values[j];
    check("larger", a, b, larger(a, b), a > b ? a : b);
    check("sum_of_squares", a, b, sum_of_squares(a, b), a * a + b * b);
    check("greatest_common_divisor", a, b, greatest_common_divisor(a, b), gcd(a, b));
  }
  return wrong;
}
"#;

/// Only an AArch64 computer runs what this writes; CI has one, a Mac.
#[test]
#[cfg_attr(
    not(all(target_arch = "aarch64", any(target_os = "macos", target_os = "linux"))),
    ignore = "needs an AArch64 computer"
)]
fn the_examples_answer_as_c_does() {
    let platform = if cfg!(target_os = "macos") {
        Platform::MacOs
    } else {
        Platform::Linux
    };
    let functions =
        written_on(ARITHMETIC, MACHINE, platform).unwrap_or_else(|error| panic!("{error}"));
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let [assembly, calls, program] =
        ["arithmetic.s", "calls.c", "calls"].map(|name| folder.join(name));
    fs::write(&assembly, file(&functions, platform)).expect("write the assembly");
    fs::write(&calls, CALLS).expect("write the C");
    let compiled = Command::new("cc")
        .args([&calls, &assembly])
        .arg("-o")
        .arg(&program)
        .output()
        .expect("run cc");
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let ran = Command::new(&program).output().expect("run the program");
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stdout)
    );
}
