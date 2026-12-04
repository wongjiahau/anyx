//! Macros: `MACRO (IF (condition) THEN (yes) ELSE (no)) = ⁽QUOTE (...)`.
//!
//! A use of a macro, a call whose name holds a keyword, is lowered as the
//! macro's template, with each `UNQUOTE (name)` lowered as what the use
//! wrote in that slot. As that happens in lowering, the kernel and the
//! generators never see a macro, and a macro can do what a function can't
//! in a language that evaluates every argument: `IF` evaluates only the
//! branch its `MATCH` picks.
//!
//! Macros are hygienic. The template is lowered in the scope of the file
//! that declares the macro, seeing none of the use's local names; each
//! argument is lowered in the scope of the use, seeing none of the
//! template's. So a name the template binds can't capture one in an
//! argument, and a name at the use can't capture one in the template.
//! Lowering does it, rather than a pass that rewrites the tree, as only
//! lowering knows what a name refers to.

use crate::parser::{self, Declaration, Document, Entry, Expression};
use anyx::Span;
use std::collections::HashMap;

/// An error in a file, by its index.
pub struct MacroError {
    pub file: usize,
    pub span: Span,
    pub message: String,
}

/// A declared macro, and the file, by index, that declares it.
pub struct Declared<'source> {
    pub file: usize,
    pub public: bool,
    pub declaration: &'source parser::Macro,
}

/// Every macro of `documents`, each file's by its index, by name. A
/// macro's parameters must differ, and its template may unquote only them.
pub fn collect<'source>(
    documents: impl Iterator<Item = &'source Document>,
) -> Result<HashMap<&'source str, Vec<Declared<'source>>>, MacroError> {
    let mut declared: HashMap<&str, Vec<Declared>> = HashMap::new();
    for (file, document) in documents.enumerate() {
        for declaration in &document.declaration {
            let Declaration::Macro(declaration) = declaration else {
                continue;
            };
            let error = |span, message| MacroError {
                file,
                span,
                message,
            };
            let name = &declaration.definition.head.name;
            let mut parameters = Vec::new();
            for binder in &declaration.definition.head.arguments {
                if parameters.contains(&binder.name.value.as_str()) {
                    return Err(error(
                        binder.span,
                        format!(
                            "`{}` names two parameters `{}`",
                            name.text, binder.name.value
                        ),
                    ));
                }
                parameters.push(binder.name.value.as_str());
            }
            if let Some(unknown) = unquoted(&declaration.definition.template.expression)
                .into_iter()
                .find(|binder| !parameters.contains(&binder.name.value.as_str()))
            {
                return Err(error(
                    unknown.span,
                    format!(
                        "`{}` has no parameter `{}` to unquote",
                        name.text, unknown.name.value
                    ),
                ));
            }
            let same = declared.entry(name.text.as_str()).or_default();
            if same.iter().any(|other| other.file == file) {
                return Err(error(
                    name.span,
                    format!("duplicate declaration of the macro `{}`", name.text),
                ));
            }
            same.push(Declared {
                file,
                public: declaration.public.is_some(),
                declaration,
            });
        }
    }
    Ok(declared)
}

/// The `UNQUOTE`s of a template.
fn unquoted(expression: &Expression) -> Vec<&parser::Binder> {
    let mut found = Vec::new();
    let mut pending = vec![expression];
    while let Some(expression) = pending.pop() {
        match expression {
            Expression::Unquote { binder, .. } => found.push(binder),
            Expression::FunctionType {
                parameter, result, ..
            } => pending.extend([&*parameter.r#type, &**result]),
            Expression::Match { subject, cases, .. } => {
                pending.push(subject);
                pending.extend(cases.value.iter().map(|case| &case.result));
            }
            Expression::Ascription { value, r#type, .. } => pending.extend([&**value, &**r#type]),
            Expression::Let { value, body, .. } => pending.extend([&**value, &**body]),
            Expression::Lambda { definition, .. } => pending.push(&definition.body),
            Expression::Using { bind, body, .. } => pending.extend([&**bind, &**body]),
            Expression::Get { action, .. } => pending.push(action),
            Expression::RecordType { fields, .. } => {
                for field in &fields.value {
                    pending.extend(
                        crate::lowering::field_parts(field)
                            .1
                            .into_iter()
                            .map(|slot| &*slot.r#type),
                    );
                    if let parser::Field::Defaulted { entry, .. } = field {
                        pending.push(entry);
                    }
                }
            }
            Expression::MacroUse { arguments, .. } | Expression::Call { arguments, .. } => {
                pending.extend(arguments);
            }
            Expression::Implicit(parameter) => pending.push(&parameter.value.r#type),
            Expression::List(items) => pending.extend(&items.value),
            Expression::RecordValue(entries) => {
                pending.extend(entries.value.iter().map(|entry| match entry {
                    Entry::Unnamed(parser::Spanned { value, .. }) | Entry::Named(value) => value,
                }));
            }
            Expression::Name { .. }
            | Expression::Hole(_)
            | Expression::Number(_)
            | Expression::Text(_) => {}
        }
    }
    found
}
