//! A checked value as JSON, as the generated Rust reads it: a constructor
//! is an object with its name under `kind`, and a record its fields alone.

use crate::field_name;
use crate::model::Schema;
use anyx::Span;
use anyx_core::kernel::{self, RecordSlot, Term, TypeChecker};
use serde_json::Value as Json;

impl Schema {
    /// A value of the normalized type `ty`, where it is known, as JSON, as
    /// the generated server reads it. A record is its values alone, so its
    /// type says its fields.
    pub fn json(&self, value: &Term, ty: Option<&Term>) -> Result<Json, String> {
        Encoder {
            schema: self,
            places: None,
        }
        .value(value, None, ty)
    }

    /// `value` as JSON, as a generated config module reads it: each field
    /// and each item of a list is `{ "value": …, "place": … }`, with what
    /// `place` makes of where `written` writes it, or `null` for a default.
    /// `written` is the term `value` is normalized from, whose parts are
    /// [`Term::Located`], and `checker` checked it.
    pub fn json_with_places(
        &self,
        value: &Term,
        written: &Term,
        ty: Option<&Term>,
        checker: &TypeChecker,
        place: &dyn Fn(Span) -> Json,
    ) -> Result<Json, String> {
        Encoder {
            schema: self,
            places: Some(Places { checker, place }),
        }
        .value(value, Some(written), ty)
    }
}

struct Encoder<'a> {
    schema: &'a Schema,
    /// Set for a config, whose values say where they are written.
    places: Option<Places<'a>>,
}

struct Places<'a> {
    checker: &'a TypeChecker,
    place: &'a dyn Fn(Span) -> Json,
}

impl Encoder<'_> {
    /// A field's value or a list's item.
    fn part(
        &self,
        value: &Term,
        written: Option<&Term>,
        ty: Option<&Term>,
    ) -> Result<Json, String> {
        let json = self.value(value, written, ty)?;
        let Some(places) = &self.places else {
            return Ok(json);
        };
        let place = match written {
            Some(Term::Located { span, .. }) => (places.place)(*span),
            _ => Json::Null,
        };
        Ok(serde_json::json!({ "value": json, "place": place }))
    }

    /// What `written`, a `{ }` value, writes in the slot at `position`;
    /// `None` when it leaves the slot's field out.
    fn written_slot<'term>(
        &self,
        written: Option<&'term Term>,
        position: usize,
    ) -> Option<&'term Term> {
        let Term::Record { id, entries } = written? else {
            return None;
        };
        let layout = self.places.as_ref()?.checker.record_layout(*id)?;
        match layout.slots.get(position)? {
            RecordSlot::Entry { entry, value } => entries.get(*entry)?.values.get(*value),
            RecordSlot::Default(_) => None,
        }
    }

    fn value(
        &self,
        value: &Term,
        written: Option<&Term>,
        ty: Option<&Term>,
    ) -> Result<Json, String> {
        let written = written.map(unlocated);
        Ok(match value {
            Term::Fields(values) => {
                let record_type = ty.ok_or("a record's type isn't known, so it can't be sent")?;
                let constructor = self.schema.record_constructor(record_type)?;
                let types = Schema::record_slot_types(record_type);
                // The prelude's time types travel as their milliseconds.
                if matches!(constructor, "duration _" | "instant _") {
                    return self.value(&values[0], None, types.first().copied());
                }
                let constructor = self.schema.constructor(constructor);
                let mut object = serde_json::Map::new();
                for (position, binder) in constructor.binders.iter().enumerate() {
                    if constructor.erased(position) || constructor.checked_only(position) {
                        continue;
                    }
                    object.insert(
                        field_name(&binder.name),
                        self.part(
                            &values[position],
                            self.written_slot(written, position),
                            types.get(position).copied(),
                        )?,
                    );
                }
                Json::Object(object)
            }
            Term::Text(text) => Json::from(text.clone()),
            Term::Natural(number) => Json::from(
                u64::try_from(*number).map_err(|_| format!("{number} doesn't fit a `u64`"))?,
            ),
            Term::Integer(number) => Json::from(
                i64::try_from(*number).map_err(|_| format!("{number} doesn't fit an `i64`"))?,
            ),
            Term::Annotated { term, .. } => self.value(term, written, ty)?,
            Term::List(items) => {
                let item = ty.and_then(|ty| head(ty)?.1.first());
                let written: &[Term] = match written {
                    Some(Term::List(written)) => written,
                    _ => &[],
                };
                Json::Array(
                    items
                        .iter()
                        .enumerate()
                        .map(|(position, value)| self.part(value, written.get(position), item))
                        .collect::<Result<_, _>>()?,
                )
            }
            _ => {
                let Some((name, arguments)) = head(value) else {
                    return Err("only a value can be sent".to_owned());
                };
                let written = written_arguments(written, arguments.len());
                match name {
                    "true" => Json::Bool(true),
                    "false" => Json::Bool(false),
                    "empty list of _" => Json::Array(Vec::new()),
                    "nothing" | "nothing of _" => Json::Null,
                    // Each takes its item type first.
                    "something of _ is _" => {
                        self.value(&arguments[1], written.get(1), Some(&arguments[0]))?
                    }
                    kernel::LIST_CELL => {
                        let mut items =
                            vec![self.part(&arguments[1], written.get(1), Some(&arguments[0]))?];
                        match self.value(&arguments[2], written.get(2), ty)? {
                            Json::Array(rest) => items.extend(rest),
                            _ => return Err("a list ends in a list".to_owned()),
                        }
                        Json::Array(items)
                    }
                    _ => {
                        let constructor = self.schema.constructor(name);
                        let data = self.schema.data(&constructor.data);
                        let mut object = serde_json::Map::new();
                        if !data.record {
                            object.insert("kind".to_owned(), Json::from(constructor.kind()));
                        }
                        for (position, binder) in constructor.binders.iter().enumerate() {
                            if constructor.erased(position) || constructor.checked_only(position) {
                                continue;
                            }
                            // A field's type naming an earlier field isn't
                            // closed, so only a closed one says what it is.
                            let field_type =
                                Some(&binder.kernel_type).filter(|ty| !mentions_local(ty));
                            object.insert(
                                field_name(&binder.name),
                                self.part(&arguments[position], written.get(position), field_type)?,
                            );
                        }
                        Json::Object(object)
                    }
                }
            }
        })
    }
}

fn unlocated(mut term: &Term) -> &Term {
    while let Term::Located { term: inner, .. } = term {
        term = inner;
    }
    term
}

/// The arguments of `written`, a constructor's call, when it has `count`,
/// and none when it was worked out instead.
fn written_arguments(written: Option<&Term>, count: usize) -> &[Term] {
    match written {
        Some(Term::Apply { arguments, .. } | Term::Overloaded { arguments, .. })
            if arguments.len() == count =>
        {
            arguments
        }
        _ => &[],
    }
}

/// Whether a normalized term names a local.
pub(crate) fn mentions_local(term: &Term) -> bool {
    match term {
        Term::Local(_) => true,
        Term::Apply {
            function,
            arguments,
        } => mentions_local(function) || arguments.iter().any(mentions_local),
        Term::List(items) | Term::Fields(items) => items.iter().any(mentions_local),
        Term::RecordType(fields) => fields.iter().any(|field| {
            field.types.iter().any(mentions_local)
                || field.default.iter().flatten().any(mentions_local)
        }),
        _ => false,
    }
}

/// The constructor or function a value applies, and its arguments.
pub(crate) fn head(term: &Term) -> Option<(&str, &[Term])> {
    match term {
        Term::Global(global) => Some((global.name.as_str(), &[])),
        Term::Apply {
            function,
            arguments,
        } => match function.as_ref() {
            Term::Global(global) => Some((global.name.as_str(), arguments.as_slice())),
            _ => None,
        },
        _ => None,
    }
}
