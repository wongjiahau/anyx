//! Kernel terms and the values used to evaluate them.

pub use crate::lowering::Quantity;
use crate::lowering::{self, BindingIdentifier, GlobalKind, OverloadIdentifier};
use std::fmt;

mod checking;
pub use checking::{
    CheckingError, DeclarationCheckingError, FunctionCheckingError, StatedProblem, TypeChecker,
};
mod data_checking;

/// For each constructor of a data family, the positions of its binders that
/// stand for the family's parameters rather than stored fields or indices.
pub fn parameter_binders(
    signature: &Signature,
    constructors: &[Signature],
) -> Vec<std::collections::HashSet<usize>> {
    data_checking::parameter_binders(signature, constructors)
}
mod evaluation;
mod implicit;
mod termination;
pub use evaluation::{
    EvaluationError, RecordLayout, RecordPatternLayout, RecordSlot, convertible, evaluate,
    normalize, read_back,
};

/// Distance from the innermost binder, which has index zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Index(pub usize);

/// Position from the outermost binder, which has level zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Level(pub usize);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Global {
    pub name: String,
    pub kind: GlobalKind,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub declarations: Vec<Declaration>,
    /// The functions a client may call, whose types can't mention what is
    /// `SERVER`.
    pub callable: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Declaration {
    Data {
        signature: Signature,
        constructors: Vec<Signature>,
    },
    Function {
        signature: Signature,
        body: Term,
    },
    /// A function without a body, an opaque constant for checking.
    Served {
        signature: Signature,
    },
    /// A type with no constructors that can't be matched on: a built-in
    /// one with literals, such as `Text`, or a `SERVER DATA`, whose values
    /// only the server makes. Its values can't prove that it is empty.
    Primitive {
        signature: Signature,
    },
    /// Functions sharing the name `name`, which must differ in a named
    /// parameter type at some position, so a call's arguments pick one.
    Overloads {
        name: String,
        members: Vec<String>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Signature {
    pub name: String,
    /// How often each parameter is used, in order. One past the end is
    /// `Many`, so a signature that marks none leaves this empty.
    pub quantities: Vec<Quantity>,
    /// Each annotation is in scope of the preceding parameters.
    pub parameter_types: Vec<Term>,
    /// The result and the declaration body are in scope of all parameters.
    pub result: Term,
}

impl Signature {
    /// How often the parameter at `position` is used.
    pub fn quantity(&self, position: usize) -> Quantity {
        self.quantities.get(position).copied().unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Term {
    Type,
    Kind,
    Local(Index),
    Global(Global),
    FunctionType {
        quantity: Quantity,
        parameter_type: Box<Term>,
        result: Box<Term>,
    },
    Function {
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
    /// A call of an overloaded name. Checking picks the one candidate whose
    /// named parameter types the arguments' types match, records it by `id`,
    /// and checks the call as an application of it. Picking only names the
    /// function: the application is checked as any other.
    Overloaded {
        id: OverloadIdentifier,
        name: String,
        candidates: Vec<Global>,
        arguments: Vec<Term>,
    },
    List(Vec<Term>),
    /// An argument a call doesn't write, `(| name : Type |)` in the callee's
    /// signature. Checking the call works it out from a later argument's
    /// type and records it by `id`.
    Implicit {
        id: OverloadIdentifier,
    },
    /// `(red : Colour)`: `term`, checked against `type`, which is then its
    /// type. It evaluates to `term`.
    Annotated {
        term: Box<Term>,
        r#type: Box<Term>,
    },
    /// A part of a config value and where it is written: evaluation looks
    /// through it, and a checking error inside it says where it is.
    Located {
        span: anyx::Span,
        term: Box<Term>,
    },
    /// A literal of the built-in `Natural`: `3` is `successor of (2)`.
    /// It is also an `Integer` where one is expected.
    Natural(u128),
    /// A negative literal of the built-in `Integer`, such as `-3`.
    Integer(i128),
    /// A literal of the built-in `Text`, such as `"src"`.
    Text(String),
    /// `RECORD { between (low : Natural) and (high : Natural),
    /// (order : Order = newest first) }`: a record type, its fields
    /// in order. Each slot's type, and each field's default, is in scope of
    /// every slot before it, so a field's type may depend on an earlier one.
    RecordType(Vec<RecordField>),
    /// A `{ }` value as written. Checking finds the field each entry fills,
    /// in the record type expected, or makes a record type of the entries
    /// when none is, and records how by `id`.
    Record {
        id: OverloadIdentifier,
        entries: Vec<RecordEntry>,
    },
    /// A record's values, one for each slot, in its type's order.
    Fields(Vec<Term>),
}

/// A field of a record type: its name, `between _ and _`, or `_` for one
/// written as its value alone; the type of each slot; and the values of a
/// default, one for each slot.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordField {
    pub name: String,
    pub types: Vec<Term>,
    pub default: Option<Vec<Term>>,
}

/// An entry of a `{ }` value or pattern: the field's name and what fills
/// each slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordEntry<T = Term> {
    pub name: String,
    pub values: Vec<T>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Case {
    pub pattern: Pattern,
    /// Pattern binders enter scope in left-to-right traversal order.
    pub result: Term,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pattern {
    Constructor {
        /// The name as written, `red`.
        name: String,
        /// The constructors it may be. Only one is a constructor of the
        /// type matched.
        candidates: Vec<String>,
        /// Where checking records the candidate found, when there are
        /// several.
        id: Option<OverloadIdentifier>,
        arguments: Vec<Pattern>,
    },
    Binding,
    /// `{ for (customer), (tier), ETC }`: entries in the record type's
    /// order. Without `ETC` (`rest`) every field must be written. Checking
    /// records, by `id`, the slot each written pattern takes apart.
    Record {
        id: OverloadIdentifier,
        entries: Vec<RecordEntry<Pattern>>,
        rest: bool,
    },
}

impl Pattern {
    /// How many locals the pattern binds.
    pub fn binding_count(&self) -> usize {
        match self {
            Pattern::Binding => 1,
            Pattern::Constructor { arguments, .. } => {
                arguments.iter().map(Pattern::binding_count).sum()
            }
            Pattern::Record { entries, .. } => Pattern::record_patterns(entries)
                .map(Pattern::binding_count)
                .sum(),
        }
    }

    /// The patterns an entry of a record pattern holds, in order.
    pub fn record_patterns(entries: &[RecordEntry<Pattern>]) -> impl Iterator<Item = &Pattern> {
        entries.iter().flat_map(|entry| &entry.values)
    }
}

#[derive(Clone, Debug)]
pub enum Value {
    Type,
    Kind,
    FunctionType {
        quantity: Quantity,
        parameter_type: Box<Value>,
        result: Closure,
    },
    Function(Closure),
    /// Its arguments are shared, so a copy of a value, as each call's
    /// environment makes, never copies the lists inside it.
    Constructor {
        global: Global,
        arguments: Values,
    },
    Neutral(Neutral),
    List(Items),
    /// Every closed `Natural` is kept as a number: `zero` evaluates to `0`
    /// and `successor of` a number to the next one. Matching peels one step.
    Natural(u128),
    Integer(i128),
    Text(String),
    /// A record type: its fields, closed over `environment` and the slots
    /// before each.
    RecordType {
        environment: Environment,
        fields: Vec<RecordField>,
    },
    /// A record: its values, one for each slot, in its type's order.
    Record(Vec<Value>),
}

/// The built-in `Natural`, the type of number literals.
pub const NATURAL: &str = "Natural";
/// The built-in `Integer`, which a number literal also fits.
pub const INTEGER: &str = "Integer";
/// The built-in `Text`, the type of text literals.
pub const TEXT: &str = "Text";
/// The built-in `Boolean`, the type of what `_ = _` says.
pub const BOOLEAN: &str = "Boolean";
pub const TRUE: &str = "true";
pub const FALSE: &str = "false";
/// Whether two texts are the same, character for character, computed when
/// both are literals. A built-in can't be overloaded, so `_ = _` is on
/// `Text` only, and a file can't declare it for its own types.
pub const TEXT_EQUALITY: &str = "_ = _";
/// How many bytes a text takes in UTF-8, computed on a literal.
pub const TEXT_BYTES: &str = "bytes in _";
/// The built-in `List of _`, the type of `[ ]` literals.
pub const LIST: &str = "List of _";
pub const EMPTY_LIST: &str = "empty list of _";
pub const LIST_CELL: &str = "list of _ starting _ then _";

/// The types the kernel declares before every document.
pub const BUILT_IN: [&str; 5] = [NATURAL, INTEGER, TEXT, LIST, BOOLEAN];

/// The kernel's own declarations, checked before every document.
///
/// - `Text` and `Integer` are primitives: they have literals and can't be
///   matched on.
/// - `Natural` and `List of _` are ordinary data types whose literals stand
///   for constructors.
/// - `Boolean` is an ordinary data type, `true` or `false`, which
///   `_ = _` answers in.
pub fn built_in_declarations() -> Vec<Declaration> {
    let data = |name: &str| Global {
        name: name.to_owned(),
        kind: GlobalKind::Data,
    };
    let list_of = |item: Term| Term::Apply {
        function: Box::new(Term::Global(data(LIST))),
        arguments: vec![item],
    };
    let primitive = |name: &str| Declaration::Primitive {
        signature: Signature {
            name: name.to_owned(),
            quantities: Vec::new(),
            parameter_types: Vec::new(),
            result: Term::Type,
        },
    };
    let natural = || Term::Global(data(NATURAL));
    let arithmetic = ARITHMETIC.map(|name| Declaration::Served {
        signature: Signature {
            name: name.to_owned(),
            quantities: Vec::new(),
            parameter_types: vec![natural(), natural()],
            result: natural(),
        },
    });
    let mut declarations = vec![
        primitive(TEXT),
        primitive(INTEGER),
        natural_declaration(),
        Declaration::Data {
            signature: Signature {
                name: LIST.to_owned(),
                quantities: Vec::new(),
                parameter_types: vec![Term::Type],
                result: Term::Type,
            },
            constructors: vec![
                // `empty list of (item : Type) : List of (item)`
                Signature {
                    name: EMPTY_LIST.to_owned(),
                    quantities: Vec::new(),
                    parameter_types: vec![Term::Type],
                    result: list_of(Term::Local(Index(0))),
                },
                // `list of (item : Type) starting (first : item)
                //  then (rest : List of (item)) : List of (item)`
                Signature {
                    name: LIST_CELL.to_owned(),
                    quantities: Vec::new(),
                    parameter_types: vec![
                        Term::Type,
                        Term::Local(Index(0)),
                        list_of(Term::Local(Index(1))),
                    ],
                    result: list_of(Term::Local(Index(2))),
                },
            ],
        },
    ];
    let boolean = || {
        Term::Global(Global {
            name: BOOLEAN.to_owned(),
            kind: GlobalKind::Data,
        })
    };
    declarations.push(Declaration::Data {
        signature: Signature {
            name: BOOLEAN.to_owned(),
            quantities: Vec::new(),
            parameter_types: Vec::new(),
            result: Term::Type,
        },
        constructors: [TRUE, FALSE]
            .map(|name| Signature {
                name: name.to_owned(),
                quantities: Vec::new(),
                parameter_types: Vec::new(),
                result: boolean(),
            })
            .to_vec(),
    });
    declarations.extend(arithmetic);
    let text = || Term::Global(data(TEXT));
    declarations.push(Declaration::Served {
        signature: Signature {
            name: TEXT_EQUALITY.to_owned(),
            quantities: Vec::new(),
            parameter_types: vec![text(), text()],
            result: boolean(),
        },
    });
    declarations.push(Declaration::Served {
        signature: Signature {
            name: TEXT_BYTES.to_owned(),
            quantities: Vec::new(),
            parameter_types: vec![text()],
            result: natural(),
        },
    });
    declarations
}
pub const ZERO: &str = "zero";
/// `m + n` and `m * n` on `Natural`, computed when both are literals.
pub const PLUS: &str = "_ + _";
pub const TIMES: &str = "_ * _";
/// `m <= n` on `Natural`: the prelude defines it by recursion, and the
/// kernel computes it in one step when both are literals, as Lean's kernel
/// computes `Nat.ble`. Both give the same answer.
pub const AT_MOST: &str = "_ <= _";
pub const ARITHMETIC: [&str; 2] = [PLUS, TIMES];
pub const SUCCESSOR: &str = "successor of _";

/// `DATA Natural : Type WITH [zero : Natural, successor of
/// (number : Natural) : Natural]`, checked before every document.
pub fn natural_declaration() -> Declaration {
    let natural = || {
        Term::Global(Global {
            name: NATURAL.to_owned(),
            kind: GlobalKind::Data,
        })
    };
    Declaration::Data {
        signature: Signature {
            name: NATURAL.to_owned(),
            quantities: Vec::new(),
            parameter_types: Vec::new(),
            result: Term::Type,
        },
        constructors: vec![
            Signature {
                name: ZERO.to_owned(),
                quantities: Vec::new(),
                parameter_types: Vec::new(),
                result: natural(),
            },
            Signature {
                name: SUCCESSOR.to_owned(),
                quantities: Vec::new(),
                parameter_types: vec![natural()],
                result: natural(),
            },
        ],
    }
}

/// The items of a `[ ]` literal's value, shared: the rest of a list after
/// its first item is the same items, one further on, not a copy.
#[derive(Clone, Debug)]
pub struct Items {
    all: Values,
    start: usize,
}

impl Items {
    /// The items after the first, sharing these.
    pub fn rest(&self) -> Items {
        Items {
            all: self.all.clone(),
            start: (self.start + 1).min(self.all.len()),
        }
    }
}

impl From<Vec<Value>> for Items {
    fn from(items: Vec<Value>) -> Items {
        Items {
            all: items.into(),
            start: 0,
        }
    }
}

impl std::ops::Deref for Items {
    type Target = [Value];
    fn deref(&self) -> &[Value] {
        &self.all[self.start..]
    }
}

/// Values shared between copies, freed without recursion: a list of a
/// million items is a million nested constructors, and freeing them one
/// inside another would overflow the stack.
#[derive(Clone, Debug)]
pub struct Values(std::rc::Rc<[Value]>);

impl From<Vec<Value>> for Values {
    fn from(values: Vec<Value>) -> Values {
        Values(values.into())
    }
}

impl std::ops::Deref for Values {
    type Target = [Value];
    fn deref(&self) -> &[Value] {
        &self.0
    }
}

impl Drop for Values {
    fn drop(&mut self) {
        let mut waiting = Vec::new();
        Values::take(self, &mut waiting);
        while let Some(mut value) = waiting.pop() {
            match &mut value {
                Value::Constructor { arguments, .. } => Values::take(arguments, &mut waiting),
                Value::List(items) => Values::take(&mut items.all, &mut waiting),
                Value::Neutral(Neutral::Apply { arguments, .. }) => {
                    Values::take(arguments, &mut waiting)
                }
                Value::Neutral(Neutral::Match {
                    environment,
                    subject,
                    ..
                }) => {
                    Values::take(environment, &mut waiting);
                    if let Some(subject) = std::rc::Rc::get_mut(subject) {
                        waiting.push(std::mem::replace(subject, Value::Type));
                    }
                }
                Value::Record(values) => waiting.append(values),
                Value::Function(closure) => waiting.append(&mut closure.environment),
                _ => {}
            }
            // `value` now holds nothing shared that only it holds.
        }
    }
}

impl Values {
    /// Moves out the values only `values` holds, to free them in turn.
    fn take(values: &mut Values, waiting: &mut Vec<Value>) {
        if let Some(values) = std::rc::Rc::get_mut(&mut values.0) {
            waiting.extend(
                values
                    .iter_mut()
                    .map(|value| std::mem::replace(value, Value::Type)),
            );
        }
    }
}

impl Value {
    /// A constructor applied to its arguments, with a closed `Natural` kept
    /// as a number, so `zero` and `0` are the same value.
    pub fn constructor(global: Global, arguments: Vec<Value>) -> Value {
        match (global.name.as_str(), arguments.as_slice()) {
            (ZERO, []) => Value::Natural(0),
            (SUCCESSOR, [Value::Natural(number)]) if *number < u128::MAX => {
                Value::Natural(number + 1)
            }
            _ => Value::Constructor {
                global,
                arguments: arguments.into(),
            },
        }
    }

    /// A number as the constructor it stands for: `0` is `zero`, `n + 1`
    /// is `successor of (n)`. Any other value is unchanged.
    pub fn peeled(&self) -> std::borrow::Cow<'_, Value> {
        let constructor = |name: &str, arguments: Vec<Value>| Value::Constructor {
            global: Global {
                name: name.to_owned(),
                kind: GlobalKind::Constructor,
            },
            arguments: arguments.into(),
        };
        match self {
            Value::Natural(0) => std::borrow::Cow::Owned(constructor(ZERO, Vec::new())),
            Value::Natural(number) => {
                std::borrow::Cow::Owned(constructor(SUCCESSOR, vec![Value::Natural(number - 1)]))
            }
            _ => std::borrow::Cow::Borrowed(self),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Closure {
    pub environment: Environment,
    /// The closure's parameter is index zero in this term.
    pub body: Box<Term>,
}

/// Captured values in outermost-to-innermost order.
pub type Environment = Vec<Value>;

/// A reference or elimination whose evaluation is blocked.
#[derive(Clone, Debug)]
///
/// Its parts are shared, as a constructor's arguments are, so copying a
/// blocked call never copies the values it holds.
pub enum Neutral {
    Local(Level),
    Global(Global),
    Apply {
        function: std::rc::Rc<Neutral>,
        arguments: Values,
    },
    Match {
        subject: std::rc::Rc<Value>,
        cases: std::rc::Rc<[Case]>,
        environment: Values,
    },
}

/// A local reference to a binding that is absent from the current scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnboundLocal(pub BindingIdentifier);

impl fmt::Display for UnboundLocal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "local binding {:?} is out of scope", self.0)
    }
}

impl std::error::Error for UnboundLocal {}

impl TryFrom<&lowering::Document> for Document {
    type Error = UnboundLocal;

    fn try_from(document: &lowering::Document) -> Result<Self, Self::Error> {
        let mut declarations = Vec::new();
        for declaration in &document.declarations {
            let mut scope = Scope::default();
            declarations.push(match declaration {
                lowering::Declaration::Data {
                    signature,
                    constructors,
                    ..
                } => Declaration::Data {
                    signature: scope.signature(signature)?,
                    constructors: constructors
                        .iter()
                        .map(|constructor| Scope::default().signature(constructor))
                        .collect::<Result<_, _>>()?,
                },
                lowering::Declaration::Function { signature, body } => Declaration::Function {
                    signature: scope.signature(signature)?,
                    body: scope.term(body)?,
                },
                lowering::Declaration::Served { signature } => Declaration::Served {
                    signature: scope.signature(signature)?,
                },
                lowering::Declaration::ServerData { signature } => Declaration::Primitive {
                    signature: scope.signature(signature)?,
                },
                lowering::Declaration::Overloads { name, members } => Declaration::Overloads {
                    name: name.clone(),
                    members: members.clone(),
                },
            });
        }
        Ok(Self {
            declarations,
            callable: document.callable.clone(),
        })
    }
}

impl TryFrom<&lowering::Term> for Term {
    type Error = UnboundLocal;

    fn try_from(term: &lowering::Term) -> Result<Self, Self::Error> {
        Scope::default().term(term)
    }
}

#[derive(Default)]
struct Scope {
    bindings: Vec<BindingIdentifier>,
}

impl Scope {
    fn signature(&mut self, signature: &lowering::Signature) -> Result<Signature, UnboundLocal> {
        let mut parameter_types = Vec::new();
        let mut quantities = Vec::new();
        for parameter in &signature.parameters {
            quantities.push(parameter.quantity);
            parameter_types.push(self.term(&parameter.annotation)?);
            self.bindings.push(parameter.binding.identifier);
        }
        Ok(Signature {
            name: signature.name.clone(),
            quantities,
            parameter_types,
            result: self.term(&signature.result)?,
        })
    }

    fn term(&mut self, term: &lowering::Term) -> Result<Term, UnboundLocal> {
        Ok(match term {
            lowering::Term::Type => Term::Type,
            lowering::Term::Kind => Term::Kind,
            lowering::Term::Local(binding) => Term::Local(
                self.bindings
                    .iter()
                    .rev()
                    .position(|in_scope| in_scope == binding)
                    .map(Index)
                    .ok_or(UnboundLocal(*binding))?,
            ),
            lowering::Term::Global { name, kind } => Term::Global(Global {
                name: name.clone(),
                kind: *kind,
            }),
            lowering::Term::FunctionType { parameter, result } => Term::FunctionType {
                quantity: parameter.quantity,
                parameter_type: Box::new(self.term(&parameter.annotation)?),
                result: self.under_binding(parameter.binding.identifier, result)?,
            },
            lowering::Term::Function { parameter, body } => Term::Function {
                body: self.under_binding(parameter.identifier, body)?,
            },
            lowering::Term::Apply {
                function,
                arguments,
            } => Term::Apply {
                function: Box::new(self.term(function)?),
                arguments: self.terms(arguments)?,
            },
            lowering::Term::Match { subject, cases } => Term::Match {
                subject: Box::new(self.term(subject)?),
                cases: cases
                    .iter()
                    .map(|case| self.case(case))
                    .collect::<Result<_, _>>()?,
            },
            lowering::Term::Overloaded {
                id,
                name,
                candidates,
                arguments,
            } => Term::Overloaded {
                id: *id,
                name: name.clone(),
                candidates: candidates
                    .iter()
                    .map(|(candidate, kind)| Global {
                        name: candidate.clone(),
                        kind: *kind,
                    })
                    .collect(),
                arguments: self.terms(arguments)?,
            },
            lowering::Term::List(elements) => Term::List(self.terms(elements)?),
            lowering::Term::RecordType(fields) => {
                let scope_start = self.bindings.len();
                let mut converted = Vec::new();
                for field in fields {
                    // A default is in scope of the slots before its field.
                    let default = field
                        .default
                        .as_ref()
                        .map(|values| self.terms(values))
                        .transpose()?;
                    let mut types = Vec::new();
                    for slot in &field.slots {
                        types.push(self.term(&slot.annotation)?);
                        self.bindings.push(slot.binding.identifier);
                    }
                    converted.push(RecordField {
                        name: field.name.clone(),
                        types,
                        default,
                    });
                }
                self.bindings.truncate(scope_start);
                Term::RecordType(converted)
            }
            lowering::Term::Record { id, entries } => Term::Record {
                id: *id,
                entries: entries
                    .iter()
                    .map(|entry| {
                        Ok(RecordEntry {
                            name: entry.name.clone(),
                            values: self.terms(&entry.values)?,
                        })
                    })
                    .collect::<Result<_, UnboundLocal>>()?,
            },
            lowering::Term::Annotated { term, r#type } => Term::Annotated {
                term: Box::new(self.term(term)?),
                r#type: Box::new(self.term(r#type)?),
            },
            lowering::Term::Located { span, term } => Term::Located {
                span: *span,
                term: Box::new(self.term(term)?),
            },
            lowering::Term::Implicit { id } => Term::Implicit { id: *id },
            lowering::Term::Natural(number) => Term::Natural(*number),
            lowering::Term::Integer(number) => Term::Integer(*number),
            lowering::Term::Text(text) => Term::Text(text.clone()),
        })
    }

    fn terms(&mut self, terms: &[lowering::Term]) -> Result<Vec<Term>, UnboundLocal> {
        terms.iter().map(|term| self.term(term)).collect()
    }

    fn under_binding(
        &mut self,
        binding: BindingIdentifier,
        term: &lowering::Term,
    ) -> Result<Box<Term>, UnboundLocal> {
        self.bindings.push(binding);
        let result = self.term(term).map(Box::new);
        self.bindings.pop();
        result
    }

    fn case(&mut self, case: &lowering::Case) -> Result<Case, UnboundLocal> {
        let scope_start = self.bindings.len();
        let pattern = self.pattern(&case.pattern);
        let result = self.term(&case.result);
        self.bindings.truncate(scope_start);
        Ok(Case {
            pattern,
            result: result?,
        })
    }

    fn pattern(&mut self, pattern: &lowering::Pattern) -> Pattern {
        match pattern {
            lowering::Pattern::Constructor {
                name,
                candidates,
                id,
                arguments,
            } => Pattern::Constructor {
                name: name.clone(),
                candidates: candidates.clone(),
                id: *id,
                arguments: arguments
                    .iter()
                    .map(|argument| self.pattern(argument))
                    .collect(),
            },
            lowering::Pattern::Binding(binding) => {
                self.bindings.push(binding.identifier);
                Pattern::Binding
            }
            lowering::Pattern::Record { id, entries, rest } => Pattern::Record {
                id: *id,
                entries: entries
                    .iter()
                    .map(|entry| RecordEntry {
                        name: entry.name.clone(),
                        values: entry
                            .values
                            .iter()
                            .map(|pattern| self.pattern(pattern))
                            .collect(),
                    })
                    .collect(),
                rest: *rest,
            },
        }
    }
}

/// A closed value as written: `"X" is not a part`, `[1, 2]`. A call's
/// argument is in parentheses when it is a call with arguments itself.
pub fn written(term: &Term) -> String {
    if let Some(items) = list_items(term) {
        let items: Vec<_> = items.into_iter().map(written).collect();
        return format!("[{}]", items.join(", "));
    }
    match term {
        Term::Global(global) => written_name(&global.name),
        Term::Apply {
            function,
            arguments,
        } => {
            let Term::Global(global) = function.as_ref() else {
                return "_".to_owned();
            };
            let mut arguments = arguments.iter();
            written_name(&global.name)
                .split(' ')
                .map(
                    |word| match (word, if word == "_" { arguments.next() } else { None }) {
                        ("_", Some(argument)) => {
                            let text = written(argument);
                            // Words in a slot go in parentheses, so they
                            // don't join the words around it.
                            if matches!(argument, Term::Apply { .. } | Term::Global(_))
                                && list_items(argument).is_none()
                            {
                                format!("({text})")
                            } else {
                                text
                            }
                        }
                        (word, _) => word.to_owned(),
                    },
                )
                .collect::<Vec<_>>()
                .join(" ")
        }
        Term::Natural(number) => number.to_string(),
        Term::Integer(number) => number.to_string(),
        Term::Text(text) => format!("{text:?}"),
        _ => "_".to_owned(),
    }
}

/// `term` as [`written`] writes it, when every part of it can be: a
/// local, a function or a `MATCH` can't.
pub fn writable(term: &Term) -> Option<String> {
    fn whole(term: &Term) -> bool {
        if let Some(items) = list_items(term) {
            return items.into_iter().all(whole);
        }
        match term {
            Term::Global(_) | Term::Natural(_) | Term::Integer(_) | Term::Text(_) => true,
            Term::Apply {
                function,
                arguments,
            } => matches!(function.as_ref(), Term::Global(_)) && arguments.iter().all(whole),
            _ => false,
        }
    }
    whole(term).then(|| written(term))
}

/// A name as written: an overload's own name, `could not convert (Text) :
/// Part`, without its types.
fn written_name(name: &str) -> String {
    let name = name.rsplit_once(" : ").map_or(name, |(own, _)| own);
    let mut written = String::new();
    let mut depth = 0;
    for character in name.chars() {
        match character {
            '(' => {
                if depth == 0 {
                    written.push('_');
                }
                depth += 1;
            }
            ')' => depth -= 1,
            character if depth == 0 => written.push(character),
            _ => {}
        }
    }
    written
}

/// The items of a closed list: a `[ ]` literal or the list constructors.
pub fn list_items(term: &Term) -> Option<Vec<&Term>> {
    match term {
        Term::List(items) => Some(items.iter().collect()),
        Term::Apply {
            function,
            arguments,
        } => match (function.as_ref(), arguments.as_slice()) {
            (Term::Global(global), [_]) if global.name == EMPTY_LIST => Some(Vec::new()),
            (Term::Global(global), [_, first, rest]) if global.name == LIST_CELL => {
                let mut items = vec![first];
                items.extend(list_items(rest)?);
                Some(items)
            }
            _ => None,
        },
        _ => None,
    }
}
