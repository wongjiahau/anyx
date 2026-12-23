//! Implicit arguments: a parameter a call doesn't write, worked out from a
//! later argument's type by matching the parameter's type against it.

use super::{Case, Index, Pattern, Term};

/// `term` with each local at or past `cutoff` moved by `by`. `None` when a
/// local would fall below `cutoff`, as one bound by what is being removed.
pub(super) fn shift(term: &Term, by: isize, cutoff: usize) -> Option<Term> {
    reindex(
        term,
        &|index| usize::try_from(isize::try_from(index).ok()? + by).ok(),
        cutoff,
    )
}

/// `term` with each free local, counted from `cutoff`, renamed by `rename`.
pub(super) fn reindex(
    term: &Term,
    rename: &dyn Fn(usize) -> Option<usize>,
    cutoff: usize,
) -> Option<Term> {
    let shift = |term: &Term, _: isize, cutoff: usize| reindex(term, rename, cutoff);
    let by = 0;
    let shift_all = |terms: &[Term], cutoff: usize| -> Option<Vec<Term>> {
        terms
            .iter()
            .map(|term| reindex(term, rename, cutoff))
            .collect()
    };
    Some(match term {
        Term::Local(Index(index)) if *index >= cutoff => {
            Term::Local(Index(rename(*index - cutoff)? + cutoff))
        }
        Term::FunctionType {
            quantity,
            parameter_type,
            result,
        } => Term::FunctionType {
            quantity: *quantity,
            parameter_type: Box::new(shift(parameter_type, by, cutoff)?),
            result: Box::new(shift(result, by, cutoff + 1)?),
        },
        Term::Function { body } => Term::Function {
            body: Box::new(shift(body, by, cutoff + 1)?),
        },
        Term::Apply {
            function,
            arguments,
        } => Term::Apply {
            function: Box::new(shift(function, by, cutoff)?),
            arguments: shift_all(arguments, cutoff)?,
        },
        Term::Match { subject, cases } => Term::Match {
            subject: Box::new(shift(subject, by, cutoff)?),
            cases: cases
                .iter()
                .map(|case| {
                    Some(Case {
                        pattern: case.pattern.clone(),
                        result: shift(&case.result, by, cutoff + bound(&case.pattern))?,
                    })
                })
                .collect::<Option<_>>()?,
        },
        Term::Overloaded {
            id,
            name,
            candidates,
            arguments,
        } => Term::Overloaded {
            id: *id,
            name: name.clone(),
            candidates: candidates.clone(),
            arguments: shift_all(arguments, cutoff)?,
        },
        Term::List(items) => Term::List(shift_all(items, cutoff)?),
        Term::RecordType(fields) => {
            let mut slots = 0;
            let mut shifted = Vec::new();
            for field in fields {
                let default = match &field.default {
                    Some(values) => Some(shift_all(values, cutoff + slots)?),
                    None => None,
                };
                let mut types = Vec::new();
                for slot_type in &field.types {
                    types.push(shift(slot_type, by, cutoff + slots)?);
                    slots += 1;
                }
                shifted.push(super::RecordField {
                    name: field.name.clone(),
                    types,
                    default,
                });
            }
            Term::RecordType(shifted)
        }
        Term::Record { id, entries } => Term::Record {
            id: *id,
            entries: entries
                .iter()
                .map(|entry| {
                    Some(super::RecordEntry {
                        name: entry.name.clone(),
                        values: shift_all(&entry.values, cutoff)?,
                    })
                })
                .collect::<Option<_>>()?,
        },
        Term::Fields(values) => Term::Fields(shift_all(values, cutoff)?),
        Term::Annotated { term, r#type } => Term::Annotated {
            term: Box::new(shift(term, by, cutoff)?),
            r#type: Box::new(shift(r#type, by, cutoff)?),
        },
        other => other.clone(),
    })
}

/// How many locals a pattern binds.
fn bound(pattern: &Pattern) -> usize {
    pattern.binding_count()
}

/// Match `pattern`, a parameter's type in a scope of `count` implicit
/// parameters past the call's, against `target`, an argument's type in the
/// same scope. Each implicit found gets its value, by its position.
pub(super) fn solve(pattern: &Term, target: &Term, count: usize) -> Option<Vec<Option<Term>>> {
    let mut solved = vec![None; count];
    walk(pattern, target, count, 0, &mut solved).then_some(solved)
}

fn walk(
    pattern: &Term,
    target: &Term,
    count: usize,
    under: usize,
    solved: &mut [Option<Term>],
) -> bool {
    if let Term::Local(Index(index)) = pattern
        && *index >= under
        && *index - under < count
    {
        let position = count - 1 - (*index - under);
        // The value, outside the binders it was found under.
        let Some(value) = shift(target, -isize::try_from(under).unwrap_or(0), under) else {
            return false;
        };
        return match &solved[position] {
            Some(earlier) => *earlier == value,
            None => {
                solved[position] = Some(value);
                true
            }
        };
    }
    match (pattern, target) {
        (
            Term::Apply {
                function,
                arguments,
            },
            Term::Apply {
                function: target_function,
                arguments: target_arguments,
            },
        ) => {
            arguments.len() == target_arguments.len()
                && walk(function, target_function, count, under, solved)
                && arguments
                    .iter()
                    .zip(target_arguments)
                    .all(|(argument, target)| walk(argument, target, count, under, solved))
        }
        (
            Term::FunctionType {
                quantity,
                parameter_type,
                result,
            },
            Term::FunctionType {
                quantity: target_quantity,
                parameter_type: target_parameter,
                result: target_result,
            },
        ) => {
            quantity == target_quantity
                && walk(parameter_type, target_parameter, count, under, solved)
                && walk(result, target_result, count, under + 1, solved)
        }
        (Term::List(items), Term::List(target_items)) => {
            items.len() == target_items.len()
                && items
                    .iter()
                    .zip(target_items)
                    .all(|(item, target)| walk(item, target, count, under, solved))
        }
        _ => pattern == target,
    }
}
