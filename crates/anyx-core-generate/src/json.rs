//! A checked value as JSON, as the generated Rust reads it: a constructor
//! is an object with its name under `kind`, and a record its fields alone.

use crate::field_name;
use crate::model::Schema;
use anyx_core::kernel::{self, Term};

impl Schema {
    /// A value of the normalized type `ty`, where it is known, as JSON, as
    /// the generated server reads it. A record is its values alone, so its
    /// type says its fields.
    pub fn json(&self, value: &Term, ty: Option<&Term>) -> Result<serde_json::Value, String> {
        use serde_json::Value as Json;
        Ok(match value {
            Term::Fields(values) => {
                let record_type = ty.ok_or("a record's type isn't known, so it can't be sent")?;
                let constructor = self.record_constructor(record_type)?;
                let types = Schema::record_slot_types(record_type);
                // The prelude's time types travel as their milliseconds.
                if matches!(constructor, "duration _" | "instant _") {
                    return self.json(&values[0], types.first().copied());
                }
                let constructor = self.constructor(constructor);
                let mut object = serde_json::Map::new();
                for (position, binder) in constructor.binders.iter().enumerate() {
                    if constructor.erased(position) || constructor.checked_only(position) {
                        continue;
                    }
                    object.insert(
                        field_name(&binder.name),
                        self.json(&values[position], types.get(position).copied())?,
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
            Term::Annotated { term, .. } => self.json(term, ty)?,
            Term::List(items) => {
                let item = ty.and_then(|ty| head(ty)?.1.first());
                Json::Array(
                    items
                        .iter()
                        .map(|value| self.json(value, item))
                        .collect::<Result<_, _>>()?,
                )
            }
            _ => {
                let Some((name, arguments)) = head(value) else {
                    return Err("only a value can be sent".to_owned());
                };
                match name {
                    "true" => Json::Bool(true),
                    "false" => Json::Bool(false),
                    "nothing" | "nothing of _" | "empty list of _" => {
                        if name == "empty list of _" {
                            Json::Array(Vec::new())
                        } else {
                            Json::Null
                        }
                    }
                    // Each takes its item type first.
                    "something of _ is _" => self.json(&arguments[1], Some(&arguments[0]))?,
                    kernel::LIST_CELL => {
                        let mut items = vec![self.json(&arguments[1], Some(&arguments[0]))?];
                        match self.json(&arguments[2], ty)? {
                            Json::Array(rest) => items.extend(rest),
                            _ => return Err("a list ends in a list".to_owned()),
                        }
                        Json::Array(items)
                    }
                    _ => {
                        let constructor = self.constructor(name);
                        let data = self.data(&constructor.data);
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
                                self.json(&arguments[position], field_type)?,
                            );
                        }
                        Json::Object(object)
                    }
                }
            }
        })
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
