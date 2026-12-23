//! Machine programs: which the checker refuses, what the rest are written
//! as, and, on an AArch64 computer, what running them answers.

use anyx_core::files::{self, Files};
use anyx_core_assemble::{Function, MACHINE, Platform, assemble, file};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

const STRUCTURED: &str = include_str!("../../../core/machine/structured.anyx");
const MATCHING: &str = include_str!("../../../core/machine/examples/matching.anyx");
const HELLO: &str = include_str!("../../../core/machine/examples/hello.anyx");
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
const WRONG_STATE: &str = "this is `Machine in ((registers (word) (";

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

/// `steps` with `x0` ready to write to standard output, then a return.
fn writing(steps: &str) -> String {
    format!(
        "⁽(machine) then set (x0) to 1 since (obvious)₎ {steps}
           then write x2 bytes from x1 to file x0 since (obvious)₎
           then return since (obvious)"
    )
}

#[test]
fn only_bytes_that_are_there_are_written() {
    let hello = "then point (x1) at \"Hello, world!\\n\" since (obvious)₎";
    body(
        0,
        &writing(&format!("{hello} then set (x2) to 14 since (obvious)₎")),
    );
    // One byte too many would show whatever comes after the text.
    refuses(
        0,
        &writing(&format!("{hello} then set (x2) to 15 since (obvious)₎")),
        FALSE_PROOF,
    );
    // Nor can the count be unknown, or the address any word.
    refuses(
        0,
        &writing(&format!(
            "{hello} then set (x2) to 14 since (obvious)₎
             then forget which word is in (x2) since (obvious)₎"
        )),
        FALSE_PROOF,
    );
    refuses(
        0,
        &writing("then set (x1) to 4096 since (obvious)₎ then set (x2) to 1 since (obvious)₎"),
        FALSE_PROOF,
    );
    // An address isn't a word to calculate with.
    refuses(
        0,
        &writing(&format!(
            "{hello} then set (x2) to 14 since (obvious)₎
             then add 1 to (x1) since (obvious)₎"
        )),
        FALSE_PROOF,
    );
}

#[test]
fn a_text_is_counted_and_written_in_bytes() {
    // Two characters of three bytes each, a quote and a backslash.
    let steps = |count| {
        writing(&format!(
            "then point (x1) at \"你好\\\"\\\\\" since (obvious)₎ then set (x2) to {count} since (obvious)₎"
        ))
    };
    let written = body(0, &steps(8));
    assert!(
        written.contains(r#".ascii "\344\275\240\345\245\275\"\\""#),
        "{written}"
    );
    refuses(0, &steps(9), FALSE_PROOF);
}

#[test]
fn a_known_number_is_forgotten_before_a_loop() {
    // `x1` holds the number 0 at first, and another the next time around.
    refuses(
        1,
        "⁽(machine) then set (x1) to 0 since (obvious)₎
           then while (LAMBDA done = ⁽LAMBDA before =
             ⁽(before) then go to (done) if (x1) (equals) (x0) since (obvious))
           do (LAMBDA inside = ⁽(inside) then add 1 to (x1) since (obvious))₎
           then return since (obvious)",
        "(the number 0)",
    );
}

/// The matching example with one part changed, which must be refused.
#[track_caller]
fn refuses_matching(from: &str, to: &str, expected: &str) {
    assert_eq!(MATCHING.matches(from).count(), 1, "{from}");
    match written_on(&MATCHING.replace(from, to), MACHINE, Platform::MacOs) {
        Ok(functions) => panic!("accepted:\n{}", file(&functions, Platform::MacOs)),
        Err(message) => assert!(message.contains(expected), "{message}"),
    }
}

#[test]
fn a_match_leaves_a_comparison_for_each_kind_but_the_last() {
    let functions =
        written_on(MATCHING, MACHINE, Platform::MacOs).unwrap_or_else(|error| panic!("{error}"));
    let area = &functions[0].assembly;
    let (_, matched) = area.split_once("Larea_1:\n").expect("the match");
    assert_eq!(
        matched,
        "  cmp x0, #0
  b.ne Larea_5
  mul x0, x1, x1
  ret
Larea_5:
  mul x0, x1, x2
  ret
Larea_4:
"
    );
}

#[test]
fn an_arm_reads_only_what_its_kind_holds() {
    // A square has no second side.
    refuses_matching(
        "(product) of (x1) and (x1) into (x0)",
        "(product) of (x1) and (x2) into (x0)",
        FALSE_PROOF,
    );
}

#[test]
fn a_match_has_an_arm_for_each_kind() {
    refuses_matching(
        "      WHEN rectangle THEN ⁽LAMBDA it =
        ⁽(it) then put the (product) of (x1) and (x2) into (x0) since (obvious)₎
          then return since (obvious),
",
        "",
        "rectangle",
    );
    // Nor can a kind be left out of those compared.
    refuses_matching(
        "then match (shapes)",
        "then match ([square] : List of (Shape))",
        FALSE_PROOF,
    );
    // Two kinds of one number couldn't be told apart.
    refuses_matching(
        "WHEN rectangle THEN 1,",
        "WHEN rectangle THEN 0,",
        FALSE_PROOF,
    );
}

#[test]
fn a_tag_tells_the_truth() {
    // `x0` holds 0 there, which says it is a square.
    refuses_matching(
        "then become (a shape) since (it is case 0 of",
        "then become (a shape) since (it is case 1 of",
        "is expected",
    );
    // A state whose tag holds another number than its own is no case.
    refuses_matching(
        "WHEN square THEN
    ((called with 3 words) with (the number 0)",
        "WHEN square THEN
    ((called with 3 words) with (the number 1)",
        FALSE_PROOF,
    );
}

#[test]
fn what_is_one_of_several_states_is_matched_first() {
    refuses_matching(
        "⁽(here) then choose a move₎",
        "⁽(here) then choose a move₎ then set (x4) to 1 since (obvious)₎",
        FALSE_PROOF,
    );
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

const MATCHING_CALLS: &str = r#"
#include <stdint.h>
#include <stdio.h>
typedef uint64_t word;
word area(word, word, word);
word collatz_steps(word);
static word steps(word n) {
  word count = 0;
  for (; n > 1; count++) n = n % 2 ? 3 * n + 1 : n / 2;
  return count;
}
int main(void) {
  for (word n = 0; n < 10000; n++)
    if (collatz_steps(n) != steps(n)) { printf("collatz_steps(%d)\n", (int)n); return 1; }
  if (area(0, 5, 9) != 25 || area(1, 5, 9) != 45 || area(2, 5, 9) != 0) {
    printf("area\n");
    return 1;
  }
  return 0;
}
"#;

/// Compile `source`, and `calls` in C if it needs a caller, and run it.
fn run(name: &str, source: &str, calls: Option<&str>) -> Output {
    let platform = if cfg!(target_os = "macos") {
        Platform::MacOs
    } else {
        Platform::Linux
    };
    let functions = written_on(source, MACHINE, platform).unwrap_or_else(|error| panic!("{error}"));
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let assembly = folder.join(format!("{name}.s"));
    fs::write(&assembly, file(&functions, platform)).expect("write the assembly");
    let program = folder.join(name);
    let mut compiler = Command::new("cc");
    compiler.arg(&assembly).arg("-o").arg(&program);
    if let Some(calls) = calls {
        let path = folder.join(format!("{name}.c"));
        fs::write(&path, calls).expect("write the C");
        compiler.arg(path);
    }
    let compiled = compiler.output().expect("run cc");
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    Command::new(&program).output().expect("run the program")
}

/// Only an AArch64 computer runs what this writes; CI has one, a Mac.
#[test]
#[cfg_attr(
    not(all(target_arch = "aarch64", any(target_os = "macos", target_os = "linux"))),
    ignore = "needs an AArch64 computer"
)]
fn the_examples_answer_as_c_does() {
    for (name, source, calls) in [
        ("arithmetic", ARITHMETIC, CALLS),
        ("matching", MATCHING, MATCHING_CALLS),
    ] {
        let ran = run(name, source, Some(calls));
        assert!(
            ran.status.success(),
            "{}",
            String::from_utf8_lossy(&ran.stdout)
        );
    }
}

#[test]
#[cfg_attr(
    not(all(target_arch = "aarch64", any(target_os = "macos", target_os = "linux"))),
    ignore = "needs an AArch64 computer"
)]
fn hello_world_says_so() {
    let ran = run("hello", HELLO, None);
    assert_eq!(String::from_utf8_lossy(&ran.stdout), "Hello, world!\n");
    assert_eq!(ran.status.code(), Some(0));
}
