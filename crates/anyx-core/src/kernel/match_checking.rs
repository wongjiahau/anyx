//! Check constructor patterns and coverage at the subject's indices.

use super::super::{Case, Neutral, Pattern, Quantity, RecordEntry, Signature, Term, Value};
use super::index_unification::data_application;
use super::{CheckingError, Scope};
use std::collections::HashMap;

#[derive(Clone, Default)]
pub(super) struct DataFamilies {
    families: HashMap<String, Family>,
    /// How an overloaded constructor is written, `red` for `red : Colour`.
    written: HashMap<String, String>,
}

#[derive(Clone)]
struct Family {
    arity: usize,
    constructors: Vec<Constructor>,
}

#[derive(Clone)]
struct Constructor {
    name: String,
    arity: usize,
}

impl DataFamilies {
    pub(super) fn register(&mut self, family: &Signature, constructors: &[Signature]) {
        self.families.insert(
            family.name.clone(),
            Family {
                arity: family.parameter_types.len(),
                constructors: constructors
                    .iter()
                    .map(|constructor| Constructor {
                        name: constructor.name.clone(),
                        arity: constructor.parameter_types.len(),
                    })
                    .collect(),
            },
        );
    }

    /// Records that each of `members` is written `name`.
    pub(super) fn register_overloads(&mut self, name: &str, members: &[String]) {
        for member in members {
            self.written.insert(member.clone(), name.to_owned());
        }
    }

    fn written<'name>(&'name self, constructor: &'name str) -> &'name str {
        self.written
            .get(constructor)
            .map_or(constructor, String::as_str)
    }

    fn family<'value>(&self, data_type: &'value Value) -> Option<(&Family, &'value [Value])> {
        let (global, indices) = data_application(data_type)?;
        let family = self.families.get(&global.name)?;
        (indices.len() == family.arity).then_some((family, indices))
    }
}

#[derive(Clone)]
struct Column {
    value: Value,
    value_type: Value,
    /// How often a pattern that binds it may use it.
    quantity: Quantity,
}

impl Scope<'_> {
    pub(super) fn check_match(
        &self,
        subject: &Term,
        cases: &[Case],
        expected: &Value,
    ) -> Result<(), CheckingError> {
        let (subject_type, quantity) = self.subject_type(subject)?;
        // A case that only binds, as `LET total BE ... IN`, takes any value.
        let takes_apart = cases.is_empty()
            || cases
                .iter()
                .any(|case| !matches!(case.pattern, Pattern::Binding));
        if takes_apart && !matches!(subject_type, Value::RecordType { .. }) {
            self.data_families
                .family(&subject_type)
                .ok_or(CheckingError::MatchNeedsData)?;
        }
        let mut coverage = self.clone();
        let column = Column {
            value: coverage.fresh_value(),
            value_type: subject_type.clone(),
            quantity,
        };
        let columns = [column];
        let mut earlier = Vec::new();
        self.check_each_case(cases.iter().enumerate(), |(position, case)| {
            let mut scope = self.clone();
            let subject_value = if matches!(subject, Term::Local(_))
                && let value @ Value::Neutral(Neutral::Local(_)) =
                    self.definitions.evaluate(subject, &self.environment)?
            {
                value
            } else {
                scope.fresh_value()
            };
            scope.check_pattern(
                &case.pattern,
                &Column {
                    value: subject_value,
                    value_type: subject_type.clone(),
                    quantity,
                },
            )?;
            let row = vec![&case.pattern];
            if coverage
                .uncovered(&earlier, &row, &columns, true)?
                .is_none()
            {
                return Err(CheckingError::RedundantCase(position + 1));
            }
            scope.check_value(&case.result, expected)?;
            earlier.push(row);
            scope.leave(self.local_types.len())
        })?;

        if let Some(mut uncovered) =
            coverage.uncovered(&earlier, &[&Pattern::Binding], &columns, true)?
        {
            let mut binding_names = (1..)
                .map(|number| format!("field{number}"))
                .filter(|name| !self.globals.contains_key(name));
            let pattern = format_pattern(&uncovered.remove(0), &mut binding_names);
            return Err(CheckingError::NonExhaustiveMatch { pattern });
        }
        Ok(())
    }

    fn check_pattern(&mut self, pattern: &Pattern, column: &Column) -> Result<(), CheckingError> {
        let value_type = self.refine(&column.value_type)?;
        let (name, candidates, id, arguments) = match pattern {
            Pattern::Binding => {
                self.bind_parameter(value_type, self.refine(&column.value)?, column.quantity);
                return Ok(());
            }
            Pattern::Record { id, entries, rest } => {
                let Value::RecordType {
                    environment,
                    fields,
                } = &value_type
                else {
                    return Err(CheckingError::MatchNeedsData);
                };
                let taken = self.record_pattern_slots(entries, *rest, fields)?;
                let record_type = self
                    .definitions
                    .read_back(&value_type, self.refinements.len())?;
                self.definitions.5.insert(
                    *id,
                    super::super::RecordPatternLayout {
                        taken: taken.clone(),
                        record_type,
                    },
                );
                let slots = self
                    .open_record(&column.value, environment, fields)?
                    .ok_or_else(|| CheckingError::ImpossiblePattern("{ }".to_owned()))?;
                for (pattern, slot) in Pattern::record_patterns(entries).zip(taken) {
                    let (value, value_type) = slots[slot].clone();
                    self.check_pattern(
                        pattern,
                        &Column {
                            value,
                            value_type,
                            // A record's fields are kept any number of times.
                            quantity: Quantity::Many.times(column.quantity),
                        },
                    )?;
                }
                return Ok(());
            }
            Pattern::Constructor {
                name,
                candidates,
                id,
                arguments,
            } => (name, candidates, id, arguments),
        };
        // A name alone, where the value isn't data, was meant to bind it.
        let (family, _) = self.data_families.family(&value_type).ok_or_else(|| {
            if arguments.is_empty() {
                CheckingError::ConstructorAsBinder(name.clone())
            } else {
                CheckingError::MatchNeedsData
            }
        })?;
        let constructor = family
            .constructors
            .iter()
            .find(|constructor| candidates.contains(&constructor.name))
            .ok_or_else(|| CheckingError::WrongPatternConstructor(name.clone()))?;
        if let Some(id) = id {
            self.definitions.1.insert(
                *id,
                super::super::Global {
                    name: constructor.name.clone(),
                    kind: crate::lowering::GlobalKind::Constructor,
                },
            );
        }
        if arguments.len() != constructor.arity {
            return Err(CheckingError::WrongPatternArgumentCount {
                constructor: name.clone(),
                expected: constructor.arity,
                actual: arguments.len(),
            });
        }

        let fields = self
            .open_constructor(column, constructor)?
            .ok_or_else(|| CheckingError::ImpossiblePattern(name.clone()))?;
        for (argument, field) in arguments.iter().zip(&fields) {
            self.check_pattern(argument, field)?;
        }
        Ok(())
    }

    // Introduce all fields before checking nested patterns so the result
    // indices can determine the types of those fields.
    fn open_constructor(
        &mut self,
        column: &Column,
        constructor: &Constructor,
    ) -> Result<Option<Vec<Column>>, CheckingError> {
        let subject_type = self.refine(&column.value_type)?;
        let (family, indices) = data_application(&subject_type).expect("known data family");
        let (global, constructor_type) = &self.globals[&constructor.name];
        let mut constructor_type = self.definitions.evaluate(constructor_type, &[])?;
        let mut fields = Vec::new();
        for _ in 0..constructor.arity {
            let Value::FunctionType {
                quantity,
                parameter_type,
                result,
            } = constructor_type
            else {
                return Err(CheckingError::ExpectedFunctionType);
            };
            let value = self.fresh_value();
            constructor_type = self.definitions.instantiate(&result, value.clone())?;
            fields.push(Column {
                value,
                value_type: *parameter_type,
                quantity: quantity.times(column.quantity),
            });
        }
        let (result_family, result_indices) =
            data_application(&constructor_type).ok_or(CheckingError::TypeMismatch)?;
        if result_family != family || result_indices.len() != indices.len() {
            return Err(CheckingError::TypeMismatch);
        }
        if !self.unify_indices(indices, result_indices)?
            || !self.unify_indices(
                std::slice::from_ref(&column.value),
                &[Value::constructor(
                    global.clone(),
                    fields.iter().map(|field| field.value.clone()).collect(),
                )],
            )?
        {
            return Ok(None);
        }
        Ok(Some(fields))
    }

    // Find a row matched by the candidate and by none of the earlier rows.
    fn uncovered(
        &self,
        earlier: &[Vec<&Pattern>],
        candidate: &[&Pattern],
        columns: &[Column],
        match_subject: bool,
    ) -> Result<Option<Vec<Pattern>>, CheckingError> {
        let Some((first, remaining)) = candidate.split_first() else {
            return Ok(earlier.is_empty().then(Vec::new));
        };
        let column = &columns[0];
        let value_type = self.refine(&column.value_type)?;
        if let Value::RecordType {
            environment,
            fields,
        } = &value_type
            && (matches!(first, Pattern::Record { .. })
                || earlier
                    .iter()
                    .any(|row| matches!(row[0], Pattern::Record { .. })))
        {
            // A record has one way to be made: take every slot apart.
            let mut scope = self.clone();
            let Some(slots) = scope.open_record(&column.value, environment, fields)? else {
                return Ok(None);
            };
            let count = slots.len();
            let mut specialized_columns: Vec<_> = slots
                .into_iter()
                .map(|(value, value_type)| Column {
                    value,
                    value_type,
                    quantity: Quantity::Many,
                })
                .collect();
            specialized_columns.extend_from_slice(&columns[1..]);
            let specialized: Vec<Vec<&Pattern>> = earlier
                .iter()
                .map(|row| {
                    let mut fields = self.record_arguments(row[0], count);
                    fields.extend_from_slice(&row[1..]);
                    fields
                })
                .collect();
            let mut candidate = self.record_arguments(first, count);
            candidate.extend_from_slice(remaining);
            return Ok(scope
                .uncovered(&specialized, &candidate, &specialized_columns, false)?
                .map(|mut witness| {
                    let mut slots = witness.drain(..count);
                    let entries = fields
                        .iter()
                        .map(|field| RecordEntry {
                            name: field.name.clone(),
                            values: slots.by_ref().take(field.types.len()).collect(),
                        })
                        .collect();
                    drop(slots);
                    witness.insert(
                        0,
                        Pattern::Record {
                            id: crate::lowering::OverloadIdentifier::fresh(),
                            entries,
                            rest: false,
                        },
                    );
                    witness
                }));
        }
        let family = self.data_families.family(&value_type);

        if let Pattern::Constructor {
            candidates,
            arguments,
            ..
        } = first
        {
            // The branch checker has already validated the pattern's family
            // and arity. Earlier column refinements may have changed its type.
            let Some((family, _)) = family else {
                return Ok(None);
            };
            let Some(constructor) = family
                .constructors
                .iter()
                .find(|constructor| candidates.contains(&constructor.name))
            else {
                return Ok(None);
            };
            return self.uncovered_constructor(
                earlier,
                remaining,
                columns,
                constructor,
                arguments.iter(),
            );
        }

        let heads: Vec<_> = earlier
            .iter()
            .filter_map(|row| match row[0] {
                Pattern::Constructor { candidates, .. } => Some(candidates),
                Pattern::Binding | Pattern::Record { .. } => None,
            })
            .collect();
        if (match_subject || !heads.is_empty())
            && let Some((family, _)) = family
        {
            // Try unmentioned constructors first to keep missing patterns short.
            for constructor in family
                .constructors
                .iter()
                .filter(|constructor| !heads.iter().any(|head| head.contains(&constructor.name)))
                .chain(family.constructors.iter().filter(|constructor| {
                    heads.iter().any(|head| head.contains(&constructor.name))
                }))
            {
                if let Some(witness) = self.uncovered_constructor(
                    earlier,
                    remaining,
                    columns,
                    constructor,
                    std::iter::repeat_n(&Pattern::Binding, constructor.arity),
                )? {
                    return Ok(Some(witness));
                }
            }
            return Ok(None);
        }

        if let Some((family, _)) = family
            && family.arity != 0
        {
            // An uninspected indexed field can be empty by index conflict.
            // Stop at its immediate constructors to bound the search.
            let mut possible = false;
            for constructor in &family.constructors {
                if self
                    .clone()
                    .open_constructor(column, constructor)?
                    .is_some()
                {
                    possible = true;
                    break;
                }
            }
            if !possible {
                return Ok(None);
            }
        }

        // Columns with only bindings need no further constructor inspection.
        let defaults: Vec<_> = earlier
            .iter()
            .filter(|row| matches!(row[0], Pattern::Binding))
            .map(|row| row[1..].to_vec())
            .collect();
        Ok(self
            .uncovered(&defaults, remaining, &columns[1..], false)?
            .map(|mut witness| {
                witness.insert(0, Pattern::Binding);
                witness
            }))
    }

    /// What a pattern says of each of a record's `count` slots: what its
    /// entries take apart, and a binding for any other.
    fn record_arguments<'pattern>(
        &self,
        pattern: &'pattern Pattern,
        count: usize,
    ) -> Vec<&'pattern Pattern> {
        let mut arguments = vec![&Pattern::Binding; count];
        if let Pattern::Record { id, entries, .. } = pattern
            && let Some(layout) = self.definitions.5.get(id)
        {
            for (pattern, slot) in Pattern::record_patterns(entries).zip(&layout.taken) {
                arguments[*slot] = pattern;
            }
        }
        arguments
    }

    fn uncovered_constructor<'pattern>(
        &self,
        earlier: &[Vec<&Pattern>],
        remaining: &[&'pattern Pattern],
        columns: &[Column],
        constructor: &Constructor,
        arguments: impl Iterator<Item = &'pattern Pattern>,
    ) -> Result<Option<Vec<Pattern>>, CheckingError> {
        let mut scope = self.clone();
        let Some(mut specialized_columns) = scope.open_constructor(&columns[0], constructor)?
        else {
            return Ok(None);
        };
        specialized_columns.extend_from_slice(&columns[1..]);
        let specialized = specialize(earlier, &constructor.name, constructor.arity);
        let candidate: Vec<_> = arguments.chain(remaining.iter().copied()).collect();
        Ok(scope
            .uncovered(&specialized, &candidate, &specialized_columns, false)?
            .map(|mut witness| {
                let arguments = witness.drain(..constructor.arity).collect();
                witness.insert(
                    0,
                    Pattern::Constructor {
                        name: self.data_families.written(&constructor.name).to_owned(),
                        candidates: vec![constructor.name.clone()],
                        id: None,
                        arguments,
                    },
                );
                witness
            }))
    }
}

fn specialize<'pattern>(
    rows: &[Vec<&'pattern Pattern>],
    constructor: &str,
    arity: usize,
) -> Vec<Vec<&'pattern Pattern>> {
    rows.iter()
        .filter_map(|row| {
            let fields: Vec<_> = match row[0] {
                Pattern::Binding => vec![&Pattern::Binding; arity],
                Pattern::Constructor {
                    candidates,
                    arguments,
                    ..
                } if candidates.iter().any(|candidate| candidate == constructor) => {
                    arguments.iter().collect()
                }
                Pattern::Constructor { .. } | Pattern::Record { .. } => return None,
            };
            Some(fields.into_iter().chain(row[1..].iter().copied()).collect())
        })
        .collect()
}

fn format_pattern(pattern: &Pattern, binding_names: &mut impl Iterator<Item = String>) -> String {
    match pattern {
        Pattern::Binding => binding_names.next().expect("fresh pattern binding"),
        Pattern::Constructor {
            name, arguments, ..
        } => {
            let mut arguments = arguments.iter();
            // The canonical call name uses a standalone underscore for each argument slot.
            name.split(' ')
                .map(|part| {
                    if part == "_" {
                        let argument = arguments.next().expect("constructor pattern argument");
                        format!("({})", format_pattern(argument, binding_names))
                    } else {
                        part.to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        }
        Pattern::Record { entries, rest, .. } => {
            let mut written: Vec<_> = entries
                .iter()
                .map(|entry| {
                    let mut values = entry.values.iter();
                    let mut value = || {
                        format!(
                            "({})",
                            format_pattern(values.next().expect("record slot"), binding_names)
                        )
                    };
                    entry
                        .name
                        .split(' ')
                        .map(|part| {
                            if part == "_" {
                                value()
                            } else {
                                part.to_owned()
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .collect();
            if *rest {
                written.push("ETC".to_owned());
            }
            format!("{{ {} }}", written.join(", "))
        }
    }
}
