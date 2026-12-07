//! Name resolution and lowering from the generated syntax tree.

use crate::{kernel, macros, parser};
use anyx::{NamePart, Span, StringLiteral};
use std::{
    collections::{HashMap, HashSet},
    fmt,
};

#[derive(Debug, PartialEq)]
pub struct Document {
    pub declarations: Vec<Declaration>,
    pub docs: Docs,
    /// The `CALLABLE` functions, by the kernel's name: those a client may
    /// call.
    pub callable: Vec<String>,
    /// The type `ROOT` names: what a config file checked against this
    /// document holds.
    pub root: Option<Term>,
}

/// What `#` docs say, for the generators to write into the code.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Docs {
    /// By the kernel's name: a type's, a constructor's or a function's.
    pub declarations: HashMap<String, String>,
    /// A record's fields' docs, by the record's name and each binder.
    pub fields: HashMap<(String, String), String>,
}

#[derive(Debug, PartialEq)]
pub enum Declaration {
    Data {
        signature: Signature,
        constructors: Vec<Signature>,
        /// Written as a `RECORD`: one constructor, whose parameters are the
        /// record's parameters followed by its fields' binders.
        record: bool,
    },
    Function {
        signature: Signature,
        body: Term,
    },
    /// A function without a body: whatever serves the schema implements it.
    Served {
        signature: Signature,
    },
    /// `SERVER DATA`: a type without constructors whose values the server
    /// holds as it chooses.
    ServerData {
        signature: Signature,
    },
    /// The default of one slot of a record field, checked as a function without
    /// parameters and called where a `{ }` value leaves the field out.
    Default {
        signature: Signature,
        body: Term,
    },
    /// Functions sharing the name `name`, such as `path of _`, each declared
    /// under its own name, `path of (Details)`. They must differ in a named
    /// type, so a call's arguments pick one.
    Overloads {
        name: String,
        members: Vec<String>,
    },
}

#[derive(Debug, PartialEq)]
pub struct Signature {
    pub name: String,
    pub parameters: Vec<Parameter>,
    pub result: Term,
}

#[derive(Debug, PartialEq)]
pub struct Parameter {
    pub binding: Binding,
    pub annotation: Box<Term>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BindingIdentifier(usize);

/// A call of an overloaded name. Unique across every document and
/// expression lowered in the process, so the checker can record which
/// overload each call picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct OverloadIdentifier(u64);

impl OverloadIdentifier {
    pub(crate) fn fresh() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        Self(NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }
}

#[derive(Debug, PartialEq)]
pub struct Binding {
    pub identifier: BindingIdentifier,
    /// Generated function parameters need no source name.
    pub name: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlobalKind {
    Data,
    Function,
    Constructor,
}

#[derive(Debug, PartialEq)]
pub enum Term {
    Type,
    Kind,
    Local(BindingIdentifier),
    Global {
        name: String,
        kind: GlobalKind,
    },
    FunctionType {
        parameter: Parameter,
        result: Box<Term>,
    },
    Function {
        parameter: Binding,
        body: Box<Term>,
    },
    Apply {
        function: Box<Term>,
        arguments: Vec<Term>,
    },
    Match {
        subject: Box<Term>,
        cases: Vec<Case>,
    },
    /// A call of an overloaded name: the checker picks the one candidate
    /// whose types the arguments' types, and then the expected type, match.
    Overloaded {
        id: OverloadIdentifier,
        name: String,
        candidates: Vec<(String, GlobalKind)>,
        arguments: Vec<Term>,
    },
    /// A config value's part, with where it is written, so a checking
    /// error inside it points there. Only [`lower_value`] makes it.
    Located {
        span: Span,
        term: Box<Term>,
    },
    List(Vec<Term>),
    /// `RECORD { ... }`: a record type, its fields in order, each slot
    /// binding a name the slots and defaults after it see.
    RecordType(Vec<RecordTypeField>),
    /// A `{ }` value as written; the checker finds the field each entry
    /// fills.
    Record {
        id: OverloadIdentifier,
        entries: Vec<RecordEntry<Term>>,
    },
    /// An argument the call doesn't write: the callee's `(| name : Type |)`,
    /// which the checker works out from a later argument's type.
    Implicit {
        id: OverloadIdentifier,
    },
    /// `(red : Colour)`: `term`, checked against `type`.
    Annotated {
        term: Box<Term>,
        r#type: Box<Term>,
    },
    /// `3`, a literal of the built-in `Natural`, or of `Integer` where one
    /// is expected.
    Natural(u128),
    /// `-3`, a literal of the built-in `Integer`.
    Integer(i128),
    /// `"src"`, a literal of the built-in `Text`.
    Text(String),
}

#[derive(Debug, PartialEq)]
pub struct Case {
    pub pattern: Pattern,
    pub result: Term,
}

#[derive(Debug, PartialEq)]
pub enum Pattern {
    Constructor {
        /// The name as written, `red`.
        name: String,
        /// The constructors it may be: its own name, or for an overloaded
        /// name each overload's. Only one is a constructor of the type
        /// matched, since one type's constructors have different names.
        candidates: Vec<String>,
        /// Where the checker records which candidate it found, when there
        /// are several.
        id: Option<OverloadIdentifier>,
        arguments: Vec<Pattern>,
    },
    Binding(Binding),
    /// `{ for (customer), (tier), ETC }`, in the record type's order.
    Record {
        id: OverloadIdentifier,
        entries: Vec<RecordEntry<Pattern>>,
        rest: bool,
    },
}

/// A field of `RECORD { ... }`: its name, `between _ and _`, or `_` for one
/// written as its value alone; a parameter for each slot; and each slot's
/// default.
#[derive(Debug, PartialEq)]
pub struct RecordTypeField {
    pub name: String,
    pub slots: Vec<Parameter>,
    pub default: Option<Vec<Term>>,
}

/// An entry of a `{ }` value or pattern: the field's name and what fills
/// each slot.
#[derive(Debug, PartialEq)]
pub struct RecordEntry<T> {
    pub name: String,
    pub values: Vec<T>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct LoweringError {
    pub span: Span,
    pub message: String,
}

impl fmt::Display for LoweringError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for LoweringError {}

/// Resolve a single file. All its declaration heads are visible throughout it.
/// A record's field, as a `{ }` value writes it.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordField {
    /// The field's name, with a `_` in each slot: `between _ and _`, or `_`
    /// for a field written as its value alone.
    pub name: String,
    /// The binder of each slot.
    pub binders: Vec<String>,
}

/// Each record `document` declares, by name, with its fields in order.
pub fn record_fields(document: &parser::Document) -> HashMap<String, Vec<RecordField>> {
    document
        .declaration
        .iter()
        .filter_map(|declaration| match declaration {
            parser::Declaration::Record(record) => Some((
                head_parts(record.declared.head()).0.text.into_owned(),
                record
                    .fields
                    .value
                    .iter()
                    .map(|field| {
                        let (name, slots, _) = field_parts(field);
                        RecordField {
                            name: name
                                .map_or_else(|| "_".to_owned(), |name| name.text.into_owned()),
                            binders: slots
                                .iter()
                                .map(|slot| slot.binder.clone().into_owned())
                                .collect(),
                        }
                    })
                    .collect(),
            )),
            _ => None,
        })
        .collect()
}

/// One file of a document spread over several, for [`lower_files`].
pub struct File<'source> {
    /// The path the file is known by, for errors.
    pub path: &'source str,
    pub document: &'source parser::Document,
    /// The files, by index, whose `PUBLIC` declarations this one names.
    pub uses: &'source [usize],
}

/// Why a document spread over several files can't be lowered, and in which.
#[derive(Debug, PartialEq)]
pub struct FileError {
    pub file: usize,
    pub error: LoweringError,
}

/// Resolve a single file on its own: every name it writes, it declares.
pub fn lower_document(document: &parser::Document) -> Result<Document, LoweringError> {
    lower_files(&[File {
        path: "",
        document,
        uses: &[],
    }])
    .map_err(|error| error.error)
}

/// Resolve several files as one document. Each file names what it
/// declares and what the files it uses declare `PUBLIC`.
pub fn lower_files(files: &[File]) -> Result<Document, FileError> {
    let mut resolver = Resolver::default();
    let lowered = resolver.lower_files(files);
    lowered.map_err(|error| FileError {
        file: resolver.file,
        error,
    })
}

impl<'source> Resolver<'source> {
    fn lower_files(&mut self, files: &[File<'source>]) -> Result<Document, LoweringError> {
        self.register_files(files)?;
        let mut declarations = Vec::new();
        for (index, file) in files.iter().enumerate() {
            self.file = index;
            self.lower_declarations(file.document, &mut declarations)?;
        }
        let mut overloads: Vec<_> = self.overloads.iter().collect();
        overloads.sort();
        for (name, members) in overloads {
            declarations.push(Declaration::Overloads {
                name: (*name).to_owned(),
                members: members.iter().map(|member| (*member).to_owned()).collect(),
            });
        }
        Ok(Document {
            declarations,
            docs: std::mem::take(&mut self.docs),
            callable: std::mem::take(&mut self.callable),
            root: self.root.take(),
        })
    }

    /// Keep each doc of `declaration` by what it documents, and refuse one
    /// written where nothing reads it.
    fn collect_docs(&mut self, declaration: &parser::Declaration) -> Result<(), LoweringError> {
        let misplaced = |span| LoweringError {
            span,
            message:
                "a doc goes before a declaration, or first in a constructor's or a field's head"
                    .to_owned(),
        };
        let text = |doc: &parser::Spanned<StringLiteral>| doc.value.value.trim().to_owned();
        let (doc, head) = match declaration {
            parser::Declaration::Use(_)
            | parser::Declaration::Macro(_)
            | parser::Declaration::Root(_) => return Ok(()),
            parser::Declaration::Data(data) => (&data.doc, data.declared.head()),
            parser::Declaration::ServerData(data) => (&data.doc, data.declared.head()),
            parser::Declaration::Record(record) => (&record.doc, record.declared.head()),
            parser::Declaration::Function(function) => (&function.doc, &function.definition.head),
            parser::Declaration::ServedFunction(function) => (&function.doc, &function.typed.head),
        };
        if let Some(span) = misplaced_doc(head, false) {
            return Err(misplaced(span));
        }
        if let Some(span) = slot_without_binder(head) {
            return Err(binder_needed(span));
        }
        let name = match declaration {
            parser::Declaration::Function(function) => self.declared_name(
                head,
                function_result_text(&function.definition.result).as_deref(),
            ),
            parser::Declaration::ServedFunction(function) => self.declared_name(
                head,
                function_result_text(&function.typed.result).as_deref(),
            ),
            _ => head_parts(head).0.text.into_owned(),
        };
        if let Some(doc) = doc {
            self.docs.declarations.insert(name.clone(), text(doc));
        }
        match declaration {
            parser::Declaration::Data(data) => {
                for constructor in &data.constructors.value {
                    let head = constructor_head(constructor);
                    if let Some(span) = misplaced_doc(head, true) {
                        return Err(misplaced(span));
                    }
                    if let Some(span) = slot_without_binder(head) {
                        return Err(binder_needed(span));
                    }
                    if let Some(doc) = head_doc(head) {
                        let own = self.declared_name(
                            head,
                            constructor_result_text(data.declared.head(), constructor).as_deref(),
                        );
                        self.docs.declarations.insert(own, text(doc));
                    }
                }
            }
            parser::Declaration::Record(record) => {
                for field in &record.fields.value {
                    let doc = match field {
                        parser::Field::Documented { doc, .. } => Some(doc),
                        parser::Field::Unnamed(_) => None,
                        parser::Field::Named(head) => {
                            if let Some(span) = misplaced_doc(head, true) {
                                return Err(misplaced(span));
                            }
                            head_doc(head)
                        }
                    };
                    if let Some(doc) = doc {
                        for slot in field_parts(field).1 {
                            self.docs
                                .fields
                                .insert((name.clone(), slot.binder.into_owned()), text(doc));
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn lower_declarations(
        &mut self,
        document: &'source parser::Document,
        declarations: &mut Vec<Declaration>,
    ) -> Result<(), LoweringError> {
        let resolver = self;
        for declaration in &document.declaration {
            resolver.collect_docs(declaration)?;
            match declaration {
                // A macro's uses are expanded before lowering.
                parser::Declaration::Use(_) | parser::Declaration::Macro(_) => {}
                parser::Declaration::Root(root) => {
                    if resolver.root.is_some() {
                        return Err(LoweringError {
                            span: root.span,
                            message: "a document has one `ROOT`".to_owned(),
                        });
                    }
                    resolver.root = Some(resolver.term(&root.r#type)?);
                    resolver.locals.clear();
                }
                parser::Declaration::Data(data) => {
                    let signature = resolver
                        .declaration_signature(data.declared.head(), data.declared.result())?;
                    resolver.locals.clear();
                    let mut constructors = Vec::new();
                    let mut defaults = Vec::new();
                    for constructor in &data.constructors.value {
                        let mut signature =
                            resolver.constructor(data.declared.head(), constructor)?;
                        signature.name = resolver.declared_name(
                            constructor_head(constructor),
                            constructor_result_text(data.declared.head(), constructor).as_deref(),
                        );
                        constructors.push(signature);
                        resolver.locals.clear();
                        defaults.extend(resolver.optional_defaults(constructor_head(constructor))?);
                    }
                    declarations.push(Declaration::Data {
                        signature,
                        constructors,
                        record: false,
                    });
                    declarations.extend(defaults);
                }
                // A name for a record type: a function returning it.
                parser::Declaration::Record(record) => {
                    let signature = resolver
                        .declaration_signature(record.declared.head(), record.declared.result())?;
                    let body = resolver.record_type(&record.fields.value)?;
                    resolver.locals.clear();
                    declarations.push(Declaration::Function { signature, body });
                }
                parser::Declaration::Function(function) => {
                    let mut signature = resolver.declaration_signature(
                        &function.definition.head,
                        Some(&function.definition.result),
                    )?;
                    signature.name = resolver.declared_name(
                        &function.definition.head,
                        function_result_text(&function.definition.result).as_deref(),
                    );
                    let body = resolver.term(&function.definition.body)?;
                    resolver.locals.clear();
                    if function.callable.is_some() {
                        resolver.callable.push(signature.name.clone());
                    }
                    declarations.push(Declaration::Function { signature, body });
                    declarations.extend(resolver.optional_defaults(&function.definition.head)?);
                }
                parser::Declaration::ServedFunction(function) => {
                    let mut signature = resolver.declaration_signature(
                        &function.typed.head,
                        Some(&function.typed.result),
                    )?;
                    signature.name = resolver.declared_name(
                        &function.typed.head,
                        function_result_text(&function.typed.result).as_deref(),
                    );
                    resolver.locals.clear();
                    declarations.push(Declaration::Served { signature });
                    declarations.extend(resolver.optional_defaults(&function.typed.head)?);
                }
                parser::Declaration::ServerData(data) => {
                    let signature = resolver
                        .declaration_signature(data.declared.head(), data.declared.result())?;
                    resolver.locals.clear();
                    declarations.push(Declaration::ServerData { signature });
                }
            }
        }
        Ok(())
    }
}

/// Resolve a closed expression in the namespace of a parsed document.
pub fn lower_expression(
    document: &parser::Document,
    expression: &parser::Expression,
) -> Result<Term, LoweringError> {
    lower_expression_in(
        &[File {
            path: "",
            document,
            uses: &[],
        }],
        expression,
    )
    .map_err(|error| error.error)
}

/// Resolve a closed expression as the last of `files` would.
pub fn lower_expression_in(
    files: &[File],
    expression: &parser::Expression,
) -> Result<Term, FileError> {
    lower_in(files, expression, false)
}

/// Resolve a value, such as a config file's, as the last of `files` would:
/// each of its parts is [`Term::Located`], so a checking error points at
/// the part it is in.
pub fn lower_value(files: &[File], expression: &parser::Expression) -> Result<Term, FileError> {
    lower_in(files, expression, true)
}

fn lower_in(
    files: &[File],
    expression: &parser::Expression,
    locate: bool,
) -> Result<Term, FileError> {
    let mut resolver = Resolver {
        locate,
        ..Resolver::default()
    };
    let lowered = resolver.register_files(files).and_then(|()| {
        resolver.file = files.len() - 1;
        resolver.term(expression)
    });
    lowered.map_err(|error| FileError {
        file: resolver.file,
        error,
    })
}

/// A declared name, with every optional part written: `find _ in _ with _`.
pub(crate) struct HeadName<'a> {
    pub text: std::borrow::Cow<'a, str>,
    pub span: Span,
}

impl<'a> HeadName<'a> {
    /// The name for as long as the source lives. A name with optional parts
    /// is built from the source, so it is kept for good.
    pub fn interned(&self) -> &'a str {
        match &self.text {
            std::borrow::Cow::Borrowed(text) => text,
            std::borrow::Cow::Owned(text) => Box::leak(text.clone().into_boxed_str()),
        }
    }
}

/// `[in (paths : List of (Text)) DEFAULT in []]`: a part of a head that a
/// call may leave out.
pub(crate) struct OptionalPart<'a> {
    /// The part's words with its slots, `in _`.
    pub name: &'a parser::CallName,
    pub parameters: Vec<&'a parser::Parameter>,
    /// The part as written with its default values, `in []`.
    pub entry: &'a parser::Expression,
    pub span: Span,
    /// Whether the part holds an optional part of its own.
    pub nested: bool,
}

/// A head's whole name and its parameters, optional parts' included.
/// The head a constructor declares, whether or not it says what it returns.
pub(crate) fn constructor_head(constructor: &parser::Constructor) -> &parser::Head {
    match constructor {
        parser::Constructor::Returning { head, .. } | parser::Constructor::Head(head) => head,
    }
}

impl parser::DeclaredHead {
    /// The head declared, with or without the type it has.
    pub fn head(&self) -> &parser::Head {
        match self {
            parser::DeclaredHead::Typed(typed) => &typed.head,
            parser::DeclaredHead::Head(head) => head,
        }
    }

    /// The type written after `:`, if any.
    pub fn result(&self) -> Option<&parser::SignatureResult> {
        match self {
            parser::DeclaredHead::Typed(typed) => Some(&typed.result),
            parser::DeclaredHead::Head(_) => None,
        }
    }
}

pub(crate) fn head_parts(head: &parser::Head) -> (HeadName<'_>, Vec<&parser::Parameter>) {
    match head {
        parser::Head::Plain { name, .. } => (
            HeadName {
                text: std::borrow::Cow::Borrowed(&name.text),
                span: name.span,
            },
            Vec::new(),
        ),
        parser::Head::WithParameters {
            name, arguments, ..
        } => {
            let mut parameters = Vec::new();
            let mut words = Vec::new();
            let mut arguments = arguments.iter();
            for word in name.text.split_whitespace() {
                if word != "_" {
                    words.push(word.to_owned());
                    continue;
                }
                match arguments.next() {
                    // A doc is no part of the name.
                    Some(parser::HeadArgument::Doc(_)) => {}
                    Some(parser::HeadArgument::Parameter(parameter)) => {
                        parameters.push(parameter);
                        words.push("_".to_owned());
                    }
                    Some(parser::HeadArgument::OptionalPart(part)) => {
                        let (part_name, part_parameters) = head_parts(&part.value.part);
                        parameters.extend(part_parameters);
                        words.push(part_name.text.into_owned());
                    }
                    // Only a field's one slot is written so; `field_parts`
                    // binds it.
                    Some(
                        parser::HeadArgument::DefaultedType { .. }
                        | parser::HeadArgument::TypeAlone(_),
                    )
                    | None => words.push("_".to_owned()),
                }
            }
            let text = if optional_parts(head).is_empty() && head_doc(head).is_none() {
                std::borrow::Cow::Borrowed(name.text.as_str())
            } else {
                std::borrow::Cow::Owned(words.join(" "))
            };
            (
                HeadName {
                    text,
                    span: name.span,
                },
                parameters,
            )
        }
    }
}

/// The optional parts of a head, in order.
pub(crate) fn optional_parts(head: &parser::Head) -> Vec<OptionalPart<'_>> {
    let parser::Head::WithParameters { arguments, .. } = head else {
        return Vec::new();
    };
    arguments
        .iter()
        .filter_map(|argument| match argument {
            parser::HeadArgument::OptionalPart(part) => {
                let (name, parameters) = match &part.value.part {
                    parser::Head::WithParameters { name, .. } => {
                        (name, head_parts(&part.value.part).1)
                    }
                    parser::Head::Plain { name, .. } => (name, Vec::new()),
                };
                Some(OptionalPart {
                    name,
                    parameters,
                    entry: &part.value.entry,
                    span: part.span,
                    nested: !optional_parts(&part.value.part).is_empty(),
                })
            }
            parser::HeadArgument::Parameter(_)
            | parser::HeadArgument::Doc(_)
            | parser::HeadArgument::DefaultedType { .. }
            | parser::HeadArgument::TypeAlone(_) => None,
        })
        .collect()
}

/// The doc a constructor's or a field's head starts with.
pub(crate) fn head_doc(head: &parser::Head) -> Option<&parser::Spanned<StringLiteral>> {
    let parser::Head::WithParameters {
        name, arguments, ..
    } = head
    else {
        return None;
    };
    match arguments.first() {
        Some(parser::HeadArgument::Doc(doc)) if name.text.starts_with("_ ") => Some(doc),
        _ => None,
    }
}

/// Where `head` has a slot written as its type alone, `(Text)`, which only
/// a record field's one slot may be.
fn slot_without_binder(head: &parser::Head) -> Option<Span> {
    let parser::Head::WithParameters { arguments, .. } = head else {
        return None;
    };
    arguments.iter().find_map(|argument| match argument {
        parser::HeadArgument::DefaultedType { span, .. } => Some(*span),
        parser::HeadArgument::TypeAlone(r#type) => Some(r#type.span()),
        parser::HeadArgument::OptionalPart(part) => slot_without_binder(&part.value.part),
        parser::HeadArgument::Doc(_) | parser::HeadArgument::Parameter(_) => None,
    })
}

fn binder_needed(span: Span) -> LoweringError {
    LoweringError {
        span,
        message: "only a record field of one slot may leave out its binder: name it, as in `(name : Type)`".to_owned(),
    }
}

/// Where `head` has a doc it may not: anywhere in a declaration's own head,
/// and anywhere but first in a constructor's or a field's.
fn misplaced_doc(head: &parser::Head, allowed: bool) -> Option<Span> {
    let parser::Head::WithParameters { arguments, .. } = head else {
        return None;
    };
    arguments
        .iter()
        .enumerate()
        .find_map(|(index, argument)| match argument {
            parser::HeadArgument::Doc(doc) if !(allowed && index == 0) => Some(doc.span),
            parser::HeadArgument::OptionalPart(part) => misplaced_doc(&part.value.part, false),
            _ => None,
        })
}

/// How a call that leaves out some optional parts is written, and which
/// parts it writes.
#[derive(Clone)]
struct OptionalForm {
    /// The whole name, every part written.
    full: String,
    /// For each slot of the whole name: `Some(default)` when the call leaves
    /// it out, `None` when the call writes it.
    slots: Vec<Option<String>>,
}

#[derive(Default)]
struct Resolver<'source> {
    globals: HashMap<&'source str, GlobalKind>,
    locals: Vec<(&'source str, BindingIdentifier)>,
    next_binding: usize,
    /// The data type of each constructor.
    constructor_data: HashMap<&'source str, &'source str>,
    /// Each way to call a function or constructor that leaves out some of
    /// its optional parts, by how it is written: `find _` for
    /// `find _ in _ with _`.
    optional_forms: HashMap<String, OptionalForm>,
    /// The functions sharing each overloaded name, by their own names.
    overloads: HashMap<&'source str, Vec<&'source str>>,
    /// The file being registered or lowered, by index.
    file: usize,
    /// Whether the declaration being registered is `PUBLIC`.
    public: bool,
    /// Where each declared name is declared, and whether it is `PUBLIC`.
    /// The kernel's built-in names are declared nowhere, so seen everywhere.
    origins: HashMap<&'source str, (usize, bool)>,
    /// Each file's path, and the files it uses.
    paths: Vec<&'source str>,
    uses: Vec<&'source [usize]>,
    docs: Docs,
    callable: Vec<String>,
    root: Option<Term>,
    /// For each function or constructor with implicit parameters, whether
    /// each of its parameters is one, by its whole name.
    implicits: HashMap<String, Vec<bool>>,
    /// The implicit parameters found so far in the type of the declaration
    /// parameter being lowered; `None` where none may be declared.
    implicit_scope: Option<Vec<Parameter>>,
    /// Every file's macros, by name.
    macros: HashMap<&'source str, Vec<macros::Declared<'source>>>,
    /// The macro use whose template is being lowered, if any.
    expansion: Option<Box<Expansion<'source>>>,
    /// Whether each expression lowered is [`Term::Located`], as a value's.
    locate: bool,
    /// Actions in the current `USING` body, in execution order.
    lifted_actions: Option<Vec<(Binding, Term)>>,
}

/// A macro use whose template is being lowered: what its `UNQUOTE`s stand
/// for, and the scope of the use, to lower them in. While the template is
/// lowered, the resolver holds the scope of the file declaring the macro.
struct Expansion<'source> {
    name: &'source str,
    slots: HashMap<&'source str, &'source parser::Expression>,
    file: usize,
    locals: Vec<(&'source str, BindingIdentifier)>,
    /// The use being expanded where this use is written.
    outer: Option<Box<Expansion<'source>>>,
}

/// The function that holds one slot of an optional part's `DEFAULT`.
pub fn default_name(declaration: &str, binder: &str) -> String {
    format!(
        "default {binder} of {}",
        declaration
            .replace('_', "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    )
}

/// A field's slot, or a parameter: its binder, its type and its default.
pub(crate) struct Slot<'a> {
    pub binder: std::borrow::Cow<'a, str>,
    pub binder_span: Span,
    pub r#type: &'a parser::Expression,
    pub default: Option<&'a parser::Expression>,
    pub span: Span,
}

impl<'a> Slot<'a> {
    pub(crate) fn of(parameter: &'a parser::Parameter) -> Self {
        Slot {
            binder: std::borrow::Cow::Borrowed(&parameter.binder.name.value),
            binder_span: parameter.binder.name.span,
            r#type: &parameter.r#type,
            default: parameter.default.as_ref().map(|default| &*default.value),
            span: parameter.span,
        }
    }
}

/// A field's words (none for an unnamed field), its slots, and where it is
/// written. A slot written as its type alone, `title (Text = "")`, is bound
/// by the field's words without it, `title`; only a field of one slot has
/// one, which `record_type` checks.
pub(crate) fn field_parts(field: &parser::Field) -> (Option<HeadName<'_>>, Vec<Slot<'_>>, Span) {
    match field {
        parser::Field::Documented { field, span, .. } => {
            (None, vec![Slot::of(&field.value)], *span)
        }
        parser::Field::Unnamed(field) => (None, vec![Slot::of(&field.value)], field.span),
        parser::Field::Named(head) => {
            let (name, _) = head_parts(head);
            let binder = name
                .text
                .split_whitespace()
                .filter(|word| *word != "_")
                .collect::<Vec<_>>()
                .join(" ");
            let mut slots = Vec::new();
            if let parser::Head::WithParameters { arguments, .. } = head {
                for argument in arguments {
                    let (r#type, default, span) = match argument {
                        parser::HeadArgument::Parameter(parameter) => {
                            slots.push(Slot::of(parameter));
                            continue;
                        }
                        parser::HeadArgument::DefaultedType {
                            r#type,
                            value,
                            span,
                        } => (r#type, Some(value), *span),
                        parser::HeadArgument::TypeAlone(r#type) => (r#type, None, r#type.span()),
                        // `record_type` refuses an optional part.
                        parser::HeadArgument::OptionalPart(part) => {
                            slots.extend(head_parts(&part.value.part).1.into_iter().map(Slot::of));
                            continue;
                        }
                        parser::HeadArgument::Doc(_) => continue,
                    };
                    slots.push(Slot {
                        binder: std::borrow::Cow::Owned(binder.clone()),
                        binder_span: name.span,
                        r#type,
                        default,
                        span,
                    });
                }
            }
            (Some(name), slots, head.span())
        }
    }
}

impl<'source> Resolver<'source> {
    fn register_files(&mut self, files: &[File<'source>]) -> Result<(), LoweringError> {
        self.paths = files.iter().map(|file| file.path).collect();
        self.uses = files.iter().map(|file| file.uses).collect();
        self.macros = macros::collect(files.iter().map(|file| file.document)).map_err(|error| {
            self.file = error.file;
            LoweringError {
                span: error.span,
                message: error.message,
            }
        })?;
        // The kernel's built-in types, which it checks before the file.
        for data in kernel::BUILT_IN {
            self.globals.insert(data, GlobalKind::Data);
        }
        for function in kernel::ARITHMETIC
            .into_iter()
            .chain([kernel::TEXT_EQUALITY])
        {
            self.globals.insert(function, GlobalKind::Function);
        }
        for (constructor, data) in [
            (kernel::ZERO, kernel::NATURAL),
            (kernel::SUCCESSOR, kernel::NATURAL),
            (kernel::EMPTY_LIST, kernel::LIST),
            (kernel::LIST_CELL, kernel::LIST),
            (kernel::TRUE, kernel::BOOLEAN),
            (kernel::FALSE, kernel::BOOLEAN),
        ] {
            self.globals.insert(constructor, GlobalKind::Constructor);
            self.constructor_data.insert(constructor, data);
        }
        // A name two functions or constructors declare is overloaded, in
        // one file or in two.
        let mut members = Vec::new();
        for (index, file) in files.iter().enumerate() {
            self.file = index;
            for declaration in &file.document.declaration {
                let public = is_public(declaration);
                match declaration {
                    parser::Declaration::Function(parser::Function {
                        definition: parser::Definition { head, result, .. },
                        ..
                    })
                    | parser::Declaration::ServedFunction(parser::ServedFunction {
                        typed: parser::TypedHead { head, result, .. },
                        ..
                    }) => members.push((
                        head,
                        function_result_text(result),
                        GlobalKind::Function,
                        None,
                        index,
                        public,
                    )),
                    parser::Declaration::Data(data) => {
                        let data_head = data.declared.head();
                        let mut names = HashSet::new();
                        for constructor in &data.constructors.value {
                            let head = constructor_head(constructor);
                            let (name, _) = head_parts(head);
                            if !names.insert(name.text.clone()) {
                                return Err(LoweringError {
                                    span: name.span,
                                    message: format!(
                                        "`{}` has two constructors called `{}`, so a pattern couldn't tell them apart",
                                        head_parts(data_head).0.text,
                                        name.text
                                    ),
                                });
                            }
                            members.push((
                                head,
                                constructor_result_text(data_head, constructor),
                                GlobalKind::Constructor,
                                Some(head_parts(data_head).0.interned()),
                                index,
                                public,
                            ));
                        }
                    }
                    parser::Declaration::Record(_)
                    | parser::Declaration::ServerData(_)
                    | parser::Declaration::Use(_)
                    | parser::Declaration::Macro(_)
                    | parser::Declaration::Root(_) => {}
                }
            }
        }
        let mut counts: HashMap<String, usize> = HashMap::new();
        for (head, ..) in &members {
            *counts
                .entry(head_parts(head).0.text.into_owned())
                .or_default() += 1;
        }
        for (head, result, kind, data, file, public) in members {
            if counts[head_parts(head).0.text.as_ref()] > 1 {
                self.file = file;
                self.public = public;
                let own = self.register_overload(head, result.as_deref(), kind)?;
                if let Some(data) = data {
                    self.constructor_data.insert(own, data);
                }
            }
        }
        for (index, file) in files.iter().enumerate() {
            self.file = index;
            for declaration in &file.document.declaration {
                self.public = is_public(declaration);
                match declaration {
                    parser::Declaration::Use(_)
                    | parser::Declaration::Macro(_)
                    | parser::Declaration::Root(_) => {}
                    parser::Declaration::ServerData(data) => {
                        self.register(data.declared.head(), GlobalKind::Data)?;
                    }
                    parser::Declaration::Data(data) => {
                        self.register(data.declared.head(), GlobalKind::Data)?;
                        let (data_name, _) = head_parts(data.declared.head());
                        for constructor in &data.constructors.value {
                            let head = constructor_head(constructor);
                            let (name, _) = head_parts(head);
                            if self.overloads.contains_key(name.text.as_ref()) {
                                continue;
                            }
                            self.register(head, GlobalKind::Constructor)?;
                            self.constructor_data
                                .insert(name.interned(), data_name.interned());
                        }
                    }
                    parser::Declaration::Record(record) => {
                        self.register(record.declared.head(), GlobalKind::Function)?;
                    }
                    parser::Declaration::Function(parser::Function {
                        definition: parser::Definition { head, .. },
                        ..
                    })
                    | parser::Declaration::ServedFunction(parser::ServedFunction {
                        typed: parser::TypedHead { head, .. },
                        ..
                    }) => {
                        if !self
                            .overloads
                            .contains_key(head_parts(head).0.text.as_ref())
                        {
                            self.register(head, GlobalKind::Function)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// `written` is declared twice; `name` is the first's own name. When
    /// the first is in another file, the error says which.
    fn duplicate(&self, name: &str, written: &str, span: Span) -> LoweringError {
        let elsewhere = self
            .origins
            .get(name)
            .filter(|(file, _)| *file != self.file)
            .map(|(file, _)| format!(", which `{}` declares", self.paths[*file]))
            .unwrap_or_default();
        LoweringError {
            span,
            message: format!("duplicate declaration of `{written}`{elsewhere}"),
        }
    }

    /// Why the file being lowered can't name `name`, when it can't: it is
    /// declared in a file this one doesn't use, or without `PUBLIC`.
    fn hidden(&self, name: &str, written: &str) -> Option<String> {
        let (file, public) = *self.origins.get(name)?;
        let path = self.paths[file];
        if file == self.file {
            None
        } else if !self.uses[self.file].contains(&file) {
            Some(format!(
                "`{written}` is declared in `{path}`, which this file doesn't `USE`"
            ))
        } else if !public {
            Some(format!(
                "`{written}` is declared in `{path}` without `PUBLIC`, so only that file names it"
            ))
        } else {
            None
        }
    }

    /// Registers one of the functions or constructors sharing an overloaded
    /// name under its own name, `path of (Details) : Text` for
    /// `path of (details : Details) : Text`.
    fn register_overload(
        &mut self,
        head: &'source parser::Head,
        result: Option<&str>,
        kind: GlobalKind,
    ) -> Result<&'source str, LoweringError> {
        let (name, _) = head_parts(head);
        check_binder_name(&name.text, name.span)?;
        if let Some(part) = optional_parts(head).first() {
            return Err(LoweringError {
                span: part.span,
                message: format!("`{}` is overloaded, so it has no optional parts", name.text),
            });
        }
        let own = overload_name(head, result);
        if own == name.text {
            return Err(LoweringError {
                span: name.span,
                message: format!(
                    "`{}` is declared more than once, so each must take or return a named type, such as `(details : Details)`",
                    name.text
                ),
            });
        }
        // Two declarations with the same types are the same declaration.
        if self.globals.contains_key(own.as_str()) {
            return Err(self.duplicate(&own, &name.text, name.span));
        }
        let own = self.register_generated(&own, name.span, kind)?;
        let (_, parameters) = head_parts(head);
        if let Some(positions) = implicit_positions(&parameters) {
            self.implicits.insert(own.to_owned(), positions);
        }
        self.origins.insert(own, (self.file, self.public));
        self.overloads.entry(name.interned()).or_default().push(own);
        Ok(own)
    }

    /// The name a function or constructor is declared under: its own, or
    /// for an overload, its name with its types written in.
    fn declared_name(&self, head: &parser::Head, result: Option<&str>) -> String {
        let (name, _) = head_parts(head);
        if self.overloads.contains_key(name.text.as_ref()) {
            overload_name(head, result)
        } else {
            name.text.into_owned()
        }
    }

    fn register(
        &mut self,
        head: &'source parser::Head,
        kind: GlobalKind,
    ) -> Result<(), LoweringError> {
        let (name, parameters) = head_parts(head);
        check_binder_name(&name.text, name.span)?;
        if let Some(positions) = implicit_positions(&parameters) {
            self.implicits.insert(name.text.to_string(), positions);
        }
        if self.overloads.contains_key(name.text.as_ref())
            || self.globals.insert(name.interned(), kind).is_some()
        {
            return Err(self.duplicate(&name.text, &name.text, name.span));
        }
        self.origins
            .insert(name.interned(), (self.file, self.public));
        if let Some(form) = self.optional_forms.get(name.text.as_ref()) {
            return Err(LoweringError {
                span: name.span,
                message: format!(
                    "`{}` is already `{}` with some of its optional parts left out",
                    name.text, form.full
                ),
            });
        }
        let parts = optional_parts(head);
        if parts.is_empty() {
            return Ok(());
        }
        if kind == GlobalKind::Data {
            return Err(LoweringError {
                span: parts[0].span,
                message: "only a function or a constructor has optional parts".to_owned(),
            });
        }
        for part in &parts {
            if part.parameters.is_empty() {
                return Err(LoweringError {
                    span: part.span,
                    message: format!(
                        "the optional part `{}` has no slot, so leaving it out says nothing",
                        part.name.text
                    ),
                });
            }
            if part.nested {
                return Err(LoweringError {
                    span: part.span,
                    message: "an optional part can't hold another".to_owned(),
                });
            }
            for parameter in &part.parameters {
                self.register_generated(
                    &default_name(&name.text, &parameter.binder.name.value),
                    part.span,
                    GlobalKind::Function,
                )?;
            }
        }
        // Every way to leave out some of the parts, the whole name aside.
        let parser::Head::WithParameters {
            name: written_name,
            arguments,
            ..
        } = head
        else {
            unreachable!("a head with optional parts has parameters")
        };
        for present in 0..(1usize << parts.len()) - 1 {
            let mut words = Vec::new();
            let mut slots = Vec::new();
            let mut arguments = arguments.iter();
            let mut part_index = 0;
            for word in written_name.text.split_whitespace() {
                if word != "_" {
                    words.push(word.to_owned());
                    continue;
                }
                match arguments.next() {
                    Some(parser::HeadArgument::Doc(_)) => {}
                    Some(parser::HeadArgument::OptionalPart(_)) => {
                        let part = &parts[part_index];
                        if present & (1 << part_index) != 0 {
                            words.push(part.name.text.clone());
                            slots.extend(part.parameters.iter().map(|_| None));
                        } else {
                            slots.extend(part.parameters.iter().map(|parameter| {
                                Some(default_name(&name.text, &parameter.binder.name.value))
                            }));
                        }
                        part_index += 1;
                    }
                    _ => {
                        words.push("_".to_owned());
                        slots.push(None);
                    }
                }
            }
            let written = words.join(" ");
            if self.globals.contains_key(written.as_str())
                || self.optional_forms.contains_key(&written)
            {
                return Err(LoweringError {
                    span: name.span,
                    message: format!(
                        "`{written}` leaves out parts of `{}`, but it already names something else",
                        name.text
                    ),
                });
            }
            self.optional_forms.insert(
                written,
                OptionalForm {
                    full: name.text.to_string(),
                    slots,
                },
            );
        }
        Ok(())
    }

    /// A function for each slot of each optional part's `DEFAULT`, checked
    /// on its own, so it can name no parameter.
    fn optional_defaults(
        &mut self,
        head: &'source parser::Head,
    ) -> Result<Vec<Declaration>, LoweringError> {
        let (name, parameters) = head_parts(head);
        let mut defaults = Vec::new();
        for part in optional_parts(head) {
            let values: Vec<&parser::Expression> = match part.entry {
                parser::Expression::Call {
                    name: entry_name,
                    arguments,
                    ..
                } if entry_name.text == part.name.text => arguments.iter().collect(),
                _ => {
                    return Err(LoweringError {
                        span: part.entry.span(),
                        message: format!(
                            "a `DEFAULT` is the part as written: `{}` with a value in each slot",
                            part.name.text
                        ),
                    });
                }
            };
            for (slot, value) in part.parameters.iter().zip(values) {
                self.locals.clear();
                let result = self.term(&slot.r#type).map_err(|error| {
                    match parameters.iter().find(|parameter| {
                        error
                            .message
                            .starts_with(&format!("unknown name `{}`", parameter.binder.name.value))
                    }) {
                        Some(parameter) => LoweringError {
                            span: part.entry.span(),
                            message: format!(
                                "`{}` depends on the parameter `{}`, so it has no `DEFAULT`",
                                slot.binder.name.value, parameter.binder.name.value
                            ),
                        },
                        None => error,
                    }
                })?;
                let body = self.term(value)?;
                defaults.push(Declaration::Default {
                    signature: Signature {
                        name: default_name(&name.text, &slot.binder.name.value),
                        parameters: Vec::new(),
                        result,
                    },
                    body,
                });
            }
        }
        self.locals.clear();
        Ok(defaults)
    }

    /// A global the source names only through what declares it, such as an
    /// optional part's `DEFAULT`.
    fn register_generated(
        &mut self,
        name: &str,
        span: Span,
        kind: GlobalKind,
    ) -> Result<&'source str, LoweringError> {
        let name: &'source str = Box::leak(name.to_owned().into_boxed_str());
        if self.globals.insert(name, kind).is_some() {
            return Err(LoweringError {
                span,
                message: format!("duplicate declaration of `{name}`"),
            });
        }
        Ok(name)
    }

    /// A declaration's signature. One written without `:` is a `Type`.
    fn declaration_signature(
        &mut self,
        head: &'source parser::Head,
        result: Option<&'source parser::SignatureResult>,
    ) -> Result<Signature, LoweringError> {
        self.signature_returning(head, |this| match result {
            None => Ok(Term::Type),
            Some(parser::SignatureResult::Kind(_)) => Ok(Term::Kind),
            Some(parser::SignatureResult::Expression(expression)) => this.term(expression),
        })
    }

    /// A constructor's signature. One written without `:` returns the
    /// type it is a constructor of, which then can't take parameters: their
    /// values would be unknown.
    fn constructor(
        &mut self,
        data: &'source parser::Head,
        constructor: &'source parser::Constructor,
    ) -> Result<Signature, LoweringError> {
        match constructor {
            parser::Constructor::Returning { head, r#type, .. } => {
                self.signature_returning(head, |this| this.term(r#type))
            }
            parser::Constructor::Head(head) => {
                let (name, parameters) = head_parts(data);
                if !parameters.is_empty() {
                    return Err(LoweringError {
                        span: head.span(),
                        message: format!(
                            "`{}` takes parameters, so each of its constructors says what it returns with `:`",
                            name.text,
                        ),
                    });
                }
                self.signature_returning(head, |_| {
                    Ok(Term::Global {
                        name: name.text.to_string(),
                        kind: GlobalKind::Data,
                    })
                })
            }
        }
    }

    /// The signature of `head`, whose parameters are in scope in `result`.
    fn signature_returning(
        &mut self,
        head: &'source parser::Head,
        result: impl FnOnce(&mut Self) -> Result<Term, LoweringError>,
    ) -> Result<Signature, LoweringError> {
        let (name, parameters) = head_parts(head);
        let mut lowered_parameters = Vec::new();
        for parameter in parameters {
            // Implicit parameters found in its type come before it.
            let outer = self.implicit_scope.replace(Vec::new());
            let lowered = self.parameter(parameter, 0);
            let implicits = std::mem::replace(&mut self.implicit_scope, outer).unwrap_or_default();
            lowered_parameters.extend(implicits);
            lowered_parameters.push(lowered?);
        }
        Ok(Signature {
            name: name.text.to_string(),
            parameters: lowered_parameters,
            result: result(self)?,
        })
    }

    fn new_binding(&mut self, name: Option<&'source str>) -> Binding {
        let identifier = BindingIdentifier(self.next_binding);
        self.next_binding += 1;
        if let Some(name) = name {
            self.locals.push((name, identifier));
        }
        Binding {
            identifier,
            name: name.map(str::to_owned),
        }
    }

    fn named_binding(
        &mut self,
        name: &'source str,
        span: Span,
        scope_start: usize,
    ) -> Result<Binding, LoweringError> {
        check_binder_name(name, span)?;
        if self.locals[scope_start..]
            .iter()
            .any(|(local, _)| *local == name)
        {
            return Err(LoweringError {
                span,
                message: format!("duplicate binding of `{name}`"),
            });
        }
        Ok(self.new_binding(Some(name)))
    }

    fn parameter(
        &mut self,
        parameter: &'source parser::Parameter,
        scope_start: usize,
    ) -> Result<Parameter, LoweringError> {
        if let Some(default) = &parameter.default {
            return Err(LoweringError {
                span: default.span,
                message: "only a record field's slot has a default".to_owned(),
            });
        }
        self.slot(&Slot::of(parameter), scope_start)
    }

    /// A parameter, or a field's slot, whose default its field lowers.
    fn slot(
        &mut self,
        slot: &Slot<'source>,
        scope_start: usize,
    ) -> Result<Parameter, LoweringError> {
        let annotation = Box::new(self.without_lifts(|this| this.term(slot.r#type))?);
        // A binder built from a field's words is kept for good, as
        // `HeadName::interned` keeps a name.
        let binder: &'source str = match &slot.binder {
            std::borrow::Cow::Borrowed(binder) => binder,
            std::borrow::Cow::Owned(binder) => Box::leak(binder.clone().into_boxed_str()),
        };
        let binding = self.named_binding(binder, slot.binder_span, scope_start)?;
        Ok(Parameter {
            binding,
            annotation,
        })
    }

    fn reference(&self, name: &parser::CallName) -> Result<Term, LoweringError> {
        if name.text == "Type" {
            return Ok(Term::Type);
        }
        if name.text == "Kind" {
            return Err(LoweringError {
                span: name.span,
                message: "`Kind` is only allowed as a declaration result".to_owned(),
            });
        }
        if let Some(local) = self.local(&name.text) {
            return Ok(local);
        }
        if let Some(kind) = self.globals.get(name.text.as_str()) {
            if let Some(message) = self.hidden(&name.text, &name.text) {
                return Err(LoweringError {
                    span: name.span,
                    message,
                });
            }
            return Ok(Term::Global {
                name: name.text.clone(),
                kind: *kind,
            });
        }
        // `red`, which two types declare: the expected type picks.
        if let Some(candidates) = self.visible_overloads(name)? {
            return Ok(Term::Overloaded {
                id: OverloadIdentifier::fresh(),
                name: name.text.clone(),
                candidates,
                arguments: Vec::new(),
            });
        }
        // A call that leaves out every slot, such as `list files` for
        // `list files with _`.
        if let Some((function, slots)) = self.optional_form(name) {
            return Ok(Term::Apply {
                function: Box::new(function),
                arguments: fill_optional_slots(&slots, Vec::new()),
            });
        }
        let mut message = format!("unknown name `{}`", name.text);
        if let Some(near) = self.nearest_name(&name.text) {
            message.push_str(&format!("; did you mean `{near}`?"));
        }
        Err(LoweringError {
            span: name.span,
            message,
        })
    }

    /// The name this file can use that `written` most likely misspells: as
    /// many slots, and a few letters off, as `subtitle _` for `subtitel _`.
    fn nearest_name(&self, written: &str) -> Option<String> {
        let slots = |name: &str| name.split_whitespace().filter(|word| *word == "_").count();
        let letters = written.chars().count();
        // A letter off in a short name, more in a longer one.
        let allowed = (letters / 4).max(1);
        let globals = self
            .globals
            .keys()
            .copied()
            // An overload's own name, `red : Colour`, isn't written.
            .filter(|name| {
                !self
                    .overloads
                    .values()
                    .flatten()
                    .any(|member| member == name)
            })
            .filter(|name| self.hidden(name, name).is_none());
        let overloads = self.overloads.keys().copied().filter(|name| {
            self.overload_candidates(name).is_some_and(|members| {
                members
                    .iter()
                    .any(|(own, _)| self.hidden(own, name).is_none())
            })
        });
        let locals = self.locals.iter().map(|(name, _)| *name);
        globals
            .chain(overloads)
            .chain(locals)
            .filter(|name| *name != written && slots(name) == slots(written))
            .map(|name| (edit_distance(written, name), name))
            .filter(|(distance, _)| *distance <= allowed)
            .min()
            .map(|(_, name)| name.to_owned())
    }

    fn local(&self, name: &str) -> Option<Term> {
        self.locals
            .iter()
            .rev()
            .find(|(local, _)| *local == name)
            .map(|(_, identifier)| Term::Local(*identifier))
    }

    /// A local continuation can be called as `next (value)`. An exact
    /// mixfix declaration retains its meaning.
    fn call_reference(&self, name: &parser::CallName, arity: usize) -> Result<Term, LoweringError> {
        if !self.globals.contains_key(name.text.as_str()) {
            let prefix = &name.parts[..name.parts.len() - arity];
            let words = prefix
                .iter()
                .map(|part| match part {
                    NamePart::Word { text, .. } => Some(text.as_str()),
                    NamePart::Slot => None,
                })
                .collect::<Option<Vec<_>>>();
            if let Some(words) = words
                && let Some(local) = self.local(&words.join(" "))
            {
                return Ok(local);
            }
        }
        self.reference(name)
    }

    /// Each overload of `name`, by its own name and kind.
    fn overload_candidates(&self, name: &str) -> Option<Vec<(String, GlobalKind)>> {
        let members = self.overloads.get(name)?;
        Some(
            members
                .iter()
                .map(|member| ((*member).to_owned(), self.globals[member]))
                .collect(),
        )
    }

    /// The overloads of `name` the file being lowered can name. When it can
    /// name none, it is told where they are.
    fn visible_overloads(
        &self,
        name: &parser::CallName,
    ) -> Result<Option<Vec<(String, GlobalKind)>>, LoweringError> {
        let Some(candidates) = self.overload_candidates(&name.text) else {
            return Ok(None);
        };
        let visible: Vec<_> = candidates
            .iter()
            .filter(|(own, _)| self.hidden(own, &name.text).is_none())
            .cloned()
            .collect();
        if visible.is_empty() {
            let message = self
                .hidden(&candidates[0].0, &name.text)
                .expect("a candidate is hidden");
            return Err(LoweringError {
                span: name.span,
                message,
            });
        }
        Ok(Some(visible))
    }

    /// The whole function or constructor a call that leaves out optional
    /// parts names, and which of its slots the call leaves out.
    fn optional_form(&self, name: &parser::CallName) -> Option<(Term, Vec<Option<String>>)> {
        if self.globals.contains_key(name.text.as_str()) {
            return None;
        }
        let form = self.optional_forms.get(&name.text)?;
        if self.hidden(&form.full, &form.full).is_some() {
            return None;
        }
        Some((
            Term::Global {
                name: form.full.clone(),
                kind: self.globals[form.full.as_str()],
            },
            form.slots.clone(),
        ))
    }

    fn term(&mut self, expression: &'source parser::Expression) -> Result<Term, LoweringError> {
        let term = self.term_here(expression)?;
        Ok(if self.locate {
            Term::Located {
                span: expression.span(),
                term: Box::new(term),
            }
        } else {
            term
        })
    }

    fn term_here(
        &mut self,
        expression: &'source parser::Expression,
    ) -> Result<Term, LoweringError> {
        Ok(match expression {
            parser::Expression::FunctionType {
                parameter, result, ..
            } => {
                let scope_start = self.locals.len();
                let parameter = self.parameter(parameter, scope_start)?;
                // `(change : ((it : item) -> (| result : Type |)))`: a call
                // works the result out from the `LAMBDA` it gives.
                // Declared outside the function type's parameter, so the
                // declaration's result can name it.
                let result = match result.as_ref() {
                    parser::Expression::Implicit(implicit) => {
                        self.locals.truncate(scope_start);
                        self.implicit(implicit)
                    }
                    result => {
                        let result = self.without_lifts(|this| this.term(result));
                        self.locals.truncate(scope_start);
                        result
                    }
                };
                Term::FunctionType {
                    parameter,
                    result: Box::new(result?),
                }
            }
            parser::Expression::Lambda { definition, .. } => {
                let parser::LambdaDefinition {
                    parameter, body, ..
                } = definition;
                let scope_start = self.locals.len();
                let name = &parameter.name;
                let parameter = self.named_binding(&name.value, name.span, scope_start)?;
                let body = self.without_implicit_declarations(|this| {
                    this.without_lifts(|this| this.term(body))
                });
                self.locals.truncate(scope_start);
                Term::Function {
                    parameter,
                    body: Box::new(body?),
                }
            }
            parser::Expression::Using { bind, body, .. } => {
                self.without_implicit_declarations(|this| this.using(bind, body))?
            }
            parser::Expression::Get { action, span } => {
                if self.lifted_actions.is_none() {
                    return Err(LoweringError {
                        span: *span,
                        message: "`GET` needs a `USING ... IN` in this expression body".to_owned(),
                    });
                }
                let action = self.term(action)?;
                let parameter = self.new_binding(None);
                let reference = Term::Local(parameter.identifier);
                self.lifted_actions
                    .as_mut()
                    .expect("in a USING body")
                    .push((parameter, action));
                reference
            }
            parser::Expression::Match { subject, cases, .. } => Term::Match {
                subject: Box::new(self.term(subject)?),
                cases: cases
                    .value
                    .iter()
                    .map(|case| self.case(case))
                    .collect::<Result<_, _>>()?,
            },
            parser::Expression::Call {
                name, arguments, ..
            } => {
                if arguments
                    .iter()
                    .any(|argument| matches!(argument, parser::Expression::Hole(_)))
                {
                    self.without_lifts(|this| this.call(name, arguments, None))?
                } else {
                    self.call(name, arguments, None)?
                }
            }
            parser::Expression::Name { name, .. } => self.reference(name)?,
            parser::Expression::Hole(span) => {
                return Err(LoweringError {
                    span: *span,
                    message: "a hole must be a direct argument of a call".to_owned(),
                });
            }
            parser::Expression::Implicit(parameter) => {
                return Err(implicit_misplaced(parameter.span));
            }
            parser::Expression::MacroUse {
                name, arguments, ..
            } => self.macro_use(name, arguments)?,
            parser::Expression::Unquote { binder, span } => self.unquote(binder, *span)?,
            parser::Expression::Number(number) => {
                let too_large = || LoweringError {
                    span: number.span,
                    message: format!("`{}` is too large for a number", number.value),
                };
                if number.value.starts_with('-') {
                    Term::Integer(number.value.parse().map_err(|_| too_large())?)
                } else {
                    Term::Natural(number.value.parse().map_err(|_| too_large())?)
                }
            }
            parser::Expression::Text(text) => Term::Text(text.value.value.clone()),
            parser::Expression::Ascription { value, r#type, .. } => Term::Annotated {
                term: Box::new(self.term(value)?),
                r#type: Box::new(self.without_lifts(|this| this.term(r#type))?),
            },
            parser::Expression::RecordType { fields, .. } => {
                self.without_lifts(|this| this.record_type(&fields.value))?
            }
            parser::Expression::RecordValue(entries) => Term::Record {
                id: OverloadIdentifier::fresh(),
                entries: entries
                    .value
                    .iter()
                    .map(|entry| self.record_entry(entry))
                    .collect::<Result<_, _>>()?,
            },
            // A `MATCH` of one case; the value doesn't see what it binds.
            parser::Expression::Let {
                pattern,
                value,
                body,
                ..
            } => {
                let subject = Box::new(self.term(value)?);
                let scope_start = self.locals.len();
                let pattern = self.pattern(pattern, scope_start)?;
                let result = self.without_lifts(|this| this.term(body))?;
                self.locals.truncate(scope_start);
                Term::Match {
                    subject,
                    cases: vec![Case { pattern, result }],
                }
            }
            parser::Expression::List(elements) => Term::List(
                elements
                    .value
                    .iter()
                    .map(|element| self.term(element))
                    .collect::<Result<_, _>>()?,
            ),
        })
    }

    /// `(| item : Type |)` in a declaration parameter's type: a parameter
    /// of the declaration that a call works out, and a reference to it.
    fn implicit(
        &mut self,
        parameter: &'source parser::Spanned<parser::Parameter>,
    ) -> Result<Term, LoweringError> {
        if self.implicit_scope.is_none() {
            return Err(implicit_misplaced(parameter.span));
        }
        let outer = self.implicit_scope.take();
        let lowered = self.parameter(&parameter.value, 0);
        self.implicit_scope = outer;
        let lowered = lowered?;
        let reference = Term::Local(lowered.binding.identifier);
        self.implicit_scope
            .as_mut()
            .expect("in a declaration parameter's type")
            .push(lowered);
        Ok(reference)
    }

    /// Implicit parameters belong to a declaration signature. A lambda or
    /// bind continuation must never introduce them into that signature.
    fn without_implicit_declarations<T>(
        &mut self,
        lower: impl FnOnce(&mut Self) -> Result<T, LoweringError>,
    ) -> Result<T, LoweringError> {
        let outer = self.implicit_scope.take();
        let result = lower(self);
        self.implicit_scope = outer;
        result
    }

    /// A body evaluated separately needs its own `USING`, so a lift
    /// cannot run early or take a reference to a binder out of scope.
    fn without_lifts<T>(
        &mut self,
        lower: impl FnOnce(&mut Self) -> Result<T, LoweringError>,
    ) -> Result<T, LoweringError> {
        let outer = self.lifted_actions.take();
        let result = lower(self);
        self.lifted_actions = outer;
        result
    }

    fn using(
        &mut self,
        bind: &'source parser::Expression,
        body: &'source parser::Expression,
    ) -> Result<Term, LoweringError> {
        let outer = self.lifted_actions.replace(Vec::new());
        let body = self.term(body);
        let actions =
            std::mem::replace(&mut self.lifted_actions, outer).expect("the current USING body");
        let mut body = body?;
        self.without_lifts(|this| {
            if actions.is_empty() {
                this.term(bind)?;
            }
            for (parameter, action) in actions.into_iter().rev() {
                let continuation = Term::Function {
                    parameter,
                    body: Box::new(body),
                };
                // A two-hole section supplies the two arguments of an
                // ordinary mixfix call, including its inferred implicits.
                body = match bind {
                    parser::Expression::Call {
                        name, arguments, ..
                    } if arguments
                        .iter()
                        .filter(|arg| matches!(arg, parser::Expression::Hole(_)))
                        .count()
                        == 2 =>
                    {
                        this.call(name, arguments, Some([action, continuation]))?
                    }
                    _ => Term::Apply {
                        function: Box::new(this.term(bind)?),
                        arguments: vec![action, continuation],
                    },
                };
            }
            Ok(body)
        })
    }

    /// `RECORD { ... }`: each field's slots are in scope of the fields
    /// after it, and its defaults in scope of the fields before it.
    fn record_type(&mut self, fields: &'source [parser::Field]) -> Result<Term, LoweringError> {
        let scope_start = self.locals.len();
        let mut lowered: Vec<RecordTypeField> = Vec::new();
        for field in fields {
            let (field_name, slots, field_span) = field_parts(field);
            if let Some(field_name) = &field_name
                && slots.is_empty()
            {
                return Err(LoweringError {
                    span: field_span,
                    message: format!(
                        "the field `{0}` holds nothing: give it a slot, as in `{0} (name : Type)`",
                        field_name.text
                    ),
                });
            }
            if let parser::Field::Named(head) = field {
                if let Some(part) = optional_parts(head).first() {
                    return Err(LoweringError {
                        span: part.span,
                        message: "a field has no optional parts: give its slots defaults"
                            .to_owned(),
                    });
                }
                if slots.len() > 1
                    && let Some(span) = slot_without_binder(head)
                {
                    return Err(binder_needed(span));
                }
            }
            // Every slot has a default, or none does: a value writes the
            // whole field or leaves it out. A default sees the fields
            // before, not its own field's slots.
            let defaulted = slots.iter().filter(|slot| slot.default.is_some()).count();
            let default = if defaulted == 0 {
                None
            } else if defaulted < slots.len() {
                let without = slots
                    .iter()
                    .find(|slot| slot.default.is_none())
                    .expect("a slot without a default");
                return Err(LoweringError {
                    span: without.span,
                    message: format!(
                        "`{}` needs a default too: either every slot of a field has one, or none does",
                        without.binder
                    ),
                });
            } else {
                Some(
                    slots
                        .iter()
                        .map(|slot| self.term(slot.default.expect("a default")))
                        .collect::<Result<Vec<_>, _>>()?,
                )
            };
            let mut parameters = Vec::new();
            for slot in &slots {
                parameters.push(self.slot(slot, scope_start)?);
            }
            lowered.push(RecordTypeField {
                name: field_name.map_or_else(|| "_".to_owned(), |name| name.text.into_owned()),
                slots: parameters,
                default,
            });
        }
        self.locals.truncate(scope_start);
        Ok(Term::RecordType(lowered))
    }

    /// An entry of `{ }`: a field as written, `between 1 and 3`, or an
    /// unnamed field's value in parentheses alone, `(any case)`.
    fn record_entry(
        &mut self,
        entry: &'source parser::Entry,
    ) -> Result<RecordEntry<Term>, LoweringError> {
        Ok(match entry {
            parser::Entry::Named(parser::Expression::Call {
                name, arguments, ..
            }) => RecordEntry {
                name: name.text.clone(),
                values: arguments
                    .iter()
                    .map(|value| self.term(value))
                    .collect::<Result<_, _>>()?,
            },
            parser::Entry::Named(entry) => {
                return Err(LoweringError {
                    span: entry.span(),
                    message: "a record entry is a field as written, such as `between 1 and 3`, or an unnamed field's value in parentheses, such as `(any case)`".to_owned(),
                });
            }
            parser::Entry::Unnamed(parser::Spanned { value, .. }) => RecordEntry {
                name: "_".to_owned(),
                values: vec![self.term(value)?],
            },
        })
    }

    fn call(
        &mut self,
        name: &parser::CallName,
        arguments: &'source [parser::Expression],
        supplied: Option<[Term; 2]>,
    ) -> Result<Term, LoweringError> {
        let overloaded = self.visible_overloads(name)?;
        let (function, form) = match (&overloaded, self.optional_form(name)) {
            (Some(_), _) => (Term::Type, None),
            (None, Some((function, slots))) => (function, Some(slots)),
            (None, None) => (self.call_reference(name, arguments.len())?, None),
        };
        let function = Box::new(function);
        let mut parameters = Vec::new();
        let mut lowered_arguments = Vec::new();
        let mut supplied = supplied.into_iter().flatten();
        let data = matches!(
            *function,
            Term::Global {
                kind: GlobalKind::Data,
                ..
            }
        );
        for argument in arguments {
            lowered_arguments.push(match argument {
                // `(| access : Access |)`: an index of a data type in a
                // declaration parameter's type, so a call can work it out.
                parser::Expression::Implicit(parameter) => {
                    if !data {
                        return Err(implicit_misplaced(parameter.span));
                    }
                    self.implicit(parameter)?
                }
                parser::Expression::Hole(_) => supplied.next().unwrap_or_else(|| {
                    let parameter = self.new_binding(None);
                    let reference = Term::Local(parameter.identifier);
                    parameters.push(parameter);
                    reference
                }),
                _ => self.term(argument)?,
            });
        }
        if let Some(slots) = form {
            lowered_arguments = fill_optional_slots(&slots, lowered_arguments);
        }
        // The callee's implicit parameters, which the checker works out. An
        // overloaded name may have them when every overload has them in the
        // same places, as the constructors `_ leaving _ because _` of
        // several types.
        let positions = match (&*function, &overloaded) {
            (Term::Global { name, .. }, None) => self.implicits.get(name.as_str()).cloned(),
            (_, Some(candidates)) => {
                self.shared_implicits(candidates.iter().map(|(candidate, _)| candidate.as_str()))
            }
            _ => None,
        };
        if let Some(positions) = positions {
            let mut written = lowered_arguments.into_iter();
            lowered_arguments = positions
                .iter()
                .filter_map(|implicit| {
                    if *implicit {
                        Some(Term::Implicit {
                            id: OverloadIdentifier::fresh(),
                        })
                    } else {
                        written.next()
                    }
                })
                .collect();
        } else if let Some(candidates) = &overloaded
            && candidates
                .iter()
                .any(|(candidate, _)| self.implicits.contains_key(candidate))
        {
            return Err(overloaded_implicits(name));
        }
        let mut term = match overloaded {
            Some(candidates) => Term::Overloaded {
                id: OverloadIdentifier::fresh(),
                name: name.text.clone(),
                candidates,
                arguments: lowered_arguments,
            },
            None => Term::Apply {
                function,
                arguments: lowered_arguments,
            },
        };
        for parameter in parameters.into_iter().rev() {
            term = Term::Function {
                parameter,
                body: Box::new(term),
            };
        }
        Ok(term)
    }

    /// Which parameters of `candidates` are implicit, when there are some
    /// and every candidate has them in the same places.
    fn shared_implicits<'a>(
        &self,
        mut candidates: impl Iterator<Item = &'a str>,
    ) -> Option<Vec<bool>> {
        let positions = self.implicits.get(candidates.next()?)?;
        candidates
            .all(|candidate| self.implicits.get(candidate) == Some(positions))
            .then(|| positions.clone())
    }

    /// The template of the macro `name` names, in the scope of the file
    /// declaring it, with each `UNQUOTE` standing for one of `arguments`.
    /// On an error the scope isn't restored, so the error is reported in
    /// the file it is in.
    fn macro_use(
        &mut self,
        name: &'source parser::CallName,
        arguments: &'source [parser::Expression],
    ) -> Result<Term, LoweringError> {
        let error = |message| LoweringError {
            span: name.span,
            message,
        };
        let Some(declared) = self.macros.get(name.text.as_str()) else {
            return Err(error(format!(
                "no macro is called `{}`: a call whose name holds a keyword is a macro use",
                name.text
            )));
        };
        let Some(found) = declared.iter().find(|declared| {
            declared.file == self.file
                || (declared.public && self.uses[self.file].contains(&declared.file))
        }) else {
            return Err(error(format!(
                "the macro `{}` is declared in a file this one doesn't `USE`, or without `PUBLIC`",
                name.text
            )));
        };
        let (file, declaration) = (found.file, found.declaration);
        let mut outer = self.expansion.as_deref();
        while let Some(expansion) = outer {
            if expansion.name == name.text {
                return Err(error(format!(
                    "`{}` uses itself in its template",
                    name.text
                )));
            }
            outer = expansion.outer.as_deref();
        }
        let slots = declaration
            .definition
            .head
            .arguments
            .iter()
            .map(|binder| binder.name.value.as_str())
            .zip(arguments)
            .collect();
        self.expansion = Some(Box::new(Expansion {
            name: &name.text,
            slots,
            file: self.file,
            locals: std::mem::take(&mut self.locals),
            outer: self.expansion.take(),
        }));
        self.file = file;
        let term = self.term(&declaration.definition.template.expression)?;
        let expansion = self.expansion.take().expect("the use being expanded");
        self.file = expansion.file;
        self.locals = expansion.locals;
        self.expansion = expansion.outer;
        Ok(term)
    }

    /// What the use being expanded wrote for `binder`, in the scope of the
    /// use.
    fn unquote(
        &mut self,
        binder: &'source parser::Binder,
        span: Span,
    ) -> Result<Term, LoweringError> {
        let Some(mut expansion) = self.expansion.take() else {
            return Err(LoweringError {
                span,
                message: "`UNQUOTE` goes only in a macro's template".to_owned(),
            });
        };
        let argument = expansion.slots[binder.name.value.as_str()];
        let template_file = std::mem::replace(&mut self.file, expansion.file);
        let template_locals =
            std::mem::replace(&mut self.locals, std::mem::take(&mut expansion.locals));
        self.expansion = expansion.outer.take();
        let term = self.term(argument)?;
        expansion.outer = self.expansion.take();
        expansion.locals = std::mem::replace(&mut self.locals, template_locals);
        self.file = template_file;
        self.expansion = Some(expansion);
        Ok(term)
    }

    fn case(&mut self, case: &'source parser::Case) -> Result<Case, LoweringError> {
        let scope_start = self.locals.len();
        let pattern = self.pattern(&case.pattern, scope_start)?;
        let result = self.without_lifts(|this| this.term(&case.result))?;
        self.locals.truncate(scope_start);
        Ok(Case { pattern, result })
    }

    fn pattern(
        &mut self,
        pattern: &'source parser::Pattern,
        scope_start: usize,
    ) -> Result<Pattern, LoweringError> {
        let constructors = |name: &str| -> Vec<String> {
            match self.overloads.get(name) {
                Some(members) => members
                    .iter()
                    .filter(|member| self.globals[*member] == GlobalKind::Constructor)
                    .filter(|member| self.hidden(member, name).is_none())
                    .map(|member| (*member).to_owned())
                    .collect(),
                None if self.globals.get(name) == Some(&GlobalKind::Constructor)
                    && self.hidden(name, name).is_none() =>
                {
                    vec![name.to_owned()]
                }
                None => Vec::new(),
            }
        };
        let (name, arguments) = match pattern {
            parser::Pattern::Record(entries) => {
                return self.record_pattern(&entries.value, scope_start);
            }
            parser::Pattern::Name { name, .. } if constructors(&name.text).is_empty() => {
                return Ok(Pattern::Binding(self.named_binding(
                    &name.text,
                    name.span,
                    scope_start,
                )?));
            }
            parser::Pattern::Name { name, .. } => (name, &[][..]),
            parser::Pattern::Constructor {
                name, arguments, ..
            } => (name, arguments.as_slice()),
        };
        let candidates = constructors(&name.text);
        if candidates.is_empty() {
            return Err(LoweringError {
                span: name.span,
                message: format!("unknown constructor `{}`", name.text),
            });
        }
        let mut written = arguments
            .iter()
            .map(|argument| self.pattern(argument, scope_start))
            .collect::<Result<Vec<_>, _>>()?;
        // A pattern, as a call, doesn't write implicit parameters: each
        // binds a name no one can write.
        if let Some(positions) = self.shared_implicits(candidates.iter().map(String::as_str)) {
            let mut given = written.into_iter();
            written = positions
                .iter()
                .filter_map(|implicit| match implicit {
                    true => Some(Pattern::Binding(self.new_binding(None))),
                    false => given.next(),
                })
                .collect();
        } else if candidates
            .iter()
            .any(|candidate| self.implicits.contains_key(candidate))
        {
            return Err(overloaded_implicits(name));
        }
        Ok(Pattern::Constructor {
            name: name.text.to_string(),
            id: (candidates.len() > 1).then(OverloadIdentifier::fresh),
            candidates,
            arguments: written,
        })
    }
}

impl<'source> Resolver<'source> {
    /// `{ for (customer), (tier), ETC }`, in the record type's order.
    fn record_pattern(
        &mut self,
        entries: &'source [parser::FieldPattern],
        scope_start: usize,
    ) -> Result<Pattern, LoweringError> {
        let mut lowered = Vec::new();
        let mut rest = false;
        for (position, entry) in entries.iter().enumerate() {
            match entry {
                parser::FieldPattern::Rest(span) => {
                    if position + 1 != entries.len() {
                        return Err(LoweringError {
                            span: *span,
                            message:
                                "`ETC` goes last, so the fields before it count from the start"
                                    .to_owned(),
                        });
                    }
                    rest = true;
                }
                parser::FieldPattern::Unnamed(parser::Spanned { value, .. }) => {
                    lowered.push(RecordEntry {
                        name: "_".to_owned(),
                        values: vec![self.pattern(value, scope_start)?],
                    });
                }
                parser::FieldPattern::Named(parser::Pattern::Constructor {
                    name,
                    arguments,
                    ..
                }) => lowered.push(RecordEntry {
                    name: name.text.clone(),
                    values: arguments
                        .iter()
                        .map(|argument| self.pattern(argument, scope_start))
                        .collect::<Result<_, _>>()?,
                }),
                parser::FieldPattern::Named(pattern) => {
                    return Err(LoweringError {
                        span: pattern.span(),
                        message: "a record pattern's entry is a field as written, such as `for (customer)`, or an unnamed field's pattern in parentheses, such as `(tier)`".to_owned(),
                    });
                }
            }
        }
        Ok(Pattern::Record {
            id: OverloadIdentifier::fresh(),
            entries: lowered,
            rest,
        })
    }
}

/// Whether a file that uses this one may name `declaration`.
fn is_public(declaration: &parser::Declaration) -> bool {
    match declaration {
        parser::Declaration::Use(_) | parser::Declaration::Root(_) => false,
        parser::Declaration::Data(data) => data.public.is_some(),
        parser::Declaration::ServerData(data) => data.public.is_some(),
        parser::Declaration::Record(record) => record.public.is_some(),
        parser::Declaration::Function(function) => function.public.is_some(),
        parser::Declaration::ServedFunction(function) => function.public.is_some(),
        parser::Declaration::Macro(declared) => declared.public.is_some(),
    }
}

/// An overload's own name: its name with each slot's type written in, and
/// its result, `parse (Text) : Natural`. Every type is written, so adding an
/// overload never renames another.
pub(crate) fn overload_name(head: &parser::Head, result: Option<&str>) -> String {
    let (name, parameters) = head_parts(head);
    let mut parameters = parameters.into_iter();
    let own = name
        .text
        .split_whitespace()
        .map(|word| match word {
            "_" => match parameters
                .next()
                .and_then(|parameter| type_text(&parameter.r#type))
            {
                Some(text) => format!("({text})"),
                None => "_".to_owned(),
            },
            word => word.to_owned(),
        })
        .collect::<Vec<_>>()
        .join(" ");
    match result {
        Some(result) => format!("{own} : {result}"),
        None => own,
    }
}

/// A type as an overload's own name writes it: `Text`, `List of (Text)`.
/// Only names and calls are written.
pub(crate) fn type_text(expression: &parser::Expression) -> Option<String> {
    match expression {
        parser::Expression::Name { name, .. } => Some(name.text.clone()),
        parser::Expression::Call {
            name, arguments, ..
        } => {
            let mut arguments = arguments.iter();
            name.text
                .split_whitespace()
                .map(|word| match word {
                    "_" => Some(format!("({})", type_text(arguments.next()?)?)),
                    word => Some(word.to_owned()),
                })
                .collect::<Option<Vec<_>>>()
                .map(|words| words.join(" "))
        }
        _ => None,
    }
}

/// What a function's own name writes as its result.
pub(crate) fn function_result_text(result: &parser::SignatureResult) -> Option<String> {
    match result {
        parser::SignatureResult::Kind(_) => Some("Kind".to_owned()),
        parser::SignatureResult::Expression(expression) => type_text(expression),
    }
}

/// What a constructor's own name writes as its result: what it returns, or
/// without `:` the type it is a constructor of.
pub(crate) fn constructor_result_text(
    data: &parser::Head,
    constructor: &parser::Constructor,
) -> Option<String> {
    match constructor {
        parser::Constructor::Returning { r#type, .. } => type_text(r#type),
        parser::Constructor::Head(_) => Some(head_parts(data).0.text.into_owned()),
    }
}

fn check_binder_name(name: &str, span: Span) -> Result<(), LoweringError> {
    if matches!(name, "Type" | "Kind") {
        return Err(LoweringError {
            span,
            message: format!("`{name}` is reserved"),
        });
    }
    Ok(())
}

/// The arguments a call writes, with a call of its `DEFAULT` in each slot it
/// leaves out.
/// For each parameter a call of `parameters` takes, implicit ones first,
/// whether it is implicit; `None` when none is.
fn implicit_positions(parameters: &[&parser::Parameter]) -> Option<Vec<bool>> {
    let mut positions = Vec::new();
    for parameter in parameters {
        positions.extend(std::iter::repeat_n(
            true,
            count_implicits(&parameter.r#type),
        ));
        positions.push(false);
    }
    positions.contains(&true).then_some(positions)
}

fn overloaded_implicits(name: &parser::CallName) -> LoweringError {
    LoweringError {
        span: name.span,
        message: format!(
            "`{}` is overloaded, and its overloads have implicit parameters in different places, so a call can't tell which to leave out",
            name.text
        ),
    }
}

fn implicit_misplaced(span: Span) -> LoweringError {
    LoweringError {
        span,
        message: "an implicit parameter `(| name: Type |)` goes only in a slot of a data type, in the type of a declaration's parameter, so a call can work it out".to_owned(),
    }
}

/// How many implicit parameters `(| name : Type |)` an expression declares.
fn count_implicits(expression: &parser::Expression) -> usize {
    match expression {
        parser::Expression::Implicit(_) => 1,
        parser::Expression::Call { arguments, .. } => arguments.iter().map(count_implicits).sum(),
        parser::Expression::FunctionType {
            parameter, result, ..
        } => count_implicits(&parameter.r#type) + count_implicits(result),
        parser::Expression::Ascription { value, r#type, .. } => {
            count_implicits(value) + count_implicits(r#type)
        }
        parser::Expression::List(items) => items.value.iter().map(count_implicits).sum(),
        _ => 0,
    }
}

fn fill_optional_slots(slots: &[Option<String>], written: Vec<Term>) -> Vec<Term> {
    let mut written = written.into_iter();
    slots
        .iter()
        .map(|slot| match slot {
            Some(default) => Term::Global {
                name: default.clone(),
                kind: GlobalKind::Function,
            },
            None => written
                .next()
                .expect("the form has a slot for each argument"),
        })
        .collect()
}

/// How many letters to insert, delete or change to turn `left` into
/// `right` (Levenshtein distance).
fn edit_distance(left: &str, right: &str) -> usize {
    let right: Vec<char> = right.chars().collect();
    let mut previous: Vec<usize> = (0..=right.len()).collect();
    for (row, left) in left.chars().enumerate() {
        let mut current = vec![row + 1];
        for (column, right) in right.iter().enumerate() {
            let changed = previous[column] + usize::from(left != *right);
            current.push(
                changed
                    .min(previous[column + 1] + 1)
                    .min(current[column] + 1),
            );
        }
        previous = current;
    }
    previous[right.len()]
}
