//! anyx config: data and configuration files written in anyx. A schema is
//! an anyx core document whose `ROOT` names the type a config file holds;
//! the core checks the file as one value of it. See `README.md`.
//!
//! ```
//! let schema = anyx_config::Schema::single(
//!     "server.anyx",
//!     "ROOT Server, Server : Type = ⁽RECORD {listens on (port : Natural)},",
//! )
//! .unwrap();
//! assert!(schema.check("listens on 8080").is_empty());
//! assert!(schema.check("{ listens on 8080 }").is_empty());
//! assert_eq!(schema.check("listens on -1").len(), 1);
//! ```

mod written;

pub use written::{Place, Written};

use std::cell::OnceCell;
use std::collections::HashMap;
use std::fmt::Display;

use anyx::{NodeKind, Span};
use anyx_core::{
    files::{self, Checked, Files},
    kernel::{CheckingError, StatedProblem, Term, TypeChecker},
    lowering::GlobalKind,
    parser,
};

/// One thing wrong with a config file: where, and what, in one line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub span: Span,
    pub message: String,
}

impl Problem {
    fn new(span: Span, message: impl Into<String>) -> Self {
        Problem {
            span,
            message: message.into(),
        }
    }

    /// `path:line:column: message`.
    pub fn render(&self, path: &str, source: &str) -> String {
        let at = anyx::line_column(source, self.span.start);
        format!("{path}:{at}: {}", self.message)
    }
}

/// A checked schema and the type its `ROOT` names.
pub struct Schema {
    files: Files,
    checked: Checked,
    root: Term,
    /// Whether `ROOT` is a record type, so a file may write its entries
    /// without the braces around them.
    record_root: bool,
    /// The schema as the generator reads it, for the JSON its generated
    /// types read; made when first needed.
    generated: OnceCell<Result<anyx_core_generate::Schema, String>>,
}

impl Schema {
    /// Loads the schema at `path`, and the files it uses, with `read`, then
    /// checks it. Errors are `path:line:column: why`.
    pub fn load<E: Display>(
        path: &str,
        read: impl FnMut(&str) -> Result<String, E>,
    ) -> Result<Schema, String> {
        Schema::new(
            files::load(path, read).map_err(|error| error.message)?,
            path,
        )
    }

    /// The schema `text`, known as `path`, using no other file.
    pub fn single(path: &str, text: &str) -> Result<Schema, String> {
        Schema::new(
            files::single(path, text).map_err(|error| error.message)?,
            path,
        )
    }

    fn new(files: Files, path: &str) -> Result<Schema, String> {
        let checked = files.check().map_err(|error| error.message)?;
        let Some(root) = &checked.lowered.root else {
            return Err(format!(
                "{path}: no `ROOT` says what a config file holds, as `ROOT Score`"
            ));
        };
        let root = Term::try_from(root).map_err(|error| format!("{path}: `ROOT`: {error}"))?;
        checked
            .checker
            .check_type(&root)
            .map_err(|error| format!("{path}: `ROOT`: {error}"))?;
        let record_root = matches!(checked.checker.normalize(&root), Ok(Term::RecordType(_)));
        Ok(Schema {
            files,
            checked,
            root,
            record_root,
            generated: OnceCell::new(),
        })
    }

    /// Everything wrong with `source` as a config file of this schema.
    pub fn check(&self, source: &str) -> Vec<Problem> {
        match self.value(source) {
            Ok(_) => Vec::new(),
            Err(problems) => problems,
        }
    }

    /// `source` as a value of the `ROOT` type in Rust, as the module
    /// `anyx-core-generate SCHEMA --rust-config` generates declares it: each
    /// field and each list's item is [`Written`], so it says where it is.
    pub fn read<T: serde::de::DeserializeOwned>(&self, source: &str) -> Result<T, Vec<Problem>> {
        let checker = &self.checked.checker;
        checker.for_one_value(|| self.read_checked(source))
    }

    fn read_checked<T: serde::de::DeserializeOwned>(
        &self,
        source: &str,
    ) -> Result<T, Vec<Problem>> {
        let whole = |message: String| vec![Problem::new(Span::new(0, source.len()), message)];
        let checked = self.checked_value(source)?;
        let generated = self.generated().map_err(whole)?;
        let contents = text_contents(source);
        let json = generated
            .json_with_places(
                &checked.normal,
                &checked.written,
                generated.root.as_ref(),
                &self.checked.checker,
                &|span| {
                    let content = contents.get(&span).copied().unwrap_or(span);
                    serde_json::json!(Place {
                        whole: span,
                        content
                    })
                },
            )
            .map_err(whole)?;
        serde_json::from_value(json).map_err(|error| {
            whole(format!(
                "the file fits the schema, but not the Rust types: generate them again ({error})"
            ))
        })
    }

    /// `source` as plain JSON: a constructor is an object with its name under
    /// `kind`, a record its fields alone, and a field that is only checked,
    /// such as a constraint, is left out.
    pub fn json(&self, source: &str) -> Result<serde_json::Value, Vec<Problem>> {
        let value = self.value(source)?;
        let whole = |message: String| vec![Problem::new(Span::new(0, source.len()), message)];
        let generated = self.generated().map_err(whole)?;
        generated
            .json(&value, generated.root.as_ref())
            .map_err(whole)
    }

    fn generated(&self) -> Result<&anyx_core_generate::Schema, String> {
        self.generated
            .get_or_init(|| {
                anyx_core_generate::from_files(&self.files).map_err(|error| error.message)
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    /// `source` as a checked value of the `ROOT` type, normalized, so with
    /// every default filled in.
    pub fn value(&self, source: &str) -> Result<Term, Vec<Problem>> {
        let checker = &self.checked.checker;
        checker.for_one_value(|| self.checked_value(source).map(|checked| checked.normal))
    }

    fn checked_value(&self, source: &str) -> Result<CheckedValue, Vec<Problem>> {
        let parsed = parser::support::parse(source, |nodes| {
            // A record's entries, one after another, are the record, as
            // `title "Demo", parts [ … ]` is `{ title "Demo", parts [ … ] }`.
            let braced = matches!(nodes, [node] if matches!(node.kind, NodeKind::Braces(_)));
            let mut items = parser::support::document(nodes);
            if self.record_root && !braced {
                let entries = items.zero_or_more(parser::decode_entry);
                items.finish()?;
                return Ok(parser::Expression::RecordValue(parser::support::Spanned {
                    value: entries,
                    span: parser::support::document_span(nodes),
                }));
            }
            let expression = items.one(parser::decode_expression, "a value")?;
            items.finish()?;
            Ok(expression)
        });
        if !parsed.syntax_errors.is_empty() {
            return Err(parsed
                .syntax_errors
                .into_iter()
                .map(|error| Problem::new(error.span, error.message))
                .collect());
        }
        let expression = parsed
            .document
            .map_err(|error| vec![Problem::new(error.span, error.message())])?;
        let span = expression.span();
        let one = |message: String| vec![Problem::new(span, message)];
        let lowered = self
            .files
            .lower_value(&expression)
            .map_err(|error| vec![Problem::new(error.span, error.message)])?;
        let term = Term::try_from(&lowered).map_err(|error| one(error.to_string()))?;
        let checker = &self.checked.checker;
        checker.check(&term, &self.root).map_err(|error| {
            // Where the part the error is in is written, if inside one.
            let at = error.span().unwrap_or(span);
            match error.unlocated() {
                // A constraint's problems, one message each, each where the
                // file writes the literal it names, if just one place does.
                CheckingError::DefaultDoesNotHold(problems) => problems
                    .iter()
                    .map(|problem| {
                        Problem::new(named_place(&term, problem).unwrap_or(at), &problem.message)
                    })
                    .collect(),
                error => vec![Problem::new(at, error.to_string())],
            }
        })?;
        if let Err(what) = values_only(&term, checker) {
            return Err(one(format!(
                "a config file holds values only, constructors and literals, so it can't use {what}"
            )));
        }
        let normal = checker
            .normalize(&term)
            .map_err(|error| one(error.to_string()))?;
        Ok(CheckedValue {
            written: term,
            normal,
        })
    }
}

/// A config file's value, checked.
struct CheckedValue {
    /// As written, each part [`Term::Located`].
    written: Term,
    /// Normalized, so with every default filled in.
    normal: Term,
}

/// What is inside the quotes of each text `source` writes, by where the
/// whole text is.
fn text_contents(source: &str) -> HashMap<Span, Span> {
    fn collect(nodes: &[anyx::Node], contents: &mut HashMap<Span, Span>) {
        for node in nodes {
            match &node.kind {
                NodeKind::String(literal) => {
                    contents.insert(node.span, literal.content);
                }
                NodeKind::Call(call) => collect(&call.arguments, contents),
                NodeKind::Parens(nodes) | NodeKind::Brackets(nodes) | NodeKind::Braces(nodes) => {
                    collect(nodes, contents);
                }
                _ => {}
            }
        }
    }
    let mut contents = HashMap::new();
    collect(&anyx::parse(source).syntax.nodes(), &mut contents);
    contents
}

/// Where `value` writes a literal `problem` names, when that is one place:
/// of the problem's literals, only one is written in the file, and once.
/// Otherwise the problem has no one place to point at.
fn named_place(value: &Term, problem: &StatedProblem) -> Option<Span> {
    let mut places = Vec::new();
    for literal in &problem.literals {
        let mut found = Vec::new();
        literal_places(value, literal, &mut found);
        if let [place] = found.as_slice() {
            places.push(*place);
        }
    }
    match places.as_slice() {
        [place] => Some(*place),
        _ => None,
    }
}

/// Where `term` writes the literal whose written form is `literal`.
fn literal_places(term: &Term, literal: &str, places: &mut Vec<Span>) {
    match term {
        Term::Located { span, term } => match term.as_ref() {
            Term::Natural(_) | Term::Integer(_) | Term::Text(_)
                if anyx_core::kernel::written(term) == literal =>
            {
                places.push(*span)
            }
            term => literal_places(term, literal, places),
        },
        Term::Apply {
            function,
            arguments,
        } => {
            literal_places(function, literal, places);
            for argument in arguments {
                literal_places(argument, literal, places);
            }
        }
        Term::Overloaded { arguments, .. } | Term::List(arguments) => {
            for argument in arguments {
                literal_places(argument, literal, places);
            }
        }
        Term::Record { entries, .. } => {
            for value in entries.iter().flat_map(|entry| &entry.values) {
                literal_places(value, literal, places);
            }
        }
        _ => {}
    }
}

/// Whether `term`, checked, is built from constructors and literals only;
/// or else what else it uses.
fn values_only(term: &Term, checker: &TypeChecker) -> Result<(), String> {
    let all = |terms: &[Term]| terms.iter().try_for_each(|term| values_only(term, checker));
    match term {
        Term::Natural(_) | Term::Integer(_) | Term::Text(_) | Term::Implicit { .. } => Ok(()),
        Term::Global(global) => match global.kind {
            GlobalKind::Constructor => Ok(()),
            GlobalKind::Function => Err(format!("the function `{}`", global.name)),
            GlobalKind::Data => Err(format!("the type `{}`", global.name)),
        },
        Term::Apply {
            function,
            arguments,
        } => {
            values_only(function, checker)?;
            all(arguments)
        }
        Term::Overloaded {
            id,
            name,
            candidates,
            arguments,
        } => {
            let chosen = checker.overload_choice(*id);
            let constructor = candidates.iter().any(|candidate| {
                Some(&candidate.name) == chosen.as_ref()
                    && candidate.kind == GlobalKind::Constructor
            });
            if !constructor {
                return Err(format!("the function `{name}`"));
            }
            all(arguments)
        }
        Term::List(items) => all(items),
        Term::Record { entries, .. } => entries.iter().try_for_each(|entry| all(&entry.values)),
        Term::Located { term, .. } => values_only(term, checker),
        Term::Match { .. } => Err("`MATCH`".to_owned()),
        Term::Function { .. } => Err("a function".to_owned()),
        Term::Annotated { .. } => Err("`:`".to_owned()),
        _ => Err("a type".to_owned()),
    }
}
