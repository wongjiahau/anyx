//! What the generators read from a checked schema: its data types, its
//! served functions and its bodied functions, with every type normalized.
//!
//! The rules are about the core's own constructs, never about what a schema
//! means by them:
//!
//! - A family's parameters become generic parameters and its indices are
//!   dropped, because indices only constrain which values fit.
//! - A binder of `Type` is erased: types don't exist at run time.
//! - A `SERVER DATA` is opaque: the server chooses its representation.
//! - A `CALLABLE` function is an entry point, which a client calls.
//! - A function with a parameter of an indexed family is split into one
//!   case per constructor of that family. Fixing the constructor solves the
//!   parameters its indices mention, and a parameter whose type then fits
//!   exactly one constructor is replaced by that constructor's fields.

use crate::Error;
use anyx_core::kernel::{self, Index, Term, TypeChecker};
use anyx_core::lowering::{self, GlobalKind};
use std::collections::HashMap;

/// A type the generated code can spell.
#[derive(Clone, Debug, PartialEq)]
pub enum Ty {
    Primitive(Primitive),
    List(Box<Ty>),
    Optional(Box<Ty>),
    Data {
        name: String,
        arguments: Vec<Ty>,
    },
    /// A generic parameter of the data type being declared.
    Variable(String),
    Opaque(String),
    /// A type that is only known at run time, such as a solved index.
    Erased,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Primitive {
    Text,
    Integer,
    /// The kernel's built-in `Natural`, sent as a number.
    Natural,
    Instant,
    Duration,
    Boolean,
    Nothing,
    Never,
}

/// The prelude: data types every target has its own spelling of.
fn primitive(name: &str) -> Option<Primitive> {
    Some(match name {
        "Text" => Primitive::Text,
        "Integer" => Primitive::Integer,
        "Natural" => Primitive::Natural,
        "Instant" => Primitive::Instant,
        "Duration" => Primitive::Duration,
        "Boolean" => Primitive::Boolean,
        "Nothing" => Primitive::Nothing,
        "Never" => Primitive::Never,
        _ => return None,
    })
}

/// The prelude's time types, records the targets spell as their own.
fn time_primitive(constructor: &str) -> Option<Primitive> {
    match constructor {
        "instant _" => Some(Primitive::Instant),
        "duration _" => Some(Primitive::Duration),
        _ => None,
    }
}

const LIST: &str = "List of _";
const OPTIONAL: &str = "Optional _";

pub(crate) fn is_prelude(name: &str) -> bool {
    primitive(name).is_some() || name == LIST || name == OPTIONAL
}

pub struct Data {
    pub name: String,
    /// The names of the generic parameters, one per parameter of `Type`.
    pub generics: Vec<String>,
    /// The family positions those generics stand for.
    generic_positions: Vec<usize>,
    /// Whether some argument of the family varies between constructors.
    pub indexed: bool,
    pub opaque: bool,
    /// Written as a `RECORD`: sent as its fields alone, without `kind`.
    pub record: bool,
    pub constructors: Vec<Constructor>,
    /// The opaque types a field mentions, which the type is generic over.
    pub opaque_fields: Vec<String>,
}

pub struct Constructor {
    /// The kernel's name: its own name when it is overloaded,
    /// `red : Colour`.
    pub name: String,
    /// The name as written, `red`.
    pub written: String,
    pub data: String,
    pub binders: Vec<Binder>,
    /// The family's arguments in the constructor's result, normalized, in
    /// scope of the binders.
    result_arguments: Vec<Term>,
}

pub struct Binder {
    pub name: String,
    /// `None` for an erased binder of `Type`.
    pub ty: Option<Ty>,
    /// The binder's type, in scope of the binders before it.
    pub(crate) kernel_type: Term,
}

impl Constructor {
    pub fn fields(&self) -> impl Iterator<Item = (&str, &Ty)> {
        self.binders
            .iter()
            .filter_map(|binder| Some((binder.name.as_str(), binder.ty.as_ref()?)))
    }

    /// The fields a config's value holds: not erased, and not only checked.
    pub fn data_fields(&self) -> impl Iterator<Item = (&str, &Ty)> {
        self.binders
            .iter()
            .enumerate()
            .filter(|(position, _)| !self.checked_only(*position))
            .filter_map(|(_, binder)| Some((binder.name.as_str(), binder.ty.as_ref()?)))
    }

    pub fn erased(&self, position: usize) -> bool {
        self.binders[position].ty.is_none()
    }

    /// Whether the field at `position` is only checked, never data: its
    /// type depends on another field's value, as a constraint's does, so
    /// the checker has proved it and Rust can't spell it.
    pub fn checked_only(&self, position: usize) -> bool {
        let names_a_value = |index: usize| {
            position
                .checked_sub(index + 1)
                .is_some_and(|earlier| self.binders[earlier].ty.is_some())
        };
        self.binders[position]
            .ty
            .as_ref()
            .is_some_and(mentions_erased)
            || names_local(&self.binders[position].kernel_type, 0, &names_a_value)
    }

    /// The constructor's name without the words that lead from a slot of
    /// `Type` to the next slot: `Answered` for `answered _ or _ with _`.
    pub fn variant(&self) -> String {
        crate::names::pascal_case(&self.kind())
    }

    /// The constructor's words as JSON names it under `kind`, without slots.
    /// A constructor of slots only, `_ _`, is named by its fields' binders,
    /// as `display kind` for `(display) (kind)`.
    pub fn kind(&self) -> String {
        let mut words = Vec::new();
        let mut slot = 0;
        let mut skipping = false;
        for word in self.written.split_whitespace() {
            if word == "_" {
                skipping = self
                    .binders
                    .get(slot)
                    .is_some_and(|binder| binder.ty.is_none());
                slot += 1;
            } else if !skipping {
                words.push(word);
            }
        }
        if words.is_empty() {
            return self
                .fields()
                .map(|(name, _)| name)
                .collect::<Vec<_>>()
                .join(" ");
        }
        words.join(" ")
    }
}

pub struct Parameter {
    pub name: String,
    pub erased: bool,
    pub(crate) kernel_type: Term,
}

pub struct Function {
    pub name: String,
    pub parameters: Vec<Parameter>,
    pub(crate) result: Term,
    /// `None` for a served function.
    pub body: Option<lowering::Term>,
    /// The parameter bindings, for naming locals in the body.
    pub bindings: Vec<lowering::BindingIdentifier>,
    pub split: Option<Split>,
    /// A `CALLABLE` function that isn't split: an operation, one client
    /// method whose types are concrete.
    pub operation: Option<Operation>,
    /// The body as the kernel holds it, in scope of the parameters.
    pub kernel_body: Option<Term>,
    /// A `SERVER` function split on a parameter whose value its types
    /// depend on: one server method per constructor.
    pub served_cases: Option<ServedCases>,
    /// A `SERVER` function whose types depend on arguments no constructor
    /// split fixes: each operation's call gets its own server method.
    pub per_use: bool,
}

pub struct ServedCases {
    pub position: usize,
    pub cases: Vec<ServedCase>,
}

pub struct ServedCase {
    pub constructor: String,
    /// The other parameters, by position, and their types.
    pub parameters: Vec<(usize, Ty)>,
    pub result: Ty,
}

/// An operation's parameters, by position, and result.
pub struct Operation {
    pub parameters: Vec<(usize, Ty)>,
    pub result: Ty,
}

/// One case of a function per constructor of the parameter at `position`.
pub struct Split {
    pub position: usize,
    pub data: String,
    pub cases: Vec<Case>,
}

pub struct Case {
    pub constructor: String,
    /// Each parameter's value once the constructor is fixed, when an index
    /// decides it.
    pub solved: Vec<Option<Term>>,
    pub parameters: Vec<Argument>,
    pub result: Ty,
}

/// What becomes of each parameter once the constructor is fixed.
pub enum Argument {
    Erased,
    /// Its value follows from the constructor.
    Solved(Term),
    /// The split parameter: the constructor's fields.
    Split,
    /// Its type fits one constructor: that constructor's fields.
    Collapsed {
        constructor: String,
        fields: Vec<(String, Ty)>,
    },
    Plain {
        ty: Ty,
        /// The constructors that fit, when the type is an indexed family.
        fitting: Option<Vec<String>>,
    },
}

pub struct Schema {
    pub(crate) checker: TypeChecker,
    pub datas: Vec<Data>,
    pub functions: Vec<Function>,
    data_index: HashMap<String, usize>,
    constructor_index: HashMap<String, (usize, usize)>,
    /// Each record type a `RECORD` names, normalized, with the name of the
    /// constructor that makes it. Two names of one record type spell it by
    /// the first, in file order.
    records: Vec<(Term, String)>,
    docs: lowering::Docs,
    callable: Vec<String>,
    /// The type `ROOT` names, normalized, when the schema has one: what a
    /// config file of it holds.
    pub root: Option<Term>,
}

/// The constructor a generator gives the record type `Name : Type = ⁽RECORD {...}`
/// names: its words, then a slot for each of its fields' slots.
/// `File summary` with four fields is `file summary _ _ _ _`.
pub fn record_constructor_name(record: &str, slots: usize) -> String {
    let words: Vec<&str> = record
        .split_whitespace()
        .filter(|word| *word != "_")
        .collect();
    let mut name = words.join(" ").to_lowercase();
    for _ in 0..slots {
        name.push_str(" _");
    }
    name
}

impl Schema {
    /// The doc of a type, constructor or function, by the kernel's name.
    pub fn doc(&self, name: &str) -> Option<&str> {
        self.docs.declarations.get(name).map(String::as_str)
    }

    /// The doc of a record's field, by the record and the field's binder.
    pub fn field_doc(&self, record: &str, binder: &str) -> Option<&str> {
        self.docs
            .fields
            .get(&(record.to_owned(), binder.to_owned()))
            .map(String::as_str)
    }

    pub fn data(&self, name: &str) -> &Data {
        &self.datas[self.data_index[name]]
    }

    /// The constructor of a normalized record type, by the first `RECORD`
    /// that names it.
    pub fn record_constructor(&self, record_type: &Term) -> Result<&str, String> {
        self.records
            .iter()
            .find(|(named, _)| named == record_type)
            .map(|(_, constructor)| constructor.as_str())
            .ok_or_else(|| {
                "a record type no `RECORD` names has no spelling: name it with `Name : Type = ⁽RECORD {...}`"
                    .to_owned()
            })
    }

    /// The type of each slot of a normalized record type, in scope of the
    /// slots before it.
    pub fn record_slot_types(record_type: &Term) -> Vec<&Term> {
        match record_type {
            Term::RecordType(fields) => fields.iter().flat_map(|field| &field.types).collect(),
            _ => Vec::new(),
        }
    }

    pub fn constructor(&self, name: &str) -> &Constructor {
        let (data, constructor) = self.constructor_index[name];
        &self.datas[data].constructors[constructor]
    }

    pub fn function(&self, name: &str) -> Option<&Function> {
        self.functions.iter().find(|function| function.name == name)
    }

    pub fn served(&self) -> impl Iterator<Item = &Function> {
        self.functions
            .iter()
            .filter(|function| function.body.is_none())
    }

    /// Bodied functions whose results are values, not types.
    pub fn bodied(&self) -> impl Iterator<Item = &Function> {
        self.functions
            .iter()
            .filter(|function| function.body.is_some())
    }

    /// The `CALLABLE` functions: those a client calls.
    pub fn entries(&self) -> impl Iterator<Item = &Function> {
        self.bodied()
            .filter(|function| self.callable.contains(&function.name))
    }
}

pub(crate) fn build(
    checker: TypeChecker,
    kernel: &kernel::Document,
    lowered: &lowering::Document,
) -> Result<Schema, Error> {
    let mut schema = Schema {
        checker,
        datas: Vec::new(),
        functions: Vec::new(),
        data_index: HashMap::new(),
        constructor_index: HashMap::new(),
        records: Vec::new(),
        docs: lowered.docs.clone(),
        callable: lowered.callable.clone(),
        root: None,
    };

    // How each overload is written: `red` for `red : Colour`.
    let written: HashMap<&str, &str> = lowered
        .declarations
        .iter()
        .flat_map(|declaration| match declaration {
            lowering::Declaration::Overloads { name, members } => members
                .iter()
                .map(|member| (member.as_str(), name.as_str()))
                .collect(),
            _ => Vec::new(),
        })
        .collect();

    // The shape of each data type comes first, so field types can name any.
    let mut pending = Vec::new();
    let mut records = Vec::new();
    let (no_constructors, no_lowered) = (Vec::new(), Vec::new());
    for (declaration, lowered) in kernel.declarations.iter().zip(&lowered.declarations) {
        if let (
            kernel::Declaration::Primitive { signature },
            lowering::Declaration::ServerData { .. },
        ) = (declaration, lowered)
        {
            if !signature.parameter_types.is_empty() {
                return Err(Error::new(format!(
                    "`{}`: a `SERVER DATA` with parameters has no spelling yet",
                    signature.name
                )));
            }
            schema
                .data_index
                .insert(signature.name.clone(), schema.datas.len());
            schema.datas.push(Data {
                name: signature.name.clone(),
                generics: Vec::new(),
                generic_positions: Vec::new(),
                indexed: false,
                opaque: true,
                record: false,
                constructors: Vec::new(),
                opaque_fields: Vec::new(),
            });
            pending.push((&no_constructors, &no_lowered, Vec::new()));
            continue;
        }
        // `Name : Type = ⁽RECORD {...}`: a struct, for the first name of its type.
        if let (
            kernel::Declaration::Function { signature, body },
            lowering::Declaration::Function {
                body: lowering::Term::RecordType(lowered_fields),
                ..
            },
        ) = (declaration, lowered)
        {
            if !signature.parameter_types.is_empty() {
                continue;
            }
            let record_type = schema
                .checker
                .normalize(body)
                .map_err(|error| Error::new(format!("`{}`: {error}", signature.name)))?;
            if schema
                .records
                .iter()
                .any(|(named, _)| *named == record_type)
            {
                continue;
            }
            let slots = Schema::record_slot_types(&record_type).len();
            let constructor = record_constructor_name(&signature.name, slots);
            schema
                .records
                .push((record_type.clone(), constructor.clone()));
            // The prelude's time types are the target's own.
            if primitive(&signature.name).is_some() {
                continue;
            }
            schema
                .data_index
                .insert(signature.name.clone(), schema.datas.len());
            schema
                .constructor_index
                .insert(constructor.clone(), (schema.datas.len(), 0));
            schema.datas.push(Data {
                name: signature.name.clone(),
                generics: Vec::new(),
                generic_positions: Vec::new(),
                indexed: false,
                opaque: false,
                record: true,
                constructors: Vec::new(),
                opaque_fields: Vec::new(),
            });
            records.push((
                schema.datas.len() - 1,
                constructor,
                record_type,
                lowered_fields
                    .iter()
                    .flat_map(|field| &field.slots)
                    .map(|slot| slot.binding.name.clone().unwrap_or_default())
                    .collect::<Vec<_>>(),
            ));
            // Its constructor is built below, from the record type.
            pending.push((&no_constructors, &no_lowered, Vec::new()));
            continue;
        }
        let (
            kernel::Declaration::Data {
                signature,
                constructors,
            },
            lowering::Declaration::Data {
                signature: lowered_signature,
                constructors: lowered_constructors,
                ..
            },
        ) = (declaration, lowered)
        else {
            continue;
        };
        let arity = signature.parameter_types.len();
        let mut results = Vec::new();
        for constructor in constructors {
            let environment = vec![None; constructor.parameter_types.len()];
            let result = schema
                .checker
                .normalize_in(&constructor.result, &environment)
                .map_err(|error| Error::new(format!("`{}`: {error}", constructor.name)))?;
            results.push(spine(&result).1);
        }
        let binders = kernel::parameter_binders(signature, constructors);
        let mut generics = Vec::new();
        let mut generic_positions = Vec::new();
        let mut indexed = false;
        for position in 0..arity {
            let uniform = constructors.iter().enumerate().all(|(index, constructor)| {
                matches!(results[index].get(position), Some(Term::Local(Index(local)))
                    if binders[index].contains(&(constructor.parameter_types.len() - 1 - local)))
            });
            if uniform && signature.parameter_types[position] == Term::Type {
                generics.push(crate::names::pascal_case(
                    lowered_signature.parameters[position]
                        .binding
                        .name
                        .as_deref()
                        .unwrap_or("item"),
                ));
                generic_positions.push(position);
            } else if !uniform {
                indexed = true;
            }
        }
        schema
            .data_index
            .insert(signature.name.clone(), schema.datas.len());
        for (position, constructor) in constructors.iter().enumerate() {
            schema
                .constructor_index
                .insert(constructor.name.clone(), (schema.datas.len(), position));
        }
        schema.datas.push(Data {
            name: signature.name.clone(),
            generics,
            generic_positions,
            indexed,
            opaque: false,
            record: false,
            constructors: Vec::new(),
            opaque_fields: Vec::new(),
        });
        pending.push((constructors, lowered_constructors, results));
    }

    for (data, (constructors, lowered_constructors, results)) in pending.into_iter().enumerate() {
        let mut built = Vec::new();
        for ((constructor, lowered), result_arguments) in
            constructors.iter().zip(lowered_constructors).zip(results)
        {
            // Which family parameter each binder passes, if any.
            let mut generic_of = HashMap::new();
            let depth = constructor.parameter_types.len();
            for (generic, position) in schema.datas[data]
                .generics
                .iter()
                .zip(&schema.datas[data].generic_positions)
            {
                if let Some(Term::Local(Index(local))) = result_arguments.get(*position) {
                    generic_of.insert(depth - 1 - local, generic.clone());
                }
            }
            let mut binders = Vec::new();
            let mut scope = Vec::new();
            for (position, (parameter_type, parameter)) in constructor
                .parameter_types
                .iter()
                .zip(&lowered.parameters)
                .enumerate()
            {
                let name = parameter.binding.name.clone().unwrap_or_default();
                let kernel_type = schema
                    .checker
                    .normalize_in(parameter_type, &vec![None; position])
                    .map_err(|error| Error::new(format!("`{}`: {error}", constructor.name)))?;
                let ty = if kernel_type == Term::Type {
                    scope.push(match generic_of.get(&position) {
                        Some(generic) => Scope::Type(Ty::Variable(generic.clone())),
                        None => Scope::Type(Ty::Erased),
                    });
                    None
                } else {
                    let ty = schema.ty(&kernel_type, &scope).map_err(|error| {
                        Error::new(format!("field `{name}` of `{}`: {error}", constructor.name))
                    })?;
                    scope.push(Scope::Value);
                    Some(ty)
                };
                binders.push(Binder {
                    name,
                    ty,
                    kernel_type,
                });
            }
            built.push(Constructor {
                name: constructor.name.clone(),
                written: written
                    .get(constructor.name.as_str())
                    .map_or(constructor.name.clone(), |name| (*name).to_owned()),
                data: schema.datas[data].name.clone(),
                binders,
                result_arguments,
            });
        }
        let mut opaque_fields = Vec::new();
        for constructor in &built {
            for (_, ty) in constructor.fields() {
                collect_opaque(ty, &mut opaque_fields);
            }
        }
        schema.datas[data].constructors = built;
        schema.datas[data].opaque_fields = opaque_fields;
    }

    // The kernel's own `Boolean`, which no file declares.
    let boolean = schema.datas.len();
    schema
        .data_index
        .insert(kernel::BOOLEAN.to_owned(), boolean);
    for (position, name) in [kernel::TRUE, kernel::FALSE].into_iter().enumerate() {
        schema
            .constructor_index
            .insert(name.to_owned(), (boolean, position));
    }
    schema.datas.push(Data {
        name: kernel::BOOLEAN.to_owned(),
        generics: Vec::new(),
        generic_positions: Vec::new(),
        indexed: false,
        opaque: false,
        record: false,
        constructors: [kernel::TRUE, kernel::FALSE]
            .map(|name| Constructor {
                name: name.to_owned(),
                written: name.to_owned(),
                data: kernel::BOOLEAN.to_owned(),
                binders: Vec::new(),
                result_arguments: Vec::new(),
            })
            .into(),
        opaque_fields: Vec::new(),
    });

    for (data, constructor, record_type, names) in records {
        let mut binders = Vec::new();
        let mut scope = Vec::new();
        for (slot_type, name) in Schema::record_slot_types(&record_type)
            .into_iter()
            .zip(names)
        {
            let kernel_type = slot_type.clone();
            let ty = if kernel_type == Term::Type {
                scope.push(Scope::Type(Ty::Erased));
                None
            } else {
                let ty = schema.ty(&kernel_type, &scope).map_err(|error| {
                    Error::new(format!(
                        "field `{name}` of `{}`: {error}",
                        schema.datas[data].name
                    ))
                })?;
                scope.push(Scope::Value);
                Some(ty)
            };
            binders.push(Binder {
                name,
                ty,
                kernel_type,
            });
        }
        let mut opaque_fields = Vec::new();
        for binder in &binders {
            if let Some(ty) = &binder.ty {
                collect_opaque(ty, &mut opaque_fields);
            }
        }
        schema.datas[data].constructors = vec![Constructor {
            written: constructor.clone(),
            name: constructor,
            data: schema.datas[data].name.clone(),
            binders,
            result_arguments: Vec::new(),
        }];
        schema.datas[data].opaque_fields = opaque_fields;
    }

    for (declaration, lowered) in kernel.declarations.iter().zip(&lowered.declarations) {
        let (signature, lowered_signature, body) = match (declaration, lowered) {
            (
                kernel::Declaration::Function {
                    signature,
                    body: kernel_body,
                },
                lowering::Declaration::Function {
                    signature: lowered_signature,
                    body,
                },
            ) => (signature, lowered_signature, Some((body, kernel_body))),
            (
                kernel::Declaration::Served { signature },
                lowering::Declaration::Served {
                    signature: lowered_signature,
                },
            ) => (signature, lowered_signature, None),
            _ => continue,
        };
        // A function that computes a type is an alias, already unfolded.
        if matches!(signature.result, Term::Type | Term::Kind) {
            continue;
        }
        let parameters: Vec<Parameter> = signature
            .parameter_types
            .iter()
            .zip(&lowered_signature.parameters)
            .map(|(parameter_type, parameter)| Parameter {
                name: parameter.binding.name.clone().unwrap_or_default(),
                erased: *parameter_type == Term::Type,
                kernel_type: parameter_type.clone(),
            })
            .collect();
        let split = schema
            .split(&parameters, &signature.result)
            .map_err(|error| Error::new(format!("`{}`: {error}", signature.name)))?;
        let mut function = Function {
            name: signature.name.clone(),
            parameters,
            result: signature.result.clone(),
            body: body.map(|(body, _)| clone_term(body)),
            kernel_body: body.map(|(_, kernel_body)| kernel_body.clone()),
            bindings: lowered_signature
                .parameters
                .iter()
                .map(|parameter| parameter.binding.identifier)
                .collect(),
            split,
            operation: None,
            served_cases: None,
            per_use: false,
        };
        if function.split.is_none() && schema.callable.contains(&function.name) {
            function.operation = Some(schema.operation(&function)?);
        }
        if function.body.is_none() && function.split.is_none() {
            match schema.served_cases(&function)? {
                Some(cases) => function.served_cases = Some(cases),
                None => function.per_use = !schema.served_concrete(&function)?,
            }
        }
        schema.functions.push(function);
    }
    for data in &schema.datas {
        let mut kinds: HashMap<String, &str> = HashMap::new();
        for constructor in &data.constructors {
            if let Some(other) = kinds.insert(constructor.kind(), &constructor.name) {
                return Err(Error::new(format!(
                    "`{other}` and `{}` would both be sent as `{}`",
                    constructor.name,
                    constructor.kind()
                )));
            }
        }
    }
    let mut spelled: HashMap<String, &str> = HashMap::new();
    for data in &schema.datas {
        if let Some(other) = spelled.insert(crate::names::type_name(&data.name), &data.name) {
            return Err(Error::new(format!(
                "`{other}` and `{}` would both be called `{}`",
                data.name,
                crate::names::type_name(&data.name)
            )));
        }
    }
    if let Some(root) = &lowered.root {
        let root = Term::try_from(root).map_err(|error| Error::new(format!("`ROOT`: {error}")))?;
        schema.root = Some(
            schema
                .checker
                .normalize(&root)
                .map_err(|error| Error::new(format!("`ROOT`: {error}")))?,
        );
    }
    Ok(schema)
}

#[derive(Clone)]
enum Scope {
    Type(Ty),
    Value,
}

fn collect_opaque(ty: &Ty, found: &mut Vec<String>) {
    match ty {
        Ty::Opaque(name) if !found.contains(name) => found.push(name.clone()),
        Ty::List(item) | Ty::Optional(item) => collect_opaque(item, found),
        Ty::Data { arguments, .. } => {
            for argument in arguments {
                collect_opaque(argument, found);
            }
        }
        _ => {}
    }
}

/// The head of an application and its arguments in written order.
pub(crate) fn spine(term: &Term) -> (&Term, Vec<Term>) {
    let mut head = term;
    let mut spines = Vec::new();
    while let Term::Apply {
        function,
        arguments,
    } = head
    {
        spines.push(arguments);
        head = function;
    }
    (head, spines.into_iter().rev().flatten().cloned().collect())
}

fn global_name(term: &Term) -> Option<(&str, GlobalKind)> {
    match term {
        Term::Global(global) => Some((&global.name, global.kind)),
        _ => None,
    }
}

impl Schema {
    /// Spell a normalized type, with `scope` giving each local outermost first.
    fn ty(&self, term: &Term, scope: &[Scope]) -> Result<Ty, String> {
        match term {
            Term::Type | Term::Kind => Ok(Ty::Erased),
            Term::Local(Index(index)) => match scope.get(scope.len().wrapping_sub(1 + index)) {
                Some(Scope::Type(ty)) => Ok(ty.clone()),
                _ => Err("a type that depends on a value has no spelling yet".into()),
            },
            Term::Global(_) | Term::Apply { .. } => {
                let (head, arguments) = spine(term);
                // A type computed from a value only the server knows, such
                // as `Shape of (fields)` for a parameter `fields`.
                if let Some((_, GlobalKind::Function)) = global_name(head) {
                    return Ok(Ty::Erased);
                }
                let Some((name, GlobalKind::Data)) = global_name(head) else {
                    return Err("only data types can be spelled".into());
                };
                if let Some(primitive) = primitive(name) {
                    return Ok(Ty::Primitive(primitive));
                }
                if name == LIST || name == OPTIONAL {
                    let item = self.ty(&arguments[0], scope)?;
                    return Ok(if name == LIST {
                        Ty::List(Box::new(item))
                    } else {
                        Ty::Optional(Box::new(item))
                    });
                }
                let data = self.data(name);
                if data.opaque {
                    return Ok(Ty::Opaque(name.into()));
                }
                Ok(Ty::Data {
                    name: name.into(),
                    arguments: data
                        .generic_positions
                        .iter()
                        .map(|position| self.ty(&arguments[*position], scope))
                        .collect::<Result<_, _>>()?,
                })
            }
            // Stuck on a value, as `Value of (table) at (column)` is for a
            // field `column`.
            Term::Match { .. } => Ok(Ty::Erased),
            Term::FunctionType { .. } => Err("function types have no spelling yet".into()),
            Term::RecordType(_) => {
                let constructor = self.record_constructor(term)?;
                let name = match self.constructor_index.get(constructor) {
                    Some((data, _)) => &self.datas[*data].name,
                    None => {
                        return self
                            .records
                            .iter()
                            .position(|(_, named)| named == constructor)
                            .and_then(|_| time_primitive(constructor))
                            .map(Ty::Primitive)
                            .ok_or_else(|| "this record type has no spelling".into());
                    }
                };
                Ok(Ty::Data {
                    name: name.clone(),
                    arguments: Vec::new(),
                })
            }
            _ => Err("this type has no spelling".into()),
        }
    }

    /// The type of a function's parameter or result, with its parameters of
    /// `Type` erased.
    pub fn erased_ty(&self, function: &Function, position: Option<usize>) -> Result<Ty, Error> {
        let (term, depth) = match position {
            Some(position) => (&function.parameters[position].kernel_type, position),
            None => (&function.result, function.parameters.len()),
        };
        let normal = self
            .checker
            .normalize_in(term, &vec![None; depth])
            .map_err(|error| Error::new(format!("`{}`: {error}", function.name)))?;
        let scope: Vec<Scope> = function.parameters[..depth]
            .iter()
            .map(|parameter| {
                if parameter.erased {
                    Scope::Type(Ty::Erased)
                } else {
                    Scope::Value
                }
            })
            .collect();
        self.ty(&normal, &scope)
            .map_err(|error| Error::new(format!("`{}`: {error}", function.name)))
    }

    /// Whether no part of `ty`, nor any field of data it names, is known
    /// only at run time.
    pub fn concrete(&self, ty: &Ty) -> bool {
        fn go(schema: &Schema, ty: &Ty, seen: &mut Vec<String>) -> bool {
            match ty {
                Ty::Erased => false,
                Ty::List(item) | Ty::Optional(item) => go(schema, item, seen),
                Ty::Data { name, arguments } => {
                    if !arguments.iter().all(|argument| go(schema, argument, seen)) {
                        return false;
                    }
                    if seen.contains(name) {
                        return true;
                    }
                    seen.push(name.clone());
                    schema.data(name).constructors.iter().all(|constructor| {
                        constructor
                            .fields()
                            .all(|(_, field)| go(schema, field, seen))
                    })
                }
                Ty::Primitive(_) | Ty::Variable(_) | Ty::Opaque(_) => true,
            }
        }
        go(self, ty, &mut Vec::new())
    }

    /// Spell a normalized type in scope of `depth` value variables, which it
    /// mustn't depend on.
    pub fn spell(&self, term: &Term, depth: usize) -> Result<Ty, String> {
        self.ty(term, &vec![Scope::Value; depth])
    }

    fn served_concrete(&self, function: &Function) -> Result<bool, Error> {
        let mut tys = vec![self.erased_ty(function, None)?];
        for (position, parameter) in function.parameters.iter().enumerate() {
            if !parameter.erased {
                tys.push(self.erased_ty(function, Some(position))?);
            }
        }
        Ok(tys.iter().all(|ty| self.concrete(ty)))
    }

    /// A `SERVER` function split on a parameter of data whose constructors
    /// have no fields, when its types are concrete once that is fixed.
    fn served_cases(&self, function: &Function) -> Result<Option<ServedCases>, Error> {
        if self.served_concrete(function)? {
            return Ok(None);
        }
        'positions: for (position, parameter) in function.parameters.iter().enumerate() {
            if parameter.erased {
                continue;
            }
            let normal = self
                .checker
                .normalize_in(&parameter.kernel_type, &vec![None; position])
                .map_err(|error| Error::new(error.to_string()))?;
            let Some((name, GlobalKind::Data)) = global_name(spine(&normal).0) else {
                continue;
            };
            if is_prelude(name) || self.data(name).opaque {
                continue;
            }
            let data = self.data(name);
            if data.constructors.is_empty()
                || data
                    .constructors
                    .iter()
                    .any(|constructor| !constructor.binders.is_empty())
            {
                continue;
            }
            let mut cases = Vec::new();
            for constructor in &data.constructors {
                let mut environment: Vec<Option<Term>> = vec![None; function.parameters.len()];
                environment[position] = Some(Term::Global(kernel::Global {
                    name: constructor.name.clone(),
                    kind: GlobalKind::Constructor,
                }));
                // `None` when not concrete once split here, so another
                // parameter, or a split per use, may do.
                let spell = |term: &Term, depth: usize| -> Option<Ty> {
                    let normal = self
                        .checker
                        .normalize_in(term, &environment[..depth])
                        .ok()?;
                    let ty = self.spell(&normal, depth).ok()?;
                    self.concrete(&ty).then_some(ty)
                };
                let mut parameters = Vec::new();
                for (other, parameter) in function.parameters.iter().enumerate() {
                    if other != position && !parameter.erased {
                        let Some(ty) = spell(&parameter.kernel_type, other) else {
                            continue 'positions;
                        };
                        parameters.push((other, ty));
                    }
                }
                let Some(result) = spell(&function.result, function.parameters.len()) else {
                    continue 'positions;
                };
                cases.push(ServedCase {
                    constructor: constructor.name.clone(),
                    parameters,
                    result,
                });
            }
            return Ok(Some(ServedCases { position, cases }));
        }
        Ok(None)
    }

    /// An operation's types, which must be concrete: the client must know
    /// them without knowing the values it sends.
    fn operation(&self, function: &Function) -> Result<Operation, Error> {
        let concrete = |ty: Ty| {
            if !self.concrete(&ty) {
                Err(Error::new(format!(
                    "`{}` is `CALLABLE`, so its type must be concrete, but it depends on an argument",
                    function.name
                )))
            } else {
                Ok(ty)
            }
        };
        let mut parameters = Vec::new();
        for (position, parameter) in function.parameters.iter().enumerate() {
            if parameter.erased {
                return Err(Error::new(format!(
                    "`{}` is `CALLABLE`, so it can't take a type, `{}`",
                    function.name, parameter.name
                )));
            }
            parameters.push((
                position,
                concrete(self.erased_ty(function, Some(position))?)?,
            ));
        }
        Ok(Operation {
            parameters,
            result: concrete(self.erased_ty(function, None)?)?,
        })
    }

    fn split(&self, parameters: &[Parameter], result: &Term) -> Result<Option<Split>, String> {
        for (position, parameter) in parameters.iter().enumerate() {
            if parameter.erased {
                continue;
            }
            let normal = self
                .checker
                .normalize_in(&parameter.kernel_type, &vec![None; position])
                .map_err(|error| error.to_string())?;
            let (head, arguments) = spine(&normal);
            let Some((name, GlobalKind::Data)) = global_name(head) else {
                continue;
            };
            if is_prelude(name) || !self.data(name).indexed {
                continue;
            }
            let solves = arguments
                .iter()
                .any(|argument| matches!(argument, Term::Local(Index(local)) if *local < position));
            if !solves {
                continue;
            }
            let mut cases = Vec::new();
            for constructor in &self.data(name).constructors {
                cases.push(self.case(parameters, result, position, &arguments, constructor)?);
            }
            return Ok(Some(Split {
                position,
                data: name.into(),
                cases,
            }));
        }
        Ok(None)
    }

    fn case(
        &self,
        parameters: &[Parameter],
        result: &Term,
        split: usize,
        split_arguments: &[Term],
        constructor: &Constructor,
    ) -> Result<Case, String> {
        let mut environment: Vec<Option<Term>> = vec![None; parameters.len()];
        for (argument, index) in split_arguments.iter().zip(&constructor.result_arguments) {
            if let Term::Local(Index(local)) = argument {
                if !closed(index) {
                    return Err(format!(
                        "an index of `{}` depends on its fields, which has no spelling yet",
                        constructor.name
                    ));
                }
                environment[split - 1 - local] = Some(index.clone());
            }
        }
        let mut arguments = Vec::new();
        for (position, parameter) in parameters.iter().enumerate() {
            if position == split {
                arguments.push(Argument::Split);
                continue;
            }
            if parameter.erased {
                arguments.push(Argument::Erased);
                continue;
            }
            if let Some(value) = &environment[position] {
                arguments.push(Argument::Solved(value.clone()));
                continue;
            }
            let normal = self
                .checker
                .normalize_in(&parameter.kernel_type, &environment[..position])
                .map_err(|error| error.to_string())?;
            arguments.push(self.argument(&normal)?);
        }
        let normal = self
            .checker
            .normalize_in(result, &environment)
            .map_err(|error| error.to_string())?;
        Ok(Case {
            constructor: constructor.name.clone(),
            solved: environment,
            parameters: arguments,
            result: self.ty(&normal, &[])?,
        })
    }

    fn argument(&self, normal: &Term) -> Result<Argument, String> {
        let ty = self.ty(normal, &[])?;
        let (head, arguments) = spine(normal);
        let Some((name, GlobalKind::Data)) = global_name(head) else {
            return Ok(Argument::Plain { ty, fitting: None });
        };
        if is_prelude(name) || !self.data(name).indexed {
            return Ok(Argument::Plain { ty, fitting: None });
        }
        let mut fitting = Vec::new();
        for constructor in &self.data(name).constructors {
            if let Some(solved) = unify(&constructor.result_arguments, &arguments, constructor) {
                fitting.push((constructor, solved));
            }
        }
        if let [(constructor, solved)] = fitting.as_slice() {
            let mut fields = Vec::new();
            let mut environment = Vec::new();
            let mut scope = Vec::new();
            for (position, binder) in constructor.binders.iter().enumerate() {
                let given = solved[position].clone();
                if binder.ty.is_some() {
                    let normal = self
                        .checker
                        .normalize_in(&binder.kernel_type, &environment)
                        .map_err(|error| error.to_string())?;
                    fields.push((binder.name.clone(), self.ty(&normal, &scope)?));
                }
                scope.push(match &given {
                    Some(term) if binder.ty.is_none() => Scope::Type(self.ty(term, &[])?),
                    _ => Scope::Value,
                });
                environment.push(given);
            }
            return Ok(Argument::Collapsed {
                constructor: constructor.name.clone(),
                fields,
            });
        }
        Ok(Argument::Plain {
            ty,
            fitting: Some(
                fitting
                    .iter()
                    .map(|(constructor, _)| constructor.name.clone())
                    .collect(),
            ),
        })
    }
}

fn closed(term: &Term) -> bool {
    match term {
        Term::Local(_) => false,
        Term::Apply {
            function,
            arguments,
        } => closed(function) && arguments.iter().all(closed),
        Term::Type | Term::Kind | Term::Global(_) => true,
        // A slot naming an earlier one is a local too, so this is strict.
        Term::RecordType(fields) => fields.iter().all(|field| {
            field.types.iter().all(closed) && field.default.iter().flatten().all(closed)
        }),
        Term::Fields(values) | Term::List(values) => values.iter().all(closed),
        Term::Natural(_) | Term::Integer(_) | Term::Text(_) => true,
        _ => false,
    }
}

/// Match a constructor's result arguments, where its binders are variables,
/// against closed arguments. The binders it solves, outermost first.
fn unify(pattern: &[Term], given: &[Term], constructor: &Constructor) -> Option<Vec<Option<Term>>> {
    let depth = constructor.binders.len();
    let mut solved = vec![None; depth];
    fn go(pattern: &Term, given: &Term, depth: usize, solved: &mut [Option<Term>]) -> bool {
        match pattern {
            Term::Local(Index(local)) => {
                solved[depth - 1 - local] = Some(given.clone());
                true
            }
            Term::Apply { .. } | Term::Global(_) => {
                let (pattern_head, pattern_arguments) = spine(pattern);
                let (given_head, given_arguments) = spine(given);
                pattern_head == given_head
                    && pattern_arguments.len() == given_arguments.len()
                    && pattern_arguments
                        .iter()
                        .zip(&given_arguments)
                        .all(|(pattern, given)| go(pattern, given, depth, solved))
            }
            _ => pattern == given,
        }
    }
    pattern
        .iter()
        .zip(given)
        .all(|(pattern, given)| go(pattern, given, depth, &mut solved))
        .then_some(solved)
}

/// Lowered terms aren't `Clone`; a body is copied once, when it's read.
fn clone_term(term: &lowering::Term) -> lowering::Term {
    use lowering::Term as T;
    match term {
        T::Type => T::Type,
        T::Kind => T::Kind,
        T::Local(identifier) => T::Local(*identifier),
        T::Global { name, kind } => T::Global {
            name: name.clone(),
            kind: *kind,
        },
        T::RecordType(fields) => T::RecordType(
            fields
                .iter()
                .map(|field| lowering::RecordTypeField {
                    name: field.name.clone(),
                    slots: field.slots.iter().map(clone_parameter).collect(),
                    default: field
                        .default
                        .as_ref()
                        .map(|values| values.iter().map(clone_term).collect()),
                })
                .collect(),
        ),
        T::Record { id, entries } => T::Record {
            id: *id,
            entries: entries
                .iter()
                .map(|entry| lowering::RecordEntry {
                    name: entry.name.clone(),
                    values: entry.values.iter().map(clone_term).collect(),
                })
                .collect(),
        },
        T::Annotated { term, r#type } => T::Annotated {
            term: Box::new(clone_term(term)),
            r#type: Box::new(clone_term(r#type)),
        },
        T::Located { span, term } => T::Located {
            span: *span,
            term: Box::new(clone_term(term)),
        },
        T::FunctionType { parameter, result } => T::FunctionType {
            parameter: clone_parameter(parameter),
            result: Box::new(clone_term(result)),
        },
        T::Function { parameter, body } => T::Function {
            parameter: clone_binding(parameter),
            body: Box::new(clone_term(body)),
        },
        T::Apply {
            function,
            arguments,
        } => T::Apply {
            function: Box::new(clone_term(function)),
            arguments: arguments.iter().map(clone_term).collect(),
        },
        T::Match { subject, cases } => T::Match {
            subject: Box::new(clone_term(subject)),
            cases: cases
                .iter()
                .map(|case| lowering::Case {
                    pattern: clone_pattern(&case.pattern),
                    result: clone_term(&case.result),
                })
                .collect(),
        },
        T::Overloaded {
            id,
            name,
            candidates,
            arguments,
        } => T::Overloaded {
            id: *id,
            name: name.clone(),
            candidates: candidates.clone(),
            arguments: arguments.iter().map(clone_term).collect(),
        },
        T::List(elements) => T::List(elements.iter().map(clone_term).collect()),
        T::Implicit { id } => T::Implicit { id: *id },
        T::Natural(number) => T::Natural(*number),
        T::Integer(number) => T::Integer(*number),
        T::Text(text) => T::Text(text.clone()),
    }
}

fn clone_binding(binding: &lowering::Binding) -> lowering::Binding {
    lowering::Binding {
        identifier: binding.identifier,
        name: binding.name.clone(),
    }
}

fn clone_parameter(parameter: &lowering::Parameter) -> lowering::Parameter {
    lowering::Parameter {
        quantity: parameter.quantity,
        binding: clone_binding(&parameter.binding),
        annotation: Box::new(clone_term(&parameter.annotation)),
    }
}

fn clone_pattern(pattern: &lowering::Pattern) -> lowering::Pattern {
    match pattern {
        lowering::Pattern::Constructor {
            name,
            candidates,
            id,
            arguments,
        } => lowering::Pattern::Constructor {
            name: name.clone(),
            candidates: candidates.clone(),
            id: *id,
            arguments: arguments.iter().map(clone_pattern).collect(),
        },
        lowering::Pattern::Binding(binding) => lowering::Pattern::Binding(clone_binding(binding)),
        lowering::Pattern::Record { id, entries, rest } => lowering::Pattern::Record {
            id: *id,
            entries: entries
                .iter()
                .map(|entry| lowering::RecordEntry {
                    name: entry.name.clone(),
                    values: entry.values.iter().map(clone_pattern).collect(),
                })
                .collect(),
            rest: *rest,
        },
    }
}

/// Whether a type has a part known only at run time.
pub(crate) fn mentions_erased(ty: &Ty) -> bool {
    match ty {
        Ty::Erased => true,
        Ty::List(item) | Ty::Optional(item) => mentions_erased(item),
        Ty::Data { arguments, .. } => arguments.iter().any(mentions_erased),
        Ty::Primitive(_) | Ty::Variable(_) | Ty::Opaque(_) => false,
    }
}

/// Whether `term`, under `depth` binders of its own, names a local outside
/// them for which `outer` holds, by its index from the outside.
fn names_local(term: &Term, depth: usize, outer: &dyn Fn(usize) -> bool) -> bool {
    let go = |term: &Term, depth: usize| names_local(term, depth, outer);
    match term {
        Term::Local(index) => index.0 >= depth && outer(index.0 - depth),
        Term::Apply {
            function,
            arguments,
        } => go(function, depth) || arguments.iter().any(|argument| go(argument, depth)),
        Term::FunctionType {
            parameter_type,
            result,
            ..
        } => go(parameter_type, depth) || go(result, depth + 1),
        Term::Function { body } => go(body, depth + 1),
        Term::List(items) | Term::Fields(items) => items.iter().any(|item| go(item, depth)),
        Term::Annotated { term, .. } => go(term, depth),
        _ => false,
    }
}
