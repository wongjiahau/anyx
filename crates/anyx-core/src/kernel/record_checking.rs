//! Records: a record type is a telescope of fields, each slot's type in
//! scope of the slots before it, as a constructor's fields are. A record is
//! its values, one for each slot, and two record types are the same when
//! their fields are: the same words, in the same order, with the same types
//! and defaults.

use super::super::evaluation::{RecordLayout, RecordSlot as Slot};
use super::super::{Environment, Pattern, Quantity, RecordEntry, RecordField, Value};
use super::{CheckingError, Scope, StatedProblem};

/// How a field is written in a message: its name, `between _ and _`, or
/// `_` for a field that is its value alone.
pub(super) fn field_text(name: &str) -> String {
    format!("the field `{name}`")
}

impl Scope<'_> {
    /// The universe of `RECORD { ... }`: `Kind` when a slot holds a type,
    /// and `Type` otherwise. Each default is checked against its field.
    ///
    /// A default whose type names the slots before it may fit only some of
    /// their values, as `obviously` fits `((parts) are distinct) holds`
    /// only when they are. Such a default is checked here if it fits every
    /// value, and otherwise against each record that leaves its field out.
    pub(super) fn record_universe(&self, fields: &[RecordField]) -> Result<Value, CheckingError> {
        let mut scope = self.erased();
        let mut universe = Value::Type;
        let mut slots = 0;
        for field in fields {
            // The field's types are checked first, so a default is
            // checked against types whose calls are resolved.
            let before_field = scope.clone();
            for slot_type in &field.types {
                if matches!(scope.type_universe(slot_type)?, Value::Kind) {
                    universe = Value::Kind;
                }
                let slot_type = scope.definitions.evaluate(slot_type, &scope.environment)?;
                scope.push_parameter(slot_type, Quantity::Many);
            }
            if let Some(defaults) = &field.default {
                if defaults.len() != field.types.len() {
                    return Err(CheckingError::TypeMismatch);
                }
                // A default is in scope of the slots before its field; its
                // later slots' types see its earlier values.
                let mut typing = before_field.environment.clone();
                for (position, (slot_type, default)) in field.types.iter().zip(defaults).enumerate()
                {
                    let dependent = names_slot_before(slot_type, slots + position);
                    let slot_type = before_field.definitions.evaluate(slot_type, &typing)?;
                    let checked =
                        scope.try_candidate(|| before_field.check_value(default, &slot_type));
                    if !dependent {
                        checked?;
                    }
                    typing.push(
                        before_field
                            .definitions
                            .evaluate(default, &before_field.environment)?,
                    );
                }
            }
            slots += field.types.len();
        }
        // Fields may share a name, as overloads do, when an entry can tell
        // them apart: at some slot, both types ground and different.
        for (position, field) in fields.iter().enumerate() {
            for earlier in &fields[..position] {
                let apart = earlier.name != field.name
                    || earlier.types.len() != field.types.len()
                    || earlier.types.iter().zip(&field.types).any(|(left, right)| {
                        super::is_ground(left) && super::is_ground(right) && left != right
                    });
                if !apart {
                    return Err(CheckingError::FieldsClash(field.name.clone()));
                }
            }
        }
        Ok(universe)
    }

    /// Check `{ ... }` against a record type: find the entry that fills
    /// each field, in the type's order, and record where each slot's value
    /// comes from.
    /// A record's values, one per slot in its type's order: each checked
    /// against its slot's type, given the values before it.
    pub(super) fn check_fields(
        &self,
        values: &[super::super::Term],
        environment: &Environment,
        fields: &[RecordField],
    ) -> Result<(), CheckingError> {
        let slot_types: Vec<_> = fields.iter().flat_map(|field| &field.types).collect();
        if slot_types.len() != values.len() {
            return Err(CheckingError::TypeMismatch);
        }
        let mut typing = environment.clone();
        for (slot_type, value) in slot_types.into_iter().zip(values) {
            let slot_type = self.definitions.evaluate(slot_type, &typing)?;
            self.check_argument(value, &slot_type, Quantity::Many)?;
            typing.push(self.definitions.evaluate(value, &self.environment)?);
        }
        Ok(())
    }

    pub(super) fn check_record(
        &self,
        id: crate::lowering::OverloadIdentifier,
        entries: &[RecordEntry],
        environment: &Environment,
        fields: &[RecordField],
    ) -> Result<(), CheckingError> {
        let depth = self.refinements.len();
        // The type's environment with the values given so far, to type
        // each slot; and with fresh locals, to read each default back in
        // scope of the slots before its field only.
        let mut typing = environment.clone();
        let mut opened = environment.clone();
        let mut used = vec![false; entries.len()];
        let mut layout = Vec::new();
        let mut slots = 0;
        for field in fields {
            // An entry fills the field of its name; where several fields
            // share it, the first, in order, whose types its values fit.
            let shared = fields
                .iter()
                .filter(|other| other.name == field.name)
                .count()
                > 1;
            let mut found = None;
            for (position, entry) in entries.iter().enumerate() {
                if used[position] || entry.name != field.name {
                    continue;
                }
                if shared {
                    let mut candidate_typing = typing.clone();
                    let result = self.try_candidate(|| {
                        self.check_record_entry(entry, field, &mut candidate_typing)
                    });
                    if result.is_err() {
                        continue;
                    }
                    typing = candidate_typing;
                } else {
                    self.check_record_entry(entry, field, &mut typing)?;
                }
                found = Some(position);
                break;
            }
            match found {
                Some(position) => {
                    used[position] = true;
                    layout.extend((0..field.types.len()).map(|value| Slot::Entry {
                        entry: position,
                        value,
                    }));
                }
                None => {
                    let Some(defaults) = &field.default else {
                        return Err(CheckingError::RecordFieldMissing(field_text(&field.name)));
                    };
                    let before = typing.clone();
                    // Each slot's type for the values before it, and the
                    // default checked against it: a default whose type
                    // names those values may fit only some of them.
                    for (slot_type, default) in field.types.iter().zip(defaults) {
                        let slot_type = self.definitions.evaluate(slot_type, &typing)?;
                        let value = self.definitions.evaluate(default, &before)?;
                        let written = self.definitions.read_back(&value, depth)?;
                        if self
                            .try_candidate(|| {
                                self.check_argument(&written, &slot_type, Quantity::Many)
                            })
                            .is_err()
                        {
                            let expected = self.definitions.read_back(&slot_type, depth)?;
                            return Err(CheckingError::DefaultDoesNotHold(
                                stated_problems(&expected).unwrap_or_else(|| {
                                    vec![StatedProblem {
                                        message: format!(
                                            "{} is left out, and its default doesn't fit `{}`",
                                            field_text(&field.name),
                                            super::super::written(&expected)
                                        ),
                                        literals: Vec::new(),
                                    }]
                                }),
                            ));
                        }
                        typing.push(value);
                    }
                    for default in defaults {
                        let read = self.definitions.read_back(
                            &self.definitions.evaluate(default, &opened)?,
                            depth + slots,
                        )?;
                        // Only the slots before the field: indices below
                        // `slots`. Anything else is a local outside it.
                        let read = super::super::implicit::reindex(
                            &read,
                            &|index| (index < slots).then_some(index),
                            0,
                        )
                        .ok_or(CheckingError::DefaultNamesOuterLocal)?;
                        layout.push(Slot::Default(read));
                    }
                }
            }
            for _ in &field.types {
                opened.push(super::fresh_local(depth + slots));
                slots += 1;
            }
        }
        if let Some(position) = used.iter().position(|used| !used) {
            return Err(CheckingError::RecordEntryFitsNoField(field_text(
                &entries[position].name,
            )));
        }
        let record_type = self.definitions.read_back(
            &Value::RecordType {
                environment: environment.clone(),
                fields: fields.to_vec(),
            },
            depth,
        )?;
        self.definitions.4.insert(
            id,
            RecordLayout {
                slots: layout,
                record_type,
            },
        );
        Ok(())
    }

    /// The type of `{ ... }` when none is expected: a field for each entry,
    /// as written, with no default.
    pub(super) fn synthesize_record(
        &self,
        id: crate::lowering::OverloadIdentifier,
        entries: &[RecordEntry],
    ) -> Result<Value, CheckingError> {
        let depth = self.refinements.len();
        let mut fields = Vec::new();
        let mut layout = Vec::new();
        let mut slots = 0;
        for (position, entry) in entries.iter().enumerate() {
            let mut types = Vec::new();
            for (value, written) in entry.values.iter().enumerate() {
                let written_type =
                    self.scaled(Quantity::Many, || self.synthesize_value(written))?;
                let read = self.definitions.read_back(&written_type, depth)?;
                // Past the slots before it, which it doesn't name.
                types.push(
                    super::super::implicit::shift(&read, isize::try_from(slots).unwrap_or(0), 0)
                        .ok_or(CheckingError::TypeMismatch)?,
                );
                layout.push(Slot::Entry {
                    entry: position,
                    value,
                });
                slots += 1;
            }
            fields.push(RecordField {
                name: entry.name.clone(),
                types,
                default: None,
            });
        }
        let record_type = Value::RecordType {
            environment: (0..depth).map(super::fresh_local).collect(),
            fields,
        };
        self.definitions.4.insert(
            id,
            RecordLayout {
                slots: layout,
                record_type: self.definitions.read_back(&record_type, depth)?,
            },
        );
        Ok(record_type)
    }

    fn check_record_entry(
        &self,
        entry: &RecordEntry,
        field: &RecordField,
        typing: &mut Environment,
    ) -> Result<(), CheckingError> {
        if entry.values.len() != field.types.len() {
            return Err(CheckingError::TypeMismatch);
        }
        for (slot_type, written) in field.types.iter().zip(&entry.values) {
            let slot_type = self.definitions.evaluate(slot_type, typing)?;
            self.check_argument(written, &slot_type, Quantity::Many)?;
            typing.push(self.definitions.evaluate(written, &self.environment)?);
        }
        Ok(())
    }

    /// Fresh values for a record's slots, each typed in scope of those
    /// before it, made equal to the value matched.
    pub(super) fn open_record(
        &mut self,
        value: &Value,
        environment: &Environment,
        fields: &[RecordField],
    ) -> Result<Option<Vec<(Value, Value)>>, CheckingError> {
        let mut typing = environment.clone();
        let mut slots = Vec::new();
        for slot_type in fields.iter().flat_map(|field| &field.types) {
            let slot_type = self.definitions.evaluate(slot_type, &typing)?;
            let slot = self.fresh_value();
            typing.push(slot.clone());
            slots.push((slot, slot_type));
        }
        let record = Value::Record(slots.iter().map(|(slot, _)| slot.clone()).collect());
        if !self.unify_indices(std::slice::from_ref(value), &[record])? {
            return Ok(None);
        }
        Ok(Some(slots))
    }

    /// The slot each written pattern takes apart. Entries come in the
    /// type's order, so fields sharing a name are told apart by where they
    /// are; `ETC` lets fields be left out.
    pub(super) fn record_pattern_slots(
        &self,
        entries: &[RecordEntry<Pattern>],
        rest: bool,
        fields: &[RecordField],
    ) -> Result<Vec<usize>, CheckingError> {
        let mut entries = entries.iter().peekable();
        let mut taken = Vec::new();
        let mut slot = 0;
        for field in fields {
            match entries.peek() {
                Some(entry) if entry.name == field.name => {
                    if entry.values.len() != field.types.len() {
                        return Err(CheckingError::TypeMismatch);
                    }
                    taken.extend(slot..slot + field.types.len());
                    entries.next();
                }
                _ if rest => {}
                _ => {
                    return Err(CheckingError::PatternFieldMissing(field_text(&field.name)));
                }
            }
            slot += field.types.len();
        }
        if let Some(entry) = entries.next() {
            return Err(CheckingError::PatternFieldOutOfOrder(field_text(
                &entry.name,
            )));
        }
        Ok(taken)
    }
}

/// Whether `slot_type`, in scope of `slots` slots before it, names one.
fn names_slot_before(slot_type: &super::super::Term, slots: usize) -> bool {
    super::super::implicit::reindex(slot_type, &|index| (index >= slots).then_some(index), 0)
        .is_none()
}

/// A type that states its problems, as `["X" is not a part] are none`: one
/// argument, a list, whose items are written as the messages.
fn stated_problems(expected: &super::super::Term) -> Option<Vec<StatedProblem>> {
    let super::super::Term::Apply { arguments, .. } = expected else {
        return None;
    };
    let [argument] = arguments.as_slice() else {
        return None;
    };
    let items = super::super::list_items(argument)?;
    (!items.is_empty()).then(|| {
        items
            .into_iter()
            .map(|item| {
                let mut literals = Vec::new();
                literals_in(item, &mut literals);
                StatedProblem {
                    message: super::super::written(item),
                    literals,
                }
            })
            .collect()
    })
}

/// The literals written in `term`, each once, in the order written.
fn literals_in(term: &super::super::Term, literals: &mut Vec<String>) {
    use super::super::Term;
    match term {
        Term::Natural(_) | Term::Integer(_) | Term::Text(_) => {
            let written = super::super::written(term);
            if !literals.contains(&written) {
                literals.push(written);
            }
        }
        Term::Apply {
            function,
            arguments,
        } => {
            literals_in(function, literals);
            for argument in arguments {
                literals_in(argument, literals);
            }
        }
        Term::Located { term, .. } => literals_in(term, literals),
        _ => {}
    }
}
