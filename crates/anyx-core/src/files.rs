//! A document spread over several files, joined by `USE "relative path"`.
//!
//! Loading follows every `USE`, however deep, because checking a file
//! needs every definition its types mention. Naming doesn't: a file names
//! what it declares, what the files it uses itself declare `PUBLIC`, and
//! the prelude, which every file uses.

use crate::{
    kernel::{self, TypeChecker},
    lowering,
    macros::Macros,
    parser,
};
use anyx::{Span, line_column};
use std::{collections::HashMap, fmt};

/// The path the prelude is known by in errors.
pub const PRELUDE_PATH: &str = "prelude.anyx";

/// The prelude's source: `Boolean`, `Nothing`, `Never` and `Optional _`.
pub const PRELUDE: &str = include_str!("../prelude.anyx");

/// One file: where it was read from, its text, its syntax, and the files it
/// uses, by index.
pub struct Source {
    pub path: String,
    pub text: String,
    pub syntax: parser::Document,
    pub uses: Vec<usize>,
}

/// The files of a document: the prelude first, each file after the files
/// it uses, and the entry last.
pub struct Files {
    pub sources: Vec<Source>,
    /// Every file's macros. The sources hold their uses already expanded.
    macros: Macros,
}

/// A loaded document, lowered and checked.
pub struct Checked {
    pub lowered: lowering::Document,
    pub document: kernel::Document,
    pub checker: TypeChecker,
}

/// Why a document can't be loaded or checked, as `path:line:column: why`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

fn render(path: &str, text: &str, span: Span, message: impl fmt::Display) -> Error {
    Error {
        message: format!("{path}:{}: {message}", line_column(text, span.start)),
    }
}

/// Load `entry` and every file it uses, reading each once with `read`. Paths
/// in `USE` are relative to the file that writes them.
pub fn load<E: fmt::Display>(
    entry: &str,
    mut read: impl FnMut(&str) -> Result<String, E>,
) -> Result<Files, Error> {
    let mut loader = Loader {
        read: &mut read,
        sources: Vec::new(),
        loaded: HashMap::new(),
        visiting: Vec::new(),
    };
    loader.add(PRELUDE_PATH.to_owned(), PRELUDE.to_owned(), Vec::new())?;
    let entry = normalize(entry);
    let text = (loader.read)(&entry).map_err(|error| Error {
        message: format!("{entry}: {error}"),
    })?;
    loader.visit(entry, text)?;
    let mut sources = loader.sources;
    let macros = Macros::collect(sources.iter().map(|source| &source.syntax))
        .map_err(|error| macro_error(&sources, error))?;
    let expanded = sources
        .iter_mut()
        .enumerate()
        .try_for_each(|(index, source)| {
            macros.expand_document(index, &source.uses, &mut source.syntax)
        });
    expanded.map_err(|error| macro_error(&sources, error))?;
    Ok(Files { sources, macros })
}

fn macro_error(sources: &[Source], error: crate::macros::MacroError) -> Error {
    let source = &sources[error.file];
    render(&source.path, &source.text, error.span, error.message)
}

/// One file, `text`, known as `path`, using no other.
pub fn single(path: &str, text: &str) -> Result<Files, Error> {
    load(path, |wanted: &str| {
        if wanted == normalize(path) {
            Ok(text.to_owned())
        } else {
            Err(format!(
                "`{path}` is read on its own, so it can't `USE` a file"
            ))
        }
    })
}

struct Loader<'read, E> {
    read: &'read mut dyn FnMut(&str) -> Result<String, E>,
    sources: Vec<Source>,
    loaded: HashMap<String, usize>,
    visiting: Vec<String>,
}

impl<E: fmt::Display> Loader<'_, E> {
    fn add(&mut self, path: String, text: String, uses: Vec<usize>) -> Result<usize, Error> {
        let syntax = parse(&path, &text)?;
        self.sources.push(Source {
            path: path.clone(),
            text,
            syntax,
            uses,
        });
        let index = self.sources.len() - 1;
        self.loaded.insert(path, index);
        Ok(index)
    }

    /// Load `path` after the files it uses, and return its index.
    fn visit(&mut self, path: String, text: String) -> Result<usize, Error> {
        let syntax = parse(&path, &text)?;
        self.visiting.push(path.clone());
        // Every file uses the prelude.
        let mut uses = vec![0];
        for declaration in &syntax.declaration {
            let parser::Declaration::Use(using) = declaration else {
                continue;
            };
            let relative = &using.path.value.value;
            let at = |message: String| render(&path, &text, using.span, message);
            if relative.is_empty() || relative.starts_with('/') || relative.contains('\\') {
                return Err(at(format!(
                    "expected a path relative to this file in `USE`, found `{relative}`"
                )));
            }
            let parent = path.rfind('/').map_or("", |slash| &path[..=slash]);
            let target = normalize(&format!("{parent}{relative}"));
            if let Some(start) = self
                .visiting
                .iter()
                .position(|visiting| *visiting == target)
            {
                let mut cycle = self.visiting[start..].to_vec();
                cycle.push(target);
                return Err(at(format!(
                    "`USE \"{relative}\"` makes a cycle: {}",
                    cycle.join(" → ")
                )));
            }
            let used = match self.loaded.get(&target) {
                Some(&index) => index,
                None => {
                    let read = (self.read)(&target)
                        .map_err(|error| at(format!("can't read `{target}`: {error}")))?;
                    self.visit(target, read)?
                }
            };
            if uses.contains(&used) {
                return Err(at(format!("`{relative}` is already used")));
            }
            uses.push(used);
        }
        self.visiting.pop();
        self.sources.push(Source {
            path: path.clone(),
            text,
            syntax,
            uses,
        });
        let index = self.sources.len() - 1;
        self.loaded.insert(path, index);
        Ok(index)
    }
}

fn parse(path: &str, text: &str) -> Result<parser::Document, Error> {
    let parsed = parser::parse_document(text);
    if let Some(error) = parsed.syntax_errors.first() {
        return Err(Error {
            message: error.render(text, path),
        });
    }
    parsed.document.map_err(|error| Error {
        message: error.render(text, path),
    })
}

/// `path` without `.` segments, and with each `..` taking off the segment
/// before it.
fn normalize(path: &str) -> String {
    let mut segments: Vec<&str> = Vec::new();
    for segment in path.split('/') {
        match segment {
            "." => {}
            // A leading `/` stays; a doubled one doesn't.
            "" if !segments.is_empty() => {}
            ".." if segments
                .last()
                .is_some_and(|last| !matches!(*last, ".." | "")) =>
            {
                segments.pop();
            }
            segment => segments.push(segment),
        }
    }
    segments.join("/")
}

impl Files {
    /// The file loading started from.
    pub fn entry(&self) -> &Source {
        self.sources.last().expect("the entry is loaded")
    }

    fn lowering_files(&self) -> Vec<lowering::File<'_>> {
        self.sources
            .iter()
            .map(|source| lowering::File {
                path: &source.path,
                document: &source.syntax,
                uses: &source.uses,
            })
            .collect()
    }

    /// `message` at `span` of the file at `index`.
    pub fn render(&self, index: usize, span: Span, message: impl fmt::Display) -> Error {
        let source = &self.sources[index];
        render(&source.path, &source.text, span, message)
    }

    /// Resolve every file's names, as one document.
    pub fn lower(&self) -> Result<lowering::Document, Error> {
        lowering::lower_files(&self.lowering_files())
            .map_err(|error| self.render(error.file, error.error.span, &error.error))
    }

    /// Resolve `expression` as the entry would.
    pub fn lower_expression(
        &self,
        expression: &parser::Expression,
    ) -> Result<lowering::Term, lowering::LoweringError> {
        let entry = self.sources.len() - 1;
        let mut expression = expression.clone();
        self.macros
            .expand_expression(entry, &self.sources[entry].uses, &mut expression)
            .map_err(|error| lowering::LoweringError {
                span: error.span,
                message: error.message,
            })?;
        lowering::lower_expression_in(&self.lowering_files(), &expression)
            .map_err(|error| error.error)
    }

    /// Lower and check every file.
    pub fn check(&self) -> Result<Checked, Error> {
        let lowered = self.lower()?;
        let entry = self.sources.len() - 1;
        let document = kernel::Document::try_from(&lowered)
            .map_err(|error| self.render(entry, self.entry().syntax.span, error))?;
        let documents: Vec<_> = self.sources.iter().map(|source| &source.syntax).collect();
        let checker = TypeChecker::default()
            .check_document(&document)
            .map_err(|error| {
                let (index, span) = error.locate(&documents);
                self.render(index, span, &error)
            })?;
        Ok(Checked {
            lowered,
            document,
            checker,
        })
    }
}
