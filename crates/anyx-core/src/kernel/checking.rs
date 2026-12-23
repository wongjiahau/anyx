//! Bidirectional checking for core expressions.

#[path = "boundary.rs"]
mod boundary;
#[path = "index_unification.rs"]
mod index_unification;
#[path = "match_checking.rs"]
mod match_checking;
#[path = "record_checking.rs"]
mod record_checking;
#[path = "usage.rs"]
mod usage;
use match_checking::DataFamilies;

use super::data_checking::{
    check_data_declarations, parameter_binders, unfold_constructor_results,
};
use super::evaluation::{Definitions, fresh_local, reverse_position};
use super::termination::{call_groups, check_termination};
use super::{
    Declaration, Document, Environment, EvaluationError, Global, Index, Quantity, Signature, Term,
    Value,
};
use crate::lowering::GlobalKind;
use std::collections::{HashMap, HashSet};
use std::fmt;

impl CheckingError {
    /// The error, inside a part written at `span`, unless it already says
    /// where it is: the innermost part is the most precise.
    fn at(self, span: anyx::Span) -> CheckingError {
        match self {
            CheckingError::At { .. } => self,
            error => CheckingError::At {
                span,
                error: Box::new(error),
            },
        }
    }

    /// Where the error is, when it is inside a part of a config value.
    pub fn span(&self) -> Option<anyx::Span> {
        match self {
            CheckingError::At { span, .. } => Some(*span),
            _ => None,
        }
    }

    /// The error itself, without where it is.
    pub fn unlocated(&self) -> &CheckingError {
        match self {
            CheckingError::At { error, .. } => error.unlocated(),
            error => error,
        }
    }
}

/// A problem a type states, as `"X" is not a part`: its message, and the
/// literals written in it, such as `"X"`, so a reader can point at where a
/// file writes one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatedProblem {
    pub message: String,
    pub literals: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckingError {
    /// A local declared `ONCE` or `ERASED` is used some other number of
    /// times. `position` counts from the outermost local in scope, so a
    /// declaration's own parameters come first.
    UsedTooOftenOrNever {
        position: usize,
        declared: Quantity,
        used: Quantity,
    },
    UnboundLocal(Index),
    UnknownGlobal(Global),
    FunctionNeedsExpectedType,
    ExpectedFunctionType,
    TypeMismatch,
    /// An error inside a part of a config value, and where that part is
    /// written: the innermost part the error is in.
    At {
        span: anyx::Span,
        error: Box<CheckingError>,
    },
    /// A value of one type where another is expected: the value as
    /// written, when it can be, and both types.
    NotOfType {
        value: Option<String>,
        found: String,
        expected: String,
    },
    KindHasNoType,
    ConstructorFieldMustBeInType,
    UnsupportedTerm,
    MatchNeedsExpectedType,
    MatchNeedsData,
    ImpossiblePattern(String),
    WrongPatternConstructor(String),
    /// A pattern written as a name alone, meant to bind the value, names a
    /// constructor of another type, so it matches that constructor.
    ConstructorAsBinder(String),
    WrongPatternArgumentCount {
        constructor: String,
        expected: usize,
        actual: usize,
    },
    RedundantCase(usize),
    NonExhaustiveMatch {
        pattern: String,
    },
    /// An argument that picks among `name`'s overloads has no type to
    /// synthesize, such as `[]`.
    OverloadArgumentNeedsType {
        name: String,
        position: usize,
    },
    /// No overload of `name`, or more than one, takes arguments of `types`.
    NoOverloadFits {
        name: String,
        types: Vec<String>,
    },
    /// Several overloads of `name` fit the call, and nothing says which.
    AmbiguousOverload {
        name: String,
        candidates: Vec<String>,
    },
    /// A record has no entry for this field, and it has no default.
    RecordFieldMissing(String),
    /// A record pattern without `ETC` leaves out this field.
    PatternFieldMissing(String),
    /// An entry of a `{ }` value that fills no field the others left.
    RecordEntryFitsNoField(String),
    /// A field of a record pattern that is no field of the record after
    /// those written before it.
    PatternFieldOutOfOrder(String),
    /// A record's default names a local outside the record.
    DefaultNamesOuterLocal,
    /// A field left out takes its default, whose type, worked out from the
    /// fields before it, the default doesn't have. Each is a problem the
    /// type states, or else says which field and type.
    DefaultDoesNotHold(Vec<StatedProblem>),
    /// Two fields share a name and nothing tells their types apart.
    FieldsClash(String),
    /// A `{ }` value with no record type expected and none of its own.
    RecordNeedsType,
    /// One call of `name`, checked twice, picked two overloads.
    OverloadPickedTwice(String),
    /// A call's implicit arguments couldn't be worked out from the type of
    /// the argument after them.
    ImplicitNotFound,
    Evaluation(EvaluationError),
}

impl fmt::Display for CheckingError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnboundLocal(Index(index)) => {
                write!(formatter, "local index {index} is out of scope")
            }
            Self::UnknownGlobal(global) => {
                write!(formatter, "no type supplied for global `{}`", global.name)
            }
            Self::FunctionNeedsExpectedType => write!(
                formatter,
                "an anonymous function needs an expected function type"
            ),
            Self::UsedTooOftenOrNever {
                position,
                declared,
                used,
            } => {
                let marked = match declared {
                    Quantity::Erased => "ERASED",
                    Quantity::Once => "ONCE",
                    Quantity::Many => "",
                };
                write!(
                    formatter,
                    "a value marked `{marked}`, number {} of those in scope here, is ",
                    position + 1
                )?;
                match (declared, used) {
                    (Quantity::Erased, _) => {
                        write!(formatter, "used by what runs, not only by a type")
                    }
                    (_, Quantity::Erased) => write!(formatter, "never used"),
                    _ => write!(
                        formatter,
                        "used more than once, only in some cases of a `MATCH`, or where it may be used again"
                    ),
                }
            }
            Self::ExpectedFunctionType => write!(formatter, "expected a function type"),
            Self::TypeMismatch => write!(formatter, "expression does not have the expected type"),
            Self::At { error, .. } => error.fmt(formatter),
            Self::NotOfType {
                value: Some(value),
                found,
                expected,
            } => write!(
                formatter,
                "`{value}` is `{found}`, where `{expected}` is expected"
            ),
            Self::NotOfType {
                value: None,
                found,
                expected,
            } => write!(
                formatter,
                "this is `{found}`, where `{expected}` is expected"
            ),
            Self::KindHasNoType => write!(formatter, "Kind has no type"),
            Self::ConstructorFieldMustBeInType => write!(
                formatter,
                "a constructor field of data returning Type must be in Type"
            ),
            Self::UnsupportedTerm => write!(formatter, "checking literals is not yet supported"),
            Self::MatchNeedsExpectedType => {
                write!(formatter, "MATCH needs an expected result type")
            }
            Self::MatchNeedsData => write!(
                formatter,
                "MATCH and constructor patterns need a fully applied declared data type"
            ),
            Self::ImpossiblePattern(name) => {
                write!(
                    formatter,
                    "constructor pattern `{name}` has incompatible indices"
                )
            }
            Self::ConstructorAsBinder(name) => write!(
                formatter,
                "`{name}` is a constructor of another type, so this pattern matches it instead of binding the value here; bind a name no constructor has, as `{name} value`"
            ),
            Self::WrongPatternConstructor(name) => write!(
                formatter,
                "constructor `{name}` does not belong to the pattern's data type"
            ),
            Self::WrongPatternArgumentCount {
                constructor,
                expected,
                actual,
            } => write!(
                formatter,
                "constructor pattern `{constructor}` has {actual} arguments, expected {expected}"
            ),
            Self::RedundantCase(position) => {
                write!(formatter, "MATCH case {position} is redundant")
            }
            Self::NonExhaustiveMatch { pattern } => {
                write!(
                    formatter,
                    "MATCH is not exhaustive (missing case: {pattern})"
                )
            }
            Self::OverloadArgumentNeedsType { name, position } => write!(
                formatter,
                "argument {} of `{name}` picks among its overloads, so it needs a type of its own: write one with an ascription, as in `(red : Colour)`",
                position + 1
            ),
            Self::NoOverloadFits { name, types } => write!(
                formatter,
                "no one overload of `{name}` takes {}",
                types.join(", ")
            ),
            Self::AmbiguousOverload { name, candidates } => write!(
                formatter,
                "`{name}` could be {}; say which with an ascription, such as `({name} : {})`",
                candidates
                    .iter()
                    .map(|candidate| format!("`{candidate}`"))
                    .collect::<Vec<_>>()
                    .join(" or "),
                candidates
                    .first()
                    .and_then(|candidate| candidate.rsplit_once(" : "))
                    .map_or("Type", |(_, result)| result)
            ),
            Self::RecordFieldMissing(field) => {
                write!(
                    formatter,
                    "the record has no entry for {field}, which has no default"
                )
            }
            Self::PatternFieldMissing(field) => write!(
                formatter,
                "the pattern leaves out {field}: write it, or end the pattern with `ETC`"
            ),
            Self::RecordEntryFitsNoField(field) => write!(
                formatter,
                "an entry finds no {} left to fill: the other entries fill them, or none takes its type",
                field.trim_start_matches("the ")
            ),
            Self::PatternFieldOutOfOrder(field) => write!(
                formatter,
                "{field} is no field of the record after those before it: a pattern writes the fields in the record type's order"
            ),
            Self::DefaultNamesOuterLocal => write!(
                formatter,
                "a field's default can name only the fields before it"
            ),
            Self::DefaultDoesNotHold(problems) => {
                let messages: Vec<&str> = problems
                    .iter()
                    .map(|problem| problem.message.as_str())
                    .collect();
                write!(formatter, "{}", messages.join("; "))
            }
            Self::FieldsClash(name) => write!(
                formatter,
                "two fields are `{name}`, so they must take different types at some slot, each with no variable, for an entry to tell which it fills"
            ),
            Self::RecordNeedsType => write!(formatter, "this record needs a record type"),
            Self::ImplicitNotFound => write!(
                formatter,
                "this call's implicit arguments can't be worked out from the type of the argument after them; write that argument's type with an ascription, as in `(x : T)`"
            ),
            Self::OverloadPickedTwice(name) => write!(
                formatter,
                "a call of `{name}` picks a different overload each time it is checked"
            ),
            Self::Evaluation(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for CheckingError {}

impl From<EvaluationError> for CheckingError {
    fn from(error: EvaluationError) -> Self {
        Self::Evaluation(error)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeclarationCheckingError {
    DuplicateGlobal(String),
    NonTerminatingFunctions(Vec<String>),
    Signature {
        name: String,
        error: CheckingError,
    },
    Body {
        name: String,
        error: CheckingError,
    },
    DataMustReturnUniverse(String),
    ConstructorMustReturnData {
        constructor: String,
        data: String,
    },
    NonPositiveOccurrence {
        declaration: String,
        data: String,
    },
    ServedFunctionMustReturnAValue(String),
    /// A `SERVER` function whose type has no evident value: it could prove
    /// anything, as `SERVER oops : Never` would.
    ServerFunctionMayBeEmpty(String),
    /// A `CALLABLE` function's type reaches something `SERVER`, by name
    /// or through the fields of the data in `through`.
    CallableMentionsServer {
        name: String,
        server: String,
        through: Vec<String>,
    },
    /// Two overloads of `name` don't differ in a named type at any position.
    OverloadsClash {
        name: String,
        first: String,
        second: String,
    },
}

impl fmt::Display for DeclarationCheckingError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonTerminatingFunctions(names) => write!(
                formatter,
                "cannot establish structural termination for `{}`",
                names.join("`, `")
            ),
            Self::DuplicateGlobal(name) => write!(formatter, "duplicate global `{name}`"),
            Self::Signature { name, error } => {
                write!(formatter, "signature of `{name}`: {error}")
            }
            Self::Body { name, error } => write!(formatter, "body of `{name}`: {error}"),
            Self::DataMustReturnUniverse(name) => {
                write!(
                    formatter,
                    "data declaration `{name}` must return Type or Kind"
                )
            }
            Self::ConstructorMustReturnData { constructor, data } => {
                write!(
                    formatter,
                    "constructor `{constructor}` must return a fully applied `{data}`"
                )
            }
            Self::ServedFunctionMustReturnAValue(name) => write!(
                formatter,
                "served function `{name}` must return a value: its result must be in Type"
            ),
            Self::ServerFunctionMayBeEmpty(name) => write!(
                formatter,
                "`{name}` is `SERVER`, so its type must evidently have a value, reading each `SERVER` type as having one"
            ),
            Self::CallableMentionsServer {
                name,
                server,
                through,
            } if through.is_empty() => write!(
                formatter,
                "`{server}` is `SERVER`, so the type of `{name}`, which is `CALLABLE`, can't mention it"
            ),
            Self::CallableMentionsServer {
                name,
                server,
                through,
            } => write!(
                formatter,
                "`{server}` is `SERVER`, so the type of `{name}`, which is `CALLABLE`, can't reach it, as it does through `{}`",
                through.join("`, then `")
            ),
            Self::OverloadsClash {
                name,
                first,
                second,
            } => write!(
                formatter,
                "`{first}` and `{second}` overload `{name}`, so they must take or return different types at some position, each with no variable"
            ),
            Self::NonPositiveOccurrence { declaration, data } => {
                write!(
                    formatter,
                    "recursive occurrence of `{data}` in `{declaration}` is not strictly positive"
                )
            }
        }
    }
}

impl std::error::Error for DeclarationCheckingError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Signature { error, .. } | Self::Body { error, .. } => Some(error),
            _ => None,
        }
    }
}

pub type FunctionCheckingError = DeclarationCheckingError;

/// Checks core terms using closed global types.
#[derive(Clone, Default)]
pub struct TypeChecker {
    globals: HashMap<String, (Global, Term)>,
    data_families: DataFamilies,
    definitions: Definitions,
}

impl TypeChecker {
    /// Evaluate a supplied global type in the empty scope and register it by name.
    pub fn with_global_type(
        mut self,
        global: Global,
        global_type: &Term,
    ) -> Result<Self, CheckingError> {
        self.definitions.evaluate(global_type, &[])?;
        self.globals
            .insert(global.name.clone(), (global, global_type.clone()));
        Ok(self)
    }

    /// Check every function in a document and make its signature available for
    /// subsequent expression checking. Data and constructor types can be supplied
    /// with `with_global_type`.
    pub fn check_functions(self, document: &Document) -> Result<Self, FunctionCheckingError> {
        self.check_declarations(
            document
                .declarations
                .iter()
                .filter(|declaration| matches!(declaration, Declaration::Function { .. })),
        )
    }

    /// Check all declarations, including data families and their constructors.
    /// Check `document` after the kernel's built-in declarations.
    pub fn check_document(self, document: &Document) -> Result<Self, DeclarationCheckingError> {
        let built_in = super::built_in_declarations();
        let checker = self.check_declarations(built_in.iter().chain(&document.declarations))?;
        checker.check_boundary(&built_in, document)?;
        Ok(checker)
    }

    /// Each `SERVER` function's type is inhabited, and each `CALLABLE`
    /// function's type mentions nothing `SERVER`, once aliases unfold.
    fn check_boundary(
        &self,
        built_in: &[Declaration],
        document: &Document,
    ) -> Result<(), DeclarationCheckingError> {
        let unfolded = unfold_constructor_results(built_in.iter().chain(&document.declarations));
        let families = boundary::Families::new(unfolded.iter());
        let normalize =
            |term: &Term, depth: usize| self.normalize_in(term, &vec![None; depth]).ok();
        let mut server = HashSet::new();
        for declaration in &document.declarations {
            match declaration {
                Declaration::Served { signature } => {
                    server.insert(signature.name.as_str());
                    let depth = signature.parameter_types.len();
                    let inhabited = normalize(&signature.result, depth).is_some_and(|result| {
                        boundary::inhabited(&families, &normalize, &result, &mut Vec::new())
                    });
                    if !inhabited {
                        return Err(DeclarationCheckingError::ServerFunctionMayBeEmpty(
                            signature.name.clone(),
                        ));
                    }
                }
                Declaration::Primitive { signature } => {
                    server.insert(signature.name.as_str());
                }
                _ => {}
            }
        }
        for declaration in &document.declarations {
            let Declaration::Function { signature, .. } = declaration else {
                continue;
            };
            if !document.callable.contains(&signature.name) {
                continue;
            }
            let types = signature
                .parameter_types
                .iter()
                .enumerate()
                .chain([(signature.parameter_types.len(), &signature.result)]);
            for (depth, ty) in types {
                let Some(ty) = normalize(ty, depth) else {
                    continue;
                };
                if let Some((found, through)) =
                    boundary::reached(&ty, &server, &families, &normalize, &mut Vec::new())
                {
                    return Err(DeclarationCheckingError::CallableMentionsServer {
                        name: signature.name.clone(),
                        server: found,
                        through,
                    });
                }
            }
        }
        Ok(())
    }

    fn check_declarations<'document>(
        mut self,
        declarations: impl Iterator<Item = &'document Declaration> + Clone,
    ) -> Result<Self, DeclarationCheckingError> {
        let declarations = unfold_constructor_results(declarations);
        let declarations = declarations.iter();
        check_data_declarations(declarations.clone())?;

        let mut signatures = Vec::new();
        let mut functions = Vec::new();
        let mut served = Vec::new();
        let mut overloads = Vec::new();
        for declaration in declarations.clone() {
            match declaration {
                Declaration::Overloads { name, members } => {
                    self.data_families.register_overloads(name, members);
                    overloads.push((name, members));
                }
                Declaration::Served { signature } => {
                    signatures.push((signature, GlobalKind::Function, None));
                    served.push(signature);
                }
                // Not a data family, so no match can take it apart.
                Declaration::Primitive { signature } => {
                    signatures.push((signature, GlobalKind::Data, None));
                }
                Declaration::Function { signature, body } => {
                    signatures.push((signature, GlobalKind::Function, None));
                    functions.push((signature, body));
                }
                Declaration::Data {
                    signature,
                    constructors,
                } => {
                    signatures.push((signature, GlobalKind::Data, None));
                    self.data_families.register(signature, constructors);
                    let binders = parameter_binders(signature, constructors);
                    signatures.extend(constructors.iter().zip(binders).map(
                        |(constructor, parameters)| {
                            (
                                constructor,
                                GlobalKind::Constructor,
                                (signature.result == Term::Type).then_some(parameters),
                            )
                        },
                    ));
                }
            }
        }
        for (signature, kind, _) in &signatures {
            if self.globals.contains_key(&signature.name) {
                return Err(DeclarationCheckingError::DuplicateGlobal(
                    signature.name.clone(),
                ));
            }
            self = self
                .with_global_type(
                    Global {
                        name: signature.name.clone(),
                        kind: *kind,
                    },
                    &closed_function_type(signature),
                )
                .map_err(|error| DeclarationCheckingError::Signature {
                    name: signature.name.clone(),
                    error,
                })?;
        }

        let scope = self.scope();
        for (signature, _, small_fields) in &signatures {
            scope
                .check_signature(signature, small_fields.as_ref())
                .map_err(|error| DeclarationCheckingError::Signature {
                    name: signature.name.clone(),
                    error,
                })?;
        }
        // A served function answers at run time with a value, never a type,
        // so its result must be in `Type`. A type in `Type` may still be
        // empty: a served function only claims to return one when called.
        for signature in served {
            if !scope.returns_a_value(signature)? {
                return Err(DeclarationCheckingError::ServedFunctionMustReturnAValue(
                    signature.name.clone(),
                ));
            }
        }

        // Each group of functions that may call each other is checked
        // together, then, with the overload each call picked known, split
        // into the groups that do, each proved to terminate.
        for members in call_groups(&functions) {
            let scope = self.scope();
            for (signature, body) in &members {
                let mut closed_body = (*body).clone();
                for _ in &signature.parameter_types {
                    closed_body = Term::Function {
                        body: Box::new(closed_body),
                    };
                }
                let (_, expected) = &self.globals[&signature.name];
                let check_body = || {
                    let expected = self.definitions.evaluate(expected, &[])?;
                    scope.check_value(&closed_body, &expected)
                };
                check_body().map_err(|error| DeclarationCheckingError::Body {
                    name: signature.name.clone(),
                    error,
                })?;
            }
            let groups = check_termination(&members, &|id| self.overload_choice(id))?;
            for group in &groups {
                for (signature, body) in &group.functions {
                    self.definitions
                        .0
                        .insert(signature.name.clone(), group.definition(signature, body));
                }
            }
        }
        // After every alias is defined, so a record type named by one is
        // seen as the record type it is.
        let scope = self.scope();
        for (name, members) in overloads {
            scope.check_overloads(name, members)?;
        }

        Ok(self)
    }

    /// Check that a closed annotation belongs to a universe.
    pub fn check_type(&self, annotation: &Term) -> Result<(), CheckingError> {
        self.scope().type_universe(annotation).map(|_| ())
    }

    /// Check a closed expression against a closed type.
    pub fn check(&self, term: &Term, expected: &Term) -> Result<(), CheckingError> {
        let scope = self.scope();
        scope.type_universe(expected)?;
        scope.check_value(term, &self.definitions.evaluate(expected, &[])?)
    }

    /// Synthesize the type of a closed expression from explicit type information.
    pub fn synthesize(&self, term: &Term) -> Result<Term, CheckingError> {
        Ok(self
            .definitions
            .read_back(&self.scope().synthesize_value(term)?, 0)?)
    }

    /// What `work` gives, such as checking one config file. What checking
    /// records about that file, as its records' layouts, is then dropped, so
    /// `work` must ask for all it needs of it.
    pub fn for_one_value<T>(&self, work: impl FnOnce() -> T) -> T {
        self.definitions.without_recording(work)
    }

    /// How a checked `{ }` value fills its record type.
    pub fn record_layout(
        &self,
        id: crate::lowering::OverloadIdentifier,
    ) -> Option<super::RecordLayout> {
        self.definitions.4.get(&id)
    }

    /// Which slots a checked record pattern takes apart.
    pub fn record_pattern_layout(
        &self,
        id: crate::lowering::OverloadIdentifier,
    ) -> Option<super::RecordPatternLayout> {
        self.definitions.5.get(&id)
    }

    /// The function a checked call of an overloaded name picked.
    pub fn overload_choice(&self, id: crate::lowering::OverloadIdentifier) -> Option<String> {
        self.definitions.1.get(&id).map(|global| global.name)
    }

    /// Normalize a closed, checked term using the checked document's definitions.
    pub fn normalize(&self, term: &Term) -> Result<Term, EvaluationError> {
        let value = self.evaluate_in(term, &[])?;
        self.definitions.read_back(&value, 0)
    }

    /// Evaluate a checked term with one value per enclosing binder,
    /// outermost first.
    pub fn evaluate_in(
        &self,
        term: &Term,
        environment: &[Value],
    ) -> Result<Value, EvaluationError> {
        self.definitions.evaluate(term, environment)
    }

    /// Normalize a term in scope of `environment`, outermost first. A
    /// supplied closed term stands for its binder; a missing one stays a
    /// variable, read back as a local of the same scope.
    pub fn normalize_in(
        &self,
        term: &Term,
        environment: &[Option<Term>],
    ) -> Result<Term, EvaluationError> {
        let values = environment
            .iter()
            .enumerate()
            .map(|(level, supplied)| match supplied {
                Some(term) => self.definitions.evaluate(term, &[]),
                None => Ok(fresh_local(level)),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let value = self.definitions.evaluate(term, &values)?;
        self.definitions.read_back(&value, environment.len())
    }

    /// `term`, in scope of one parameter per entry of `environment`,
    /// normalized in a scope of `depth` fresh locals: each entry is a term
    /// in that scope, so a parameter may become a constructor of new
    /// locals, as a split does.
    pub fn normalize_open(
        &self,
        term: &Term,
        environment: &[Term],
        depth: usize,
    ) -> Result<Term, EvaluationError> {
        let fresh: Vec<_> = (0..depth).map(fresh_local).collect();
        let values = environment
            .iter()
            .map(|supplied| self.definitions.evaluate(supplied, &fresh))
            .collect::<Result<Vec<_>, _>>()?;
        let value = self.definitions.evaluate(term, &values)?;
        self.definitions.read_back(&value, depth)
    }

    /// As `normalize_open`, but each complete call of a function in
    /// `served`, by its parameter count, is bound once where it is
    /// evaluated, as `MATCH call WITH [WHEN x THEN ...]`: call by value,
    /// arguments left to right. So code generated from the result calls
    /// the server exactly as the program does, never copying or dropping a
    /// call.
    pub fn normalize_sequenced(
        &self,
        term: &Term,
        environment: &[Term],
        depth: usize,
        served: HashMap<String, usize>,
    ) -> Result<Term, EvaluationError> {
        let fresh: Vec<_> = (0..depth).map(fresh_local).collect();
        let values = environment
            .iter()
            .map(|supplied| self.definitions.evaluate(supplied, &fresh))
            .collect::<Result<Vec<_>, _>>()?;
        *self.definitions.2.borrow_mut() = Some(super::evaluation::Effects::new(served));
        let result = self
            .definitions
            .read_back_scope(depth, || self.definitions.evaluate(term, &values));
        *self.definitions.2.borrow_mut() = None;
        result
    }

    fn scope(&self) -> Scope<'_> {
        Scope {
            globals: &self.globals,
            definitions: &self.definitions,
            data_families: &self.data_families,
            local_types: Vec::new(),
            local_quantities: Vec::new(),
            usage: Some(usage::Counts::default()),
            environment: Vec::new(),
            refinements: Vec::new(),
            blocked_indices: Vec::new(),
        }
    }
}

fn closed_function_type(signature: &Signature) -> Term {
    let mut result = signature.result.clone();
    for (position, parameter_type) in signature.parameter_types.iter().enumerate().rev() {
        result = Term::FunctionType {
            quantity: signature.quantity(position),
            parameter_type: Box::new(parameter_type.clone()),
            result: Box::new(result),
        };
    }
    result
}

#[derive(Clone)]
struct Scope<'globals> {
    globals: &'globals HashMap<String, (Global, Term)>,
    definitions: &'globals Definitions,
    data_families: &'globals DataFamilies,
    local_types: Vec<Value>,
    /// How often each local may be used, beside its type.
    local_quantities: Vec<Quantity>,
    /// How often each has been so far, or `None` for what doesn't run.
    usage: Option<usage::Counts>,
    environment: Environment,
    // Semantic levels include constructor fields that have no source binder.
    refinements: Environment,
    blocked_indices: Vec<(Value, Value)>,
}

impl Scope<'_> {
    fn under_parameter(&self, parameter_type: Value, quantity: Quantity) -> (Self, Value) {
        let mut scope = self.clone();
        let parameter = scope.push_parameter(parameter_type, quantity);
        (scope, parameter)
    }

    fn push_parameter(&mut self, parameter_type: Value, quantity: Quantity) -> Value {
        let parameter = self.fresh_value();
        self.bind_parameter(parameter_type, parameter.clone(), quantity);
        parameter
    }

    fn fresh_value(&mut self) -> Value {
        let value = fresh_local(self.refinements.len());
        self.refinements.push(value.clone());
        value
    }

    fn bind_parameter(&mut self, parameter_type: Value, value: Value, quantity: Quantity) {
        self.local_quantities.push(quantity);
        if let Some(usage) = &self.usage {
            usage.borrow_mut().push(Quantity::Erased);
        }
        self.local_types.push(parameter_type);
        self.environment.push(value);
    }

    /// `small_fields` is set for a constructor of data returning `Type`: every
    /// field must then be in `Type`, except the binders that stand for the
    /// family's parameters.
    fn check_signature(
        &self,
        signature: &Signature,
        small_fields: Option<&HashSet<usize>>,
    ) -> Result<(), CheckingError> {
        let mut scope = self.erased();
        for (position, parameter_type) in signature.parameter_types.iter().enumerate() {
            let universe = scope.type_universe(parameter_type)?;
            if small_fields.is_some_and(|parameters| !parameters.contains(&position))
                && matches!(universe, Value::Kind)
            {
                return Err(CheckingError::ConstructorFieldMustBeInType);
            }
            let parameter_type = scope
                .definitions
                .evaluate(parameter_type, &scope.environment)?;
            scope.push_parameter(parameter_type, Quantity::Many);
        }
        if signature.result != Term::Kind {
            scope.type_universe(&signature.result)?;
        }
        Ok(())
    }

    fn returns_a_value(&self, signature: &Signature) -> Result<bool, DeclarationCheckingError> {
        let mut scope = self.erased();
        let failed = |error| DeclarationCheckingError::Signature {
            name: signature.name.clone(),
            error,
        };
        for parameter_type in &signature.parameter_types {
            let parameter_type = scope
                .definitions
                .evaluate(parameter_type, &scope.environment)
                .map_err(|error| failed(error.into()))?;
            scope.push_parameter(parameter_type, Quantity::Many);
        }
        if signature.result == Term::Kind {
            return Ok(false);
        }
        Ok(matches!(
            scope.type_universe(&signature.result).map_err(failed)?,
            Value::Type
        ))
    }

    /// Each pair of overloads must be apart at some position, an argument
    /// or the result: both types there ground, and different. So a call's
    /// arguments and expected type pick at most one.
    fn check_overloads(
        &self,
        name: &str,
        members: &[String],
    ) -> Result<(), DeclarationCheckingError> {
        let types = members
            .iter()
            .map(|member| {
                self.overload_types(member)
                    .map_err(|error| DeclarationCheckingError::Signature {
                        name: member.clone(),
                        error,
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;
        for (first, first_types) in members.iter().zip(&types) {
            for (second, second_types) in members.iter().zip(&types) {
                if first >= second {
                    continue;
                }
                let apart = first_types
                    .iter()
                    .zip(second_types)
                    .any(|pair| matches!(pair, (Some(a), Some(b)) if a != b));
                if !apart {
                    return Err(DeclarationCheckingError::OverloadsClash {
                        name: name.to_owned(),
                        first: first.clone(),
                        second: second.clone(),
                    });
                }
            }
        }
        Ok(())
    }

    /// The type of each parameter of the function or constructor `name`,
    /// then its result's, in normal form where it is ground: no variable,
    /// and only `DATA`, constructors and literals, such as `List of (Text)`.
    fn overload_types(&self, name: &str) -> Result<Vec<Option<Term>>, CheckingError> {
        let (_, global_type) = self.globals.get(name).ok_or_else(|| {
            CheckingError::UnknownGlobal(Global {
                name: name.to_owned(),
                kind: GlobalKind::Function,
            })
        })?;
        let mut function_type = self.definitions.evaluate(global_type, &[])?;
        let mut level = self.refinements.len();
        let mut types = Vec::new();
        while let Value::FunctionType {
            parameter_type,
            result,
            ..
        } = function_type
        {
            types.push(self.ground(&parameter_type, level)?);
            function_type = self.definitions.instantiate(&result, fresh_local(level))?;
            level += 1;
        }
        types.push(self.ground(&function_type, level)?);
        Ok(types)
    }

    /// `value` in normal form, when it is ground.
    fn ground(&self, value: &Value, depth: usize) -> Result<Option<Term>, CheckingError> {
        let term = self.definitions.read_back(value, depth)?;
        Ok(is_ground(&term).then_some(term))
    }

    /// The one candidate the arguments' types pick, at each position where
    /// candidates are apart, and then the type the call is checked against.
    fn resolve_overload(
        &self,
        name: &str,
        candidates: &[Global],
        arguments: &[Term],
        expected: Option<&Value>,
    ) -> Result<Global, CheckingError> {
        let types = candidates
            .iter()
            .map(|candidate| self.overload_types(&candidate.name))
            .collect::<Result<Vec<_>, _>>()?;
        let depth = self.refinements.len();
        let mut given = Vec::new();
        for (position, argument) in arguments.iter().enumerate() {
            let mut apart: Vec<&Term> = Vec::new();
            for taken in types
                .iter()
                .filter_map(|types| types.get(position)?.as_ref())
            {
                if !apart.contains(&taken) {
                    apart.push(taken);
                }
            }
            // An implicit argument is worked out once an overload is
            // picked, so it can't help pick one.
            if apart.len() < 2 || matches!(argument, Term::Implicit { .. }) {
                given.push(None);
                continue;
            }
            let argument_type = self.synthesize_value(argument).map_err(|_| {
                CheckingError::OverloadArgumentNeedsType {
                    name: name.to_owned(),
                    position,
                }
            })?;
            given.push(Some(self.definitions.read_back(&argument_type, depth)?));
        }
        let fits = |types: &Vec<Option<Term>>, given: &[Option<Term>]| {
            given.iter().zip(types.iter()).all(|pair| match pair {
                (Some(given), Some(taken)) => given == taken,
                _ => true,
            })
        };
        let mut fitting: Vec<usize> = (0..candidates.len())
            .filter(|index| fits(&types[*index], &given))
            .collect();
        if fitting.len() > 1
            && let Some(expected) = expected
        {
            let expected = self.definitions.read_back(expected, depth)?;
            fitting.retain(|index| match types[*index].get(arguments.len()) {
                Some(Some(result)) => *result == expected,
                _ => true,
            });
        }
        match fitting.as_slice() {
            [chosen] => Ok(candidates[*chosen].clone()),
            [] => Err(CheckingError::NoOverloadFits {
                name: name.to_owned(),
                types: given
                    .iter()
                    .flatten()
                    .map(|given| format!("`{}`", term_text(given)))
                    .collect(),
            }),
            several => Err(CheckingError::AmbiguousOverload {
                name: name.to_owned(),
                candidates: several
                    .iter()
                    .map(|index| candidates[*index].name.clone())
                    .collect(),
            }),
        }
    }

    /// Picks the overload a call of `name` means, and records it.
    fn pick_overload(
        &self,
        id: crate::lowering::OverloadIdentifier,
        name: &str,
        candidates: &[Global],
        arguments: &[Term],
        expected: Option<&Value>,
    ) -> Result<Term, CheckingError> {
        let chosen = self.resolve_overload(name, candidates, arguments, expected)?;
        let previous = self.definitions.1.insert(id, chosen.clone());
        if previous.is_some_and(|previous| previous != chosen) {
            return Err(CheckingError::OverloadPickedTwice(name.to_owned()));
        }
        Ok(Term::Apply {
            function: Box::new(Term::Global(chosen)),
            arguments: arguments.to_vec(),
        })
    }

    fn type_universe(&self, term: &Term) -> Result<Value, CheckingError> {
        if self.usage.is_some() {
            return self.erased().type_universe(term);
        }
        if let Term::Match { subject, cases } = term {
            // An inline type-valued match has the same fixed universe as before.
            self.check_match(subject, cases, &Value::Type)?;
            return Ok(Value::Type);
        }
        match self.synthesize_value(term)? {
            universe @ (Value::Type | Value::Kind) => Ok(universe),
            _ => Err(CheckingError::TypeMismatch),
        }
    }

    fn check_value(&self, term: &Term, expected: &Value) -> Result<(), CheckingError> {
        if let Term::Located { span, term } = term {
            return self
                .check_value(term, expected)
                .map_err(|error| error.at(*span));
        }
        if matches!(expected, Value::Type) && self.usage.is_some() {
            return self.erased().check_value(term, expected);
        }
        let expected = self.refine(expected)?;
        if let Term::Function { body } = term {
            let Value::FunctionType {
                quantity,
                parameter_type,
                result,
            } = &expected
            else {
                return Err(CheckingError::ExpectedFunctionType);
            };
            let (scope, parameter) =
                self.under_parameter(parameter_type.as_ref().clone(), *quantity);
            scope.check_value(body, &self.definitions.instantiate(result, parameter)?)?;
            return scope.leave(self.local_types.len());
        }

        if let Term::Match { subject, cases } = term {
            return self.check_match(subject, cases, &expected);
        }

        // An implicit argument is the value its call worked out, read off
        // the type of an argument already checked, where the implicit's
        // declared type holds. So it isn't checked again: it may be stuck,
        // as a `MATCH` on a parameter, which can't be checked on its own.
        if let Term::Implicit { id } = term {
            return match self.definitions.3.contains(id) {
                true => Ok(()),
                false => Err(CheckingError::ImplicitNotFound),
            };
        }

        // `3` is an `Integer` where one is expected.
        if let Term::Natural(_) = term
            && is_global(&expected, super::INTEGER)
        {
            return Ok(());
        }

        // `[a, b]` is a `List of (item)` when each element is an `item`.
        if let Term::List(elements) = term {
            let Some((family, [item])) = index_unification::data_application(&expected) else {
                return Err(CheckingError::TypeMismatch);
            };
            if family.name != super::LIST {
                return Err(CheckingError::TypeMismatch);
            }
            for element in elements {
                self.check_argument(element, item, Quantity::Many)?;
            }
            return Ok(());
        }

        // A `{ }` value finds its fields in the record type expected.
        if let Term::Record { id, entries } = term
            && let Value::RecordType {
                environment,
                fields,
            } = &expected
        {
            return self.check_record(*id, entries, environment, fields);
        }

        // A record's values in its type's order, as a default reads back.
        if let Term::Fields(values) = term
            && let Value::RecordType {
                environment,
                fields,
            } = &expected
        {
            return self.check_fields(values, environment, fields);
        }

        // An overloaded call picks by the type it is checked against too.
        if let Term::Overloaded {
            id,
            name,
            candidates,
            arguments,
        } = term
        {
            let picked =
                self.erased()
                    .pick_overload(*id, name, candidates, arguments, Some(&expected))?;
            return self.check_value(&picked, &expected);
        }

        let actual = self.synthesize_value(term)?;
        self.check_same_type(term, &actual, &expected)
    }

    /// `term` has type `actual`, which must be the type expected.
    fn check_same_type(
        &self,
        term: &Term,
        actual: &Value,
        expected: &Value,
    ) -> Result<(), CheckingError> {
        let depth = self.refinements.len();
        let found = self.definitions.read_back(actual, depth)?;
        let expected = self.definitions.read_back(expected, depth)?;
        if found == expected {
            return Ok(());
        }
        let writable = super::writable;
        match (writable(&found), writable(&expected)) {
            (Some(found), Some(expected)) => Err(CheckingError::NotOfType {
                value: writable(term),
                found,
                expected,
            }),
            _ => Err(CheckingError::TypeMismatch),
        }
    }

    /// Work out a run of implicit arguments, the start of `arguments`, by
    /// matching the type of the parameter after them against the type of
    /// its argument, and record each by its id. An argument whose type is
    /// all there is to check gives that type, so it is found only once:
    /// finding it again at each call of a chain, `(a) then b₎ then c`,
    /// would take twice as long for each call added.
    fn solve_implicits(
        &self,
        function_type: &Value,
        arguments: &[Term],
    ) -> Result<Option<Value>, CheckingError> {
        let count = arguments
            .iter()
            .take_while(|argument| matches!(argument, Term::Implicit { .. }))
            .count();
        let explicit = arguments
            .get(count)
            .ok_or(CheckingError::ImplicitNotFound)?;
        let depth = self.refinements.len();
        let mut function_type = function_type.clone();
        for position in 0..count {
            let Value::FunctionType { result, .. } = function_type else {
                return Err(CheckingError::ExpectedFunctionType);
            };
            function_type = self
                .definitions
                .instantiate(&result, super::evaluation::fresh_local(depth + position))?;
        }
        let Value::FunctionType {
            quantity,
            parameter_type,
            ..
        } = function_type
        else {
            return Err(CheckingError::ExpectedFunctionType);
        };
        let mut found = None;
        let pattern = self.definitions.read_back(&parameter_type, depth + count)?;
        let actual = match self
            .erased()
            .lambda_type(explicit, &parameter_type, count)?
        {
            Some(actual) => actual,
            None => {
                let only_its_type = matches!(
                    explicit,
                    Term::Apply { .. } | Term::Local(_) | Term::Global(_)
                );
                let synthesized = if only_its_type && quantity != Quantity::Erased {
                    self.scaled(quantity, || self.synthesize_value(explicit))
                } else {
                    self.erased().synthesize_value(explicit)
                };
                let synthesized = synthesized.map_err(|error| match error.unlocated() {
                    CheckingError::FunctionNeedsExpectedType
                    | CheckingError::MatchNeedsExpectedType
                    | CheckingError::RecordNeedsType
                    | CheckingError::UnsupportedTerm => CheckingError::ImplicitNotFound,
                    _ => error,
                })?;
                let actual = self.definitions.read_back(&synthesized, depth)?;
                if only_its_type {
                    found = Some(synthesized);
                }
                super::implicit::shift(&actual, isize::try_from(count).unwrap_or(0), 0)
                    .ok_or(CheckingError::ImplicitNotFound)?
            }
        };
        let solved = super::implicit::solve(&pattern, &actual, count)
            .ok_or(CheckingError::ImplicitNotFound)?;
        for (argument, value) in arguments.iter().zip(solved) {
            let Term::Implicit { id } = argument else {
                continue;
            };
            // Found in the scope past the implicits; it can't mention them.
            // Its locals count the checker's levels; the call is evaluated
            // over its environment, so each must be a local bound there.
            let value = value
                .and_then(|value| {
                    super::implicit::shift(&value, -isize::try_from(count).unwrap_or(0), 0)
                })
                .and_then(|value| {
                    super::implicit::reindex(
                        &value,
                        &|index| {
                            let level = depth.checked_sub(index + 1)?;
                            let position = self.environment.iter().rposition(|bound| {
                                matches!(
                                    bound,
                                    Value::Neutral(super::Neutral::Local(found))
                                        if found.0 == level
                                )
                            })?;
                            Some(self.environment.len() - 1 - position)
                        },
                        0,
                    )
                })
                .ok_or(CheckingError::ImplicitNotFound)?;
            self.definitions.3.insert(*id, value);
        }
        Ok(found)
    }

    /// The type of `explicit`, when it is a `LAMBDA` given for a parameter
    /// of function type whose parameter's type is known: the body is
    /// synthesized with that type, and its type is the function's result,
    /// so `(| result : Type |)` in `(it : item) -> (| result : Type |)`
    /// is worked out. The type is in the scope past the `count` implicits
    /// being worked out, as the parameter's type is. `None` for any other
    /// argument.
    fn lambda_type(
        &self,
        explicit: &Term,
        parameter_type: &Value,
        count: usize,
    ) -> Result<Option<Term>, CheckingError> {
        let mut explicit = explicit;
        while let Term::Located { term, .. } = explicit {
            explicit = term;
        }
        let (
            Term::Function { body },
            Value::FunctionType {
                quantity,
                parameter_type,
                ..
            },
        ) = (explicit, parameter_type)
        else {
            return Ok(None);
        };
        let depth = self.refinements.len();
        let count_shift = isize::try_from(count).unwrap_or(0);
        // The parameter's type must be known: it can't name an implicit
        // being worked out.
        let domain = self.definitions.read_back(parameter_type, depth + count)?;
        if super::implicit::shift(&domain, -count_shift, 0).is_none() {
            return Err(CheckingError::ImplicitNotFound);
        }
        let (scope, _) = self.under_parameter(parameter_type.as_ref().clone(), *quantity);
        let result = scope
            .synthesize_value(body)
            .map_err(|_| CheckingError::ImplicitNotFound)?;
        // In scope of the `LAMBDA`'s parameter, then past the implicits.
        let result = self.definitions.read_back(&result, depth + 1)?;
        let result = super::implicit::shift(&result, count_shift, 1)
            .ok_or(CheckingError::ImplicitNotFound)?;
        Ok(Some(Term::FunctionType {
            quantity: *quantity,
            parameter_type: Box::new(domain),
            result: Box::new(result),
        }))
    }

    fn synthesize_value(&self, term: &Term) -> Result<Value, CheckingError> {
        match term {
            Term::Located { span, term } => {
                self.synthesize_value(term).map_err(|error| error.at(*span))
            }
            Term::Type => Ok(Value::Kind),
            Term::Kind => Err(CheckingError::KindHasNoType),
            Term::Local(index) => {
                let position = reverse_position(self.local_types.len(), index.0)
                    .ok_or(CheckingError::UnboundLocal(*index))?;
                self.use_local(position);
                self.refine(&self.local_types[position])
            }
            Term::Global(global) => {
                let Some((registered, global_type)) = self.globals.get(&global.name) else {
                    return Err(CheckingError::UnknownGlobal(global.clone()));
                };
                if registered != global {
                    return Err(CheckingError::UnknownGlobal(global.clone()));
                }
                Ok(self.definitions.evaluate(global_type, &[])?)
            }
            Term::FunctionType {
                parameter_type,
                result,
                ..
            } => {
                let parameter_universe = self.type_universe(parameter_type)?;
                let (scope, _) = self.erased().under_parameter(
                    self.definitions
                        .evaluate(parameter_type, &self.environment)?,
                    Quantity::Many,
                );
                let result_universe = scope.type_universe(result)?;
                if matches!(parameter_universe, Value::Kind) {
                    Ok(Value::Kind)
                } else {
                    Ok(result_universe)
                }
            }
            Term::Function { .. } => Err(CheckingError::FunctionNeedsExpectedType),
            Term::Apply {
                function,
                arguments,
            } => {
                let mut function_type = self.synthesize_value(function)?;
                let mut found = None;
                for (position, argument) in arguments.iter().enumerate() {
                    // Implicit arguments start here: work out each from the
                    // type of the argument after them.
                    if matches!(argument, Term::Implicit { .. })
                        && (position == 0
                            || !matches!(arguments[position - 1], Term::Implicit { .. }))
                    {
                        found = self.solve_implicits(&function_type, &arguments[position..])?;
                    }
                    let Value::FunctionType {
                        quantity,
                        parameter_type,
                        result,
                    } = function_type
                    else {
                        return Err(CheckingError::ExpectedFunctionType);
                    };
                    // Its type is known when it was needed for the implicits.
                    match (argument, found.take()) {
                        (Term::Implicit { .. }, still_ahead) => {
                            found = still_ahead;
                            self.check_argument(argument, &parameter_type, quantity)?;
                        }
                        (_, Some(actual)) => {
                            self.check_same_type(argument, &actual, &parameter_type)?;
                        }
                        (_, None) => self.check_argument(argument, &parameter_type, quantity)?,
                    }
                    function_type = self.definitions.instantiate(
                        &result,
                        self.definitions.evaluate(argument, &self.environment)?,
                    )?;
                }
                Ok(function_type)
            }
            Term::Match { .. } => Err(CheckingError::MatchNeedsExpectedType),
            Term::Overloaded {
                id,
                name,
                candidates,
                arguments,
            } => {
                let picked = self
                    .erased()
                    .pick_overload(*id, name, candidates, arguments, None)?;
                self.synthesize_value(&picked)
            }
            Term::List(_) => Err(CheckingError::UnsupportedTerm),
            Term::RecordType(fields) => self.record_universe(fields),
            Term::Record { id, entries } => self.synthesize_record(*id, entries),
            Term::Fields(_) => Err(CheckingError::RecordNeedsType),
            Term::Annotated { term, r#type } => {
                self.type_universe(r#type)?;
                let expected = self.definitions.evaluate(r#type, &self.environment)?;
                self.check_value(term, &expected)?;
                Ok(expected)
            }
            Term::Implicit { id } => {
                let solved = self
                    .definitions
                    .3
                    .get(id)
                    .ok_or(CheckingError::ImplicitNotFound)?;
                self.synthesize_value(&solved)
            }
            Term::Natural(_) => Ok(primitive_type(super::NATURAL)),
            Term::Integer(_) => Ok(primitive_type(super::INTEGER)),
            Term::Text(_) => Ok(primitive_type(super::TEXT)),
        }
    }
}

/// The type named `name` with no arguments, such as `Text`.
fn primitive_type(name: &str) -> Value {
    Value::Neutral(super::Neutral::Global(Global {
        name: name.to_owned(),
        kind: GlobalKind::Data,
    }))
}

/// The name of a type named without arguments, such as `Text`.
/// Whether a type in normal form is ground: built only from `Type`,
/// `DATA`, constructors and literals, with no variable or function call.
fn is_ground(term: &Term) -> bool {
    match term {
        Term::Type | Term::Natural(_) | Term::Integer(_) | Term::Text(_) => true,
        Term::Global(global) => global.kind != GlobalKind::Function,
        Term::Apply {
            function,
            arguments,
        } => is_ground(function) && arguments.iter().all(is_ground),
        Term::List(elements) | Term::Fields(elements) => elements.iter().all(is_ground),
        // A field's type naming an earlier field isn't ground.
        Term::RecordType(fields) => fields.iter().all(|field| {
            field.types.iter().all(is_ground) && field.default.iter().flatten().all(is_ground)
        }),
        _ => false,
    }
}

/// A ground type as written: `List of (Text)`.
fn term_text(term: &Term) -> String {
    match term {
        Term::Type => "Type".to_owned(),
        Term::Global(global) => global.name.clone(),
        Term::Apply {
            function,
            arguments,
        } => {
            let mut arguments = arguments.iter();
            term_text(function)
                .split(' ')
                .map(|word| match word {
                    "_" => arguments.next().map_or("_".to_owned(), |argument| {
                        format!("({})", term_text(argument))
                    }),
                    word => word.to_owned(),
                })
                .collect::<Vec<_>>()
                .join(" ")
        }
        Term::Natural(number) => number.to_string(),
        Term::Integer(number) => number.to_string(),
        Term::Text(text) => format!("{text:?}"),
        Term::RecordType(fields) => {
            let written: Vec<_> = fields
                .iter()
                .map(|field| {
                    let mut types = field.types.iter();
                    let mut slot = || {
                        types
                            .next()
                            .map_or("_".to_owned(), |slot| format!("({})", term_text(slot)))
                    };
                    field
                        .name
                        .split(' ')
                        .map(|word| if word == "_" { slot() } else { word.to_owned() })
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .collect();
            format!("RECORD {{ {} }}", written.join(", "))
        }
        _ => "an unwritten type".to_owned(),
    }
}

fn is_global(value: &Value, name: &str) -> bool {
    matches!(value, Value::Neutral(super::Neutral::Global(global))
        if global.kind == GlobalKind::Data && global.name == name)
}
