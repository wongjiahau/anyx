//! Writes the machine programs of a core file as AArch64 assembly.
//!
//! There is little to do. `core/machine/aarch64.anyx` gives each instruction
//! its type and its text, and the checker has checked the program against
//! those types. Normalizing it runs every function it is built from, such as
//! `_ then while _ do _`, and leaves only what the machine does itself:
//! an instruction, a block, a repeat, and what each platform spells its own
//! way, a text's address and a call of the operating system. This crate
//! walks them in order and names the labels.

use anyx_core::{
    files::{Checked, Files},
    kernel::{self, Declaration, Quantity, Term},
    parser,
};
use std::fmt::Write;

/// The machine: what each instruction is written as, and its type.
pub const MACHINE: &str = include_str!("../../../core/machine/aarch64.anyx");

const WRITING: &str = "_ writing _ _ into _";
const BLOCK: &str = "_ then block up to _ _";
const REPEAT: &str = "_ then repeat up to _ _";
const TAKEN: &str = "_ taken to be in _";
const POINT: &str = "_ then point _ at _ since _";
const WRITE: &str = "_ then write x2 bytes from x1 to file x0 since _";
const FUNCTION: &str = "Function of _ words";
/// How many arguments the C calling convention passes in registers.
const ARGUMENTS: u128 = 8;

/// Whose assembler the text is for. The instructions are the same; how
/// symbols and local labels are spelled isn't.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    MacOs,
    Linux,
}

/// A program as assembly, and how C calls it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Function {
    /// `sum_below` for `sum below`.
    pub symbol: String,
    /// How many words it takes.
    pub arguments: u128,
    pub assembly: String,
}

/// Every program of `files` that is a `Function of (count) words`.
pub fn assemble(
    files: &Files,
    checked: &Checked,
    platform: Platform,
) -> Result<Vec<Function>, String> {
    trust(files)?;
    let mut functions: Vec<Function> = Vec::new();
    for declaration in &checked.document.declarations {
        let Declaration::Function { signature, .. } = declaration else {
            continue;
        };
        if !signature.parameter_types.is_empty() {
            continue;
        }
        let Some(arguments) = arguments(checked, &signature.result)? else {
            continue;
        };
        let name = &signature.name;
        let symbol = symbol(name)?;
        if functions.iter().any(|function| function.symbol == symbol) {
            return Err(format!(
                "two programs would both be named `{symbol}` in C, one of them `{name}`"
            ));
        }
        let program = checked
            .checker
            .normalize(&global(name, kernel_function()))
            .map_err(|error| format!("`{name}`: {error}"))?;
        let mut writer = Writer {
            symbol: &symbol,
            platform,
            labels: 0,
            text: String::new(),
            unreachable: false,
            data: Vec::new(),
        };
        writer
            .program(&program, &mut Vec::new())
            .map_err(|error| format!("`{name}`: {error}"))?;
        let underscore = match platform {
            Platform::MacOs => "_",
            Platform::Linux => "",
        };
        let mut assembly = format!(".globl {underscore}{symbol}\n.p2align 2\n");
        if platform == Platform::Linux {
            let _ = writeln!(assembly, ".type {symbol}, %function");
        }
        let _ = write!(
            assembly,
            "{underscore}{symbol}:\n{}{}",
            writer.text,
            writer.data()
        );
        functions.push(Function {
            symbol,
            arguments,
            assembly,
        });
    }
    Ok(functions)
}

/// A whole assembly file of `functions`.
pub fn file(functions: &[Function], platform: Platform) -> String {
    let mut text = ".text\n".to_owned();
    for function in functions {
        text.push('\n');
        text.push_str(&function.assembly);
    }
    if platform == Platform::Linux {
        // Without it the linker makes the stack executable.
        text.push_str("\n.section .note.GNU-stack,\"\",%progbits\n");
    }
    text
}

/// Refuse a file that takes anything on trust beside [`MACHINE`]: another
/// machine with other types, or something else `SERVER`, such as a proof
/// of something false, which an instruction would then ask nothing of.
fn trust(files: &Files) -> Result<(), String> {
    let mut found = false;
    for (index, source) in files.sources.iter().enumerate() {
        if source.text == MACHINE {
            found = true;
            continue;
        }
        for declaration in &source.syntax.declaration {
            let span = match declaration {
                parser::Declaration::ServedDefinition(served) => served.span,
                parser::Declaration::ServerData(data) => data.span,
                _ => continue,
            };
            return Err(files
                .render(
                    index,
                    span,
                    "a machine program can't use what is `SERVER`, as nothing serves it: only `core/machine/aarch64.anyx` says what the machine does",
                )
                .message);
        }
    }
    if found {
        Ok(())
    } else {
        Err("no file it uses is this version's `core/machine/aarch64.anyx`, so there is no machine to write a program for".to_owned())
    }
}

/// How many words a program of type `result` takes, if it is a function
/// that C can call.
fn arguments(checked: &Checked, result: &Term) -> Result<Option<u128>, String> {
    let normalize = |term: &Term| {
        checked
            .checker
            .normalize(term)
            .map_err(|error| error.to_string())
    };
    let result = normalize(result)?;
    // Anything else is no program, so it needn't be compared with each.
    if !matches!(
        result,
        Term::FunctionType {
            quantity: Quantity::Once,
            ..
        }
    ) {
        return Ok(None);
    }
    for count in 0..=ARGUMENTS {
        let function = Term::Apply {
            function: Box::new(global(FUNCTION, kernel_function())),
            arguments: vec![Term::Natural(count)],
        };
        if normalize(&function)? == result {
            return Ok(Some(count));
        }
    }
    Ok(None)
}

fn kernel_function() -> anyx_core::lowering::GlobalKind {
    anyx_core::lowering::GlobalKind::Function
}

fn global(name: &str, kind: anyx_core::lowering::GlobalKind) -> Term {
    Term::Global(kernel::Global {
        name: name.to_owned(),
        kind,
    })
}

/// `sum_below` for `sum below`.
fn symbol(name: &str) -> Result<String, String> {
    let symbol = name.replace(' ', "_");
    let plain = symbol
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || character == '_')
        && !symbol.starts_with(|character: char| character.is_ascii_digit());
    if plain {
        Ok(symbol)
    } else {
        Err(format!(
            "`{name}` can't be called from C: name it with letters, digits and spaces only, starting with a letter"
        ))
    }
}

/// What a local of a normalized program stands for.
#[derive(Clone, Copy)]
enum Local {
    /// The machine, stopped where the text ends. It is used once, so what
    /// comes after it is written once, and after all that came before.
    Machine,
    Label(usize),
}

struct Writer<'a> {
    symbol: &'a str,
    platform: Platform,
    labels: usize,
    text: String,
    /// Whether what comes next can't be reached: it follows a return or a
    /// jump, with no label since. It is left out.
    unreachable: bool,
    /// The texts it points at.
    data: Vec<String>,
}

/// A step of a program, waiting for the machine it takes to be written.
enum Step<'a> {
    Instruction {
        text: &'a str,
        operands: &'a Term,
    },
    Block(&'a Term),
    Repeat(&'a Term),
    Point {
        register: &'a str,
        text: &'a str,
    },
    Write,
    /// Nothing to do: only the machine's type changes.
    Taken,
}

impl Writer<'_> {
    /// `LAMBDA machine = ...`.
    fn program(&mut self, program: &Term, locals: &mut Vec<Local>) -> Result<(), String> {
        let Term::Function { body } = program else {
            return Err(unevaluated(program));
        };
        locals.push(Local::Machine);
        let written = self.steps(body, locals);
        locals.pop();
        written
    }

    /// The steps up to `machine`: each holds the one before it, so they are
    /// found last to first.
    fn steps(&mut self, machine: &Term, locals: &mut Vec<Local>) -> Result<(), String> {
        let mut steps = Vec::new();
        let mut machine = machine;
        loop {
            if let Term::Local(index) = machine
                && let Some(Local::Machine) = local(locals, index.0)
            {
                break;
            }
            let (name, arguments) = call(machine).ok_or_else(|| unevaluated(machine))?;
            // Each takes the state before, which it works out, then the
            // machine in it.
            let (before, step) = match (name, arguments) {
                (WRITING, [_, before, Term::Text(text), operands, _]) => {
                    (before, Step::Instruction { text, operands })
                }
                (BLOCK, [_, before, _, body]) => (before, Step::Block(body)),
                (REPEAT, [_, before, _, body]) => (before, Step::Repeat(body)),
                (POINT, [_, before, Term::Global(register), Term::Text(text), _]) => (
                    before,
                    Step::Point {
                        register: &register.name,
                        text,
                    },
                ),
                (WRITE, [_, before, _]) => (before, Step::Write),
                (TAKEN, [_, before, _]) => (before, Step::Taken),
                _ => return Err(unevaluated(machine)),
            };
            steps.push(step);
            machine = before;
        }
        for step in steps.into_iter().rev() {
            match step {
                Step::Instruction { text, operands } => self.instruction(text, operands, locals)?,
                Step::Point { register, text } => self.point(register, text),
                Step::Write if self.unreachable => {}
                Step::Write => {
                    // The call's number goes where each system looks for it.
                    let call = match self.platform {
                        Platform::MacOs => "  mov x16, #4\n  svc #0x80\n",
                        Platform::Linux => "  mov x8, #64\n  svc #0\n",
                    };
                    self.text.push_str(call);
                }
                Step::Taken => {}
                Step::Block(body) => {
                    let label = self.label();
                    self.labelled(body, label, locals)?;
                    self.place(label);
                }
                Step::Repeat(body) => {
                    let label = self.label();
                    self.place(label);
                    self.labelled(body, label, locals)?;
                }
            }
        }
        Ok(())
    }

    /// `LAMBDA label = LAMBDA machine = ...`.
    fn labelled(
        &mut self,
        body: &Term,
        label: usize,
        locals: &mut Vec<Local>,
    ) -> Result<(), String> {
        let Term::Function { body } = body else {
            return Err(unevaluated(body));
        };
        locals.push(Local::Label(label));
        let written = self.program(body, locals);
        locals.pop();
        written
    }

    /// One line: `text`, with each `_` filled by the next operand.
    fn instruction(&mut self, text: &str, operands: &Term, locals: &[Local]) -> Result<(), String> {
        let operands = kernel::list_items(operands).ok_or_else(|| unevaluated(operands))?;
        let mut parts = text.split('_');
        let mut line = parts.next().unwrap_or_default().to_owned();
        let mut operands = operands.into_iter();
        for part in parts {
            let operand = operands
                .next()
                .ok_or_else(|| format!("`{text}` has more slots than operands"))?;
            line.push_str(&self.operand(operand, locals)?);
            line.push_str(part);
        }
        if operands.next().is_some() {
            return Err(format!("`{text}` has fewer slots than operands"));
        }
        if !self.unreachable {
            let _ = writeln!(self.text, "  {line}");
        }
        self.unreachable |= matches!(text, "ret" | "b _");
        Ok(())
    }

    fn operand(&self, operand: &Term, locals: &[Local]) -> Result<String, String> {
        match call(operand) {
            Some(("register _", [Term::Global(register)])) => Ok(register.name.clone()),
            Some(("number _", [Term::Natural(number)])) => Ok(format!("#{number}")),
            Some(("place _ _", [_, Term::Local(index)])) => match local(locals, index.0) {
                Some(Local::Label(label)) => Ok(self.label_text(label)),
                _ => Err(unevaluated(operand)),
            },
            _ => Err(unevaluated(operand)),
        }
    }

    /// The address of `text`, in two parts: its page, then where in it.
    fn point(&mut self, register: &str, text: &str) {
        if self.unreachable {
            return;
        }
        self.data.push(text.to_owned());
        let name = self.data_name(self.data.len());
        let _ = match self.platform {
            Platform::MacOs => writeln!(
                self.text,
                "  adrp {register}, {name}@PAGE\n  add {register}, {register}, {name}@PAGEOFF"
            ),
            Platform::Linux => writeln!(
                self.text,
                "  adrp {register}, {name}\n  add {register}, {register}, :lo12:{name}"
            ),
        };
    }

    fn data_name(&self, number: usize) -> String {
        let local = match self.platform {
            Platform::MacOs => "l_",
            Platform::Linux => ".L",
        };
        format!("{local}{}_text_{number}", self.symbol)
    }

    /// The texts, in the part of the program that can't be written to.
    fn data(&self) -> String {
        if self.data.is_empty() {
            return String::new();
        }
        let mut written = match self.platform {
            Platform::MacOs => "\n.section __TEXT,__const\n",
            Platform::Linux => "\n.section .rodata\n",
        }
        .to_owned();
        for (index, text) in self.data.iter().enumerate() {
            let _ = write!(written, "{}:\n  .ascii \"", self.data_name(index + 1));
            for byte in text.bytes() {
                let _ = match byte {
                    b'"' | b'\\' => write!(written, "\\{}", char::from(byte)),
                    b' '..=b'~' => write!(written, "{}", char::from(byte)),
                    _ => write!(written, "\\{byte:03o}"),
                };
            }
            written.push_str("\"\n");
        }
        written.push_str(".text\n");
        written
    }

    fn label(&mut self) -> usize {
        self.labels += 1;
        self.labels
    }

    fn place(&mut self, label: usize) {
        self.unreachable = false;
        let label = self.label_text(label);
        let _ = writeln!(self.text, "{label}:");
    }

    /// A label only this file sees, as each platform spells one.
    fn label_text(&self, label: usize) -> String {
        let local = match self.platform {
            Platform::MacOs => "L",
            Platform::Linux => ".L",
        };
        format!("{local}{}_{label}", self.symbol)
    }
}

fn local(locals: &[Local], index: usize) -> Option<Local> {
    locals.iter().rev().nth(index).copied()
}

fn call(term: &Term) -> Option<(&str, &[Term])> {
    let Term::Apply {
        function,
        arguments,
    } = term
    else {
        return None;
    };
    match function.as_ref() {
        Term::Global(global) => Some((&global.name, arguments)),
        _ => None,
    }
}

/// What isn't an instruction, after everything that can be run is.
fn unevaluated(term: &Term) -> String {
    let name = call(term).map_or("a value it isn't given", |(name, _)| name);
    format!("it depends on `{name}`, which can't be worked out before it runs")
}
