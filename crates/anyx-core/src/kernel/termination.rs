//! Structural descent for recursive function groups.

use super::evaluation::Definition;
use super::{DeclarationCheckingError, Global, Pattern, Signature, Term};
use crate::lowering::{GlobalKind, OverloadIdentifier};
use std::collections::{HashMap, HashSet};

pub(super) struct FunctionGroup<'document> {
    pub functions: Vec<(&'document Signature, &'document Term)>,
    pub decreasing_parameter: Option<usize>,
}

impl FunctionGroup<'_> {
    pub fn definition(&self, signature: &Signature, body: &Term) -> Definition {
        let parameter_count = signature.parameter_types.len();
        let mut body = body.clone();
        if self.decreasing_parameter.is_none() {
            for _ in 0..parameter_count {
                body = Term::Function {
                    body: Box::new(body),
                };
            }
        }
        Definition {
            body,
            decreasing_parameter: self.decreasing_parameter,
            parameter_count,
        }
    }
}

/// Which overload a checked call picked, if known yet.
pub(super) type Choice<'a> = &'a dyn Fn(OverloadIdentifier) -> Option<String>;

/// The groups of functions that may call each other, in an order where a
/// group calls only those before it. A call of an overloaded name is taken
/// to call every overload, since none is picked before the bodies are
/// checked; [`check_termination`] then splits a group by the overloads
/// picked.
pub(super) fn call_groups<'document>(
    functions: &[(&'document Signature, &'document Term)],
) -> Vec<Vec<(&'document Signature, &'document Term)>> {
    let groups =
        grouped(functions, &|_| None, false).expect("grouping without checking descent can't fail");
    groups.into_iter().map(|group| group.functions).collect()
}

/// The groups of functions that call each other, each with the parameter
/// it descends on, given the overload each call picked.
pub(super) fn check_termination<'document>(
    functions: &[(&'document Signature, &'document Term)],
    choice: Choice,
) -> Result<Vec<FunctionGroup<'document>>, DeclarationCheckingError> {
    grouped(functions, choice, true)
}

fn grouped<'document>(
    functions: &[(&'document Signature, &'document Term)],
    choice: Choice,
    check_descent: bool,
) -> Result<Vec<FunctionGroup<'document>>, DeclarationCheckingError> {
    let mut dependencies = Vec::new();
    for (signature, body) in functions {
        let mut references = HashSet::new();
        for term in signature
            .parameter_types
            .iter()
            .chain([&signature.result, *body])
        {
            collect_references(term, choice, &mut references);
        }
        dependencies.push(
            functions
                .iter()
                .enumerate()
                .filter(|(_, (target, _))| references.contains(target.name.as_str()))
                .map(|(position, _)| position)
                .collect::<Vec<_>>(),
        );
    }

    let reachable: Vec<_> = dependencies
        .iter()
        .map(|references| {
            let mut pending = references.clone();
            let mut visited = HashSet::new();
            while let Some(target) = pending.pop() {
                if visited.insert(target) {
                    pending.extend(&dependencies[target]);
                }
            }
            visited
        })
        .collect();

    let mut groups = Vec::new();
    let mut remaining: Vec<_> = (0..functions.len()).collect();
    while !remaining.is_empty() {
        let first = *remaining
            .iter()
            .find(|&&source| {
                remaining.iter().all(|target| {
                    !reachable[source].contains(target) || reachable[*target].contains(&source)
                })
            })
            .expect("a finite dependency graph has a group with no remaining dependencies");
        let mut members = Vec::new();
        remaining.retain(|&position| {
            if position == first || reachable[first].contains(&position) {
                members.push(functions[position]);
                false
            } else {
                true
            }
        });

        let decreasing_parameter = if check_descent && reachable[first].contains(&first) {
            let names = members
                .iter()
                .map(|(signature, _)| (signature.name.as_str(), signature.parameter_types.len()))
                .collect();
            let parameter_count = members
                .iter()
                .map(|(signature, _)| signature.parameter_types.len())
                .min()
                .expect("a function group has at least one member");
            Some(
                (0..parameter_count)
                    .find(|&position| {
                        members.iter().all(|(signature, body)| {
                            let mut locals =
                                vec![Descent::Unrelated; signature.parameter_types.len()];
                            locals[position] = Descent::Original;
                            decreases(body, &names, choice, position, &mut locals)
                        })
                    })
                    .ok_or_else(|| {
                        DeclarationCheckingError::NonTerminatingFunctions(
                            members
                                .iter()
                                .map(|(signature, _)| signature.name.clone())
                                .collect(),
                        )
                    })?,
            )
        } else {
            None
        };
        groups.push(FunctionGroup {
            functions: members,
            decreasing_parameter,
        });
    }
    Ok(groups)
}

fn collect_references(term: &Term, choice: Choice, references: &mut HashSet<String>) {
    if let Term::Global(Global {
        name,
        kind: GlobalKind::Function,
    }) = term
    {
        references.insert(name.clone());
    }
    // A call of an overloaded name calls the overload picked, or, before
    // one is, any of them.
    if let Term::Overloaded { id, candidates, .. } = term {
        match choice(*id) {
            Some(picked) => {
                references.insert(picked);
            }
            None => references.extend(candidates.iter().map(|candidate| candidate.name.clone())),
        }
    }
    all_children(term, |child| {
        collect_references(child, choice, references);
        true
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Descent {
    Unrelated,
    Original,
    Smaller,
}

fn descent(term: &Term, locals: &[Descent]) -> Descent {
    if let Term::Local(index) = term {
        return locals
            .iter()
            .rev()
            .nth(index.0)
            .copied()
            .unwrap_or(Descent::Unrelated);
    }
    Descent::Unrelated
}

fn decreases(
    term: &Term,
    recursive: &HashMap<&str, usize>,
    choice: Choice,
    position: usize,
    locals: &mut Vec<Descent>,
) -> bool {
    let recursive_arity = |term: &Term| {
        if let Term::Global(Global {
            name,
            kind: GlobalKind::Function,
        }) = term
        {
            return recursive.get(name.as_str()).copied();
        }
        None
    };
    let original_length = locals.len();
    match term {
        Term::Apply {
            function,
            arguments,
        } => {
            let valid_head = if let Some(arity) = recursive_arity(function) {
                arguments.len() >= arity
                    && arguments
                        .get(position)
                        .is_some_and(|argument| descent(argument, locals) == Descent::Smaller)
            } else {
                decreases(function, recursive, choice, position, locals)
            };
            valid_head
                && arguments
                    .iter()
                    .all(|argument| decreases(argument, recursive, choice, position, locals))
        }
        Term::Global(_) => recursive_arity(term).is_none(),
        Term::Overloaded {
            id,
            candidates,
            arguments,
            ..
        } => {
            let picked = choice(*id);
            let recursive_call = candidates
                .iter()
                .filter(|candidate| {
                    picked
                        .as_ref()
                        .is_none_or(|picked| *picked == candidate.name)
                })
                .filter_map(|candidate| recursive.get(candidate.name.as_str()))
                .all(|arity| {
                    arguments.len() >= *arity
                        && arguments
                            .get(position)
                            .is_some_and(|argument| descent(argument, locals) == Descent::Smaller)
                });
            recursive_call
                && arguments
                    .iter()
                    .all(|argument| decreases(argument, recursive, choice, position, locals))
        }
        Term::FunctionType {
            parameter_type,
            result,
            ..
        } => {
            if !decreases(parameter_type, recursive, choice, position, locals) {
                return false;
            }
            locals.push(Descent::Unrelated);
            let valid = decreases(result, recursive, choice, position, locals);
            locals.pop();
            valid
        }
        Term::Function { body } => {
            locals.push(Descent::Unrelated);
            let valid = decreases(body, recursive, choice, position, locals);
            locals.pop();
            valid
        }
        Term::Match { subject, cases } => {
            decreases(subject, recursive, choice, position, locals)
                && cases.iter().all(|case| {
                    bind_pattern(&case.pattern, descent(subject, locals), locals);
                    let valid = decreases(&case.result, recursive, choice, position, locals);
                    locals.truncate(original_length);
                    valid
                })
        }
        _ => all_children(term, |child| {
            decreases(child, recursive, choice, position, locals)
        }),
    }
}

fn bind_pattern(pattern: &Pattern, subject: Descent, locals: &mut Vec<Descent>) {
    // A constructor's field, and a record's, is part of the value matched.
    let field = match subject {
        Descent::Unrelated => Descent::Unrelated,
        Descent::Original | Descent::Smaller => Descent::Smaller,
    };
    match pattern {
        Pattern::Binding => locals.push(subject),
        Pattern::Constructor { arguments, .. } => {
            for argument in arguments {
                bind_pattern(argument, field, locals);
            }
        }
        Pattern::Record { entries, .. } => {
            for argument in Pattern::record_patterns(entries) {
                bind_pattern(argument, field, locals);
            }
        }
    }
}

fn all_children<'term>(term: &'term Term, mut visit: impl FnMut(&'term Term) -> bool) -> bool {
    match term {
        Term::FunctionType {
            parameter_type,
            result,
            ..
        } => visit(parameter_type) && visit(result),
        Term::Function { body } => visit(body),
        Term::Apply {
            function,
            arguments,
        } => visit(function) && arguments.iter().all(visit),
        Term::Match { subject, cases } => {
            visit(subject) && cases.iter().all(|case| visit(&case.result))
        }
        Term::List(elements)
        | Term::Overloaded {
            arguments: elements,
            ..
        } => elements.iter().all(visit),
        Term::Annotated { term, r#type } => visit(term) && visit(r#type),
        Term::Located { term, .. } => visit(term),
        Term::RecordType(fields) => fields.iter().all(|field| {
            field.types.iter().all(&mut visit) && field.default.iter().flatten().all(&mut visit)
        }),
        Term::Record { entries, .. } => entries.iter().flat_map(|entry| &entry.values).all(visit),
        Term::Fields(values) => values.iter().all(visit),
        Term::Type
        | Term::Kind
        | Term::Local(_)
        | Term::Global(_)
        | Term::Implicit { .. }
        | Term::Natural(_)
        | Term::Integer(_)
        | Term::Text(_) => true,
    }
}
