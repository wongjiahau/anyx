//! The boundary between client and server: a `SERVER` function's type must
//! be inhabited, and a `CALLABLE` function's type can't mention what is
//! `SERVER`.
//!
//! Inhabitation is undecidable in general, so the check is conservative: a
//! type is inhabited when it is evidently so, reading each type without
//! constructors (`Text`, a `SERVER DATA`) as having a value. A family is
//! inhabited when some constructor fits the arguments given and each of its
//! fields is, without unfolding the family again.

use super::{Declaration, Global, Index, Signature, Term};
use crate::lowering::GlobalKind;
use std::collections::{HashMap, HashSet};

pub(super) struct Families<'declarations> {
    /// Each family's constructors, and which of their binders pass the
    /// family's parameters.
    pub(super) data: HashMap<&'declarations str, (&'declarations [Signature], Vec<HashSet<usize>>)>,
    /// Types without constructors, read as having a value.
    pub(super) primitives: HashSet<&'declarations str>,
}

impl<'declarations> Families<'declarations> {
    pub(super) fn new(declarations: impl Iterator<Item = &'declarations Declaration>) -> Self {
        let mut families = Self {
            data: HashMap::new(),
            primitives: HashSet::new(),
        };
        for declaration in declarations {
            match declaration {
                Declaration::Data {
                    signature,
                    constructors,
                } => {
                    families.data.insert(
                        signature.name.as_str(),
                        (
                            constructors.as_slice(),
                            super::parameter_binders(signature, constructors),
                        ),
                    );
                }
                Declaration::Primitive { signature } => {
                    families.primitives.insert(signature.name.as_str());
                }
                _ => {}
            }
        }
        families
    }
}

/// Normalizes a term in scope of `depth` variables.
pub(super) type Normalize<'checker> = dyn Fn(&Term, usize) -> Option<Term> + 'checker;

/// Whether the normalized type `ty` has an evident value.
pub(super) fn inhabited(
    families: &Families,
    normalize: &Normalize,
    ty: &Term,
    unfolding: &mut Vec<String>,
) -> bool {
    match ty {
        Term::Type | Term::Kind => true,
        Term::FunctionType { result, .. } => inhabited(families, normalize, result, unfolding),
        // A record has a value when each slot has one.
        Term::RecordType(fields) => fields
            .iter()
            .flat_map(|field| &field.types)
            .all(|slot| inhabited(families, normalize, slot, unfolding)),
        _ => {
            let (head, arguments) = spine(ty);
            let Term::Global(Global {
                name,
                kind: GlobalKind::Data,
            }) = head
            else {
                return false;
            };
            if families.primitives.contains(name.as_str()) {
                return true;
            }
            let Some((constructors, parameters)) = families.data.get(name.as_str()) else {
                return false;
            };
            if unfolding.contains(name) {
                return false;
            }
            unfolding.push(name.clone());
            let found = constructors
                .iter()
                .zip(parameters)
                .any(|(constructor, parameters)| {
                    fits(
                        families,
                        normalize,
                        constructor,
                        parameters,
                        &arguments,
                        unfolding,
                    )
                });
            unfolding.pop();
            found
        }
    }
}

/// Whether `constructor` makes a value of its family at `arguments`, given
/// values of its fields.
fn fits(
    families: &Families,
    normalize: &Normalize,
    constructor: &Signature,
    parameters: &HashSet<usize>,
    arguments: &[&Term],
    unfolding: &mut Vec<String>,
) -> bool {
    let binders = constructor.parameter_types.len();
    let Some(result) = normalize(&constructor.result, binders) else {
        return false;
    };
    let (_, results) = spine(&result);
    // A binder fits any argument; anything else must be the same closed
    // value, as `public` is for `Caller for (public)`.
    let arguments_fit = results.iter().zip(arguments).all(|(result, argument)| {
        matches!(result, Term::Local(Index(local)) if *local < binders)
            || (closed(result) && closed(argument) && result == argument)
    });
    arguments_fit
        && constructor
            .parameter_types
            .iter()
            .enumerate()
            .filter(|(position, _)| !parameters.contains(position))
            .all(|(position, field)| {
                normalize(field, position)
                    .is_some_and(|field| inhabited(families, normalize, &field, unfolding))
            })
}

/// The first `SERVER` name `term` reaches, by name or through the fields
/// of the data it names, with the data it goes through, outermost first.
pub(super) fn reached(
    term: &Term,
    server: &HashSet<&str>,
    families: &Families,
    normalize: &Normalize,
    seen: &mut Vec<String>,
) -> Option<(String, Vec<String>)> {
    if let Some(found) = mentioned(term, server) {
        return Some((found.to_owned(), Vec::new()));
    }
    for data in named_data(term) {
        if seen.iter().any(|name| name == data) {
            continue;
        }
        seen.push(data.to_owned());
        let Some((constructors, _)) = families.data.get(data) else {
            continue;
        };
        for constructor in *constructors {
            for (position, field) in constructor.parameter_types.iter().enumerate() {
                let Some(field) = normalize(field, position) else {
                    continue;
                };
                if let Some((found, mut through)) =
                    reached(&field, server, families, normalize, seen)
                {
                    through.insert(0, data.to_owned());
                    return Some((found, through));
                }
            }
        }
    }
    None
}

/// The data types a term names.
fn named_data(term: &Term) -> Vec<&str> {
    match term {
        Term::Global(Global {
            name,
            kind: GlobalKind::Data,
        }) => vec![name.as_str()],
        Term::Apply {
            function,
            arguments,
        } => {
            let mut names = named_data(function);
            names.extend(arguments.iter().flat_map(named_data));
            names
        }
        Term::FunctionType {
            parameter_type,
            result,
            ..
        } => {
            let mut names = named_data(parameter_type);
            names.extend(named_data(result));
            names
        }
        Term::RecordType(fields) => fields
            .iter()
            .flat_map(|field| &field.types)
            .flat_map(named_data)
            .collect(),
        _ => Vec::new(),
    }
}

/// The first `SERVER` name `term` mentions.
pub(super) fn mentioned<'term>(term: &'term Term, server: &HashSet<&str>) -> Option<&'term str> {
    match term {
        Term::Global(Global { name, .. }) => server.contains(name.as_str()).then_some(name),
        Term::FunctionType {
            parameter_type,
            result,
            ..
        } => mentioned(parameter_type, server).or_else(|| mentioned(result, server)),
        Term::Function { body } => mentioned(body, server),
        Term::Apply {
            function,
            arguments,
        } => mentioned(function, server).or_else(|| {
            arguments
                .iter()
                .find_map(|argument| mentioned(argument, server))
        }),
        Term::Match { subject, cases } => mentioned(subject, server).or_else(|| {
            cases
                .iter()
                .find_map(|case| mentioned(&case.result, server))
        }),
        Term::List(items) => items.iter().find_map(|item| mentioned(item, server)),
        Term::Annotated { term, r#type } => {
            mentioned(term, server).or_else(|| mentioned(r#type, server))
        }
        Term::RecordType(fields) => fields.iter().find_map(|field| {
            field
                .types
                .iter()
                .chain(field.default.iter().flatten())
                .find_map(|term| mentioned(term, server))
        }),
        Term::Record { entries, .. } => entries
            .iter()
            .flat_map(|entry| &entry.values)
            .find_map(|value| mentioned(value, server)),
        Term::Fields(values) => values.iter().find_map(|value| mentioned(value, server)),
        _ => None,
    }
}

fn spine(term: &Term) -> (&Term, Vec<&Term>) {
    match term {
        Term::Apply {
            function,
            arguments,
        } => (function, arguments.iter().collect()),
        _ => (term, Vec::new()),
    }
}

fn closed(term: &Term) -> bool {
    match term {
        Term::Local(_) => false,
        Term::Apply {
            function,
            arguments,
        } => closed(function) && arguments.iter().all(closed),
        Term::FunctionType {
            parameter_type,
            result,
            ..
        } => closed(parameter_type) && closed(result),
        Term::List(items) | Term::Fields(items) => items.iter().all(closed),
        Term::Function { .. } | Term::Match { .. } | Term::RecordType(_) | Term::Record { .. } => {
            false
        }
        _ => true,
    }
}
