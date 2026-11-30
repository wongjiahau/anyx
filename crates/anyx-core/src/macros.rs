//! Macros: `MACRO (IF (condition) THEN (yes) ELSE (no)) IS ⁽QUOTE (...)`.
//!
//! A use of a macro, a call whose name holds a keyword, is rewritten into the
//! macro's template before lowering, with each `UNQUOTE (name)` replaced by
//! what the use wrote in that slot. Lowering, the kernel and the generators
//! never see a macro. Since the rewrite comes before evaluation, a macro can
//! do what a function can't in a language that evaluates every argument:
//! `IF` evaluates only the branch its `MATCH` picks.
//!
//! The template is read where the macro is used: a name in it means what it
//! means there, not where the macro is declared.

use crate::parser::{
    self, Case, Declaration, Document, Entry, Expression, Head, HeadArgument, Parameter, Pattern,
    support::{CallName, Spanned},
};
use anyx::{NamePart, Span};
use std::collections::HashMap;

/// An error in a file, by its index.
pub struct MacroError {
    pub file: usize,
    pub span: Span,
    pub message: String,
}

struct Declared {
    file: usize,
    public: bool,
    declaration: parser::Macro,
}

/// Every macro the files declare.
pub struct Macros {
    declared: HashMap<String, Vec<Declared>>,
}

impl Macros {
    /// The macros of `documents`, each file's by its index. A macro's
    /// parameters must differ, and its template may unquote only them.
    pub fn collect<'a>(documents: impl Iterator<Item = &'a Document>) -> Result<Self, MacroError> {
        let mut declared: HashMap<String, Vec<Declared>> = HashMap::new();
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
                let name = &declaration.head.name;
                let mut parameters = Vec::new();
                for binder in &declaration.head.arguments {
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
                if let Some(unknown) = unquoted(&declaration.template.expression)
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
                let same = declared.entry(name.text.clone()).or_default();
                if same.iter().any(|other| other.file == file) {
                    return Err(error(
                        name.span,
                        format!("duplicate declaration of the macro `{}`", name.text),
                    ));
                }
                same.push(Declared {
                    file,
                    public: declaration.public.is_some(),
                    declaration: declaration.clone(),
                });
            }
        }
        Ok(Self { declared })
    }

    /// Expand every macro use in `document`, the file `file`, which uses
    /// the files `uses`.
    pub fn expand_document(
        &self,
        file: usize,
        uses: &[usize],
        document: &mut Document,
    ) -> Result<(), MacroError> {
        let mut scope = Scope {
            macros: self,
            file,
            uses,
            expanding: Vec::new(),
        };
        for declaration in &mut document.declaration {
            scope.declaration(declaration)?;
        }
        Ok(())
    }

    /// Expand every macro use in `expression`, as written in the file `file`.
    pub fn expand_expression(
        &self,
        file: usize,
        uses: &[usize],
        expression: &mut Expression,
    ) -> Result<(), MacroError> {
        Scope {
            macros: self,
            file,
            uses,
            expanding: Vec::new(),
        }
        .expression(expression)
    }
}

struct Scope<'a> {
    macros: &'a Macros,
    file: usize,
    uses: &'a [usize],
    /// The macros whose templates are being expanded, to refuse one that
    /// uses itself.
    expanding: Vec<String>,
}

impl Scope<'_> {
    fn error(&self, span: Span, message: String) -> MacroError {
        MacroError {
            file: self.file,
            span,
            message,
        }
    }

    fn declaration(&mut self, declaration: &mut Declaration) -> Result<(), MacroError> {
        match declaration {
            // A template is expanded where it is used.
            Declaration::Use(_) | Declaration::Macro(_) => Ok(()),
            Declaration::Data(data) => {
                self.declared(&mut data.declared)?;
                for constructor in &mut data.constructors.value {
                    match constructor {
                        parser::Constructor::Returning { head, r#type, .. } => {
                            self.head(head)?;
                            self.expression(r#type)?;
                        }
                        parser::Constructor::Head(head) => self.head(head)?,
                    }
                }
                Ok(())
            }
            Declaration::Record(record) => {
                self.declared(&mut record.declared)?;
                for field in &mut record.fields.value {
                    let shape = match field {
                        parser::Field::Defaulted {
                            field_shape, entry, ..
                        } => {
                            self.expression(entry)?;
                            field_shape
                        }
                        parser::Field::FieldShape(field_shape) => field_shape,
                    };
                    match shape {
                        parser::FieldShape::Unnamed { parameter, .. } => {
                            self.parameter(parameter)?;
                        }
                        parser::FieldShape::Named(head) => self.head(head)?,
                    }
                }
                Ok(())
            }
            Declaration::Function(function) => {
                self.typed_head(&mut function.typed_head)?;
                self.expression(&mut function.body)
            }
            Declaration::ServedFunction(function) => self.typed_head(&mut function.typed_head),
            Declaration::ServerData(data) => self.declared(&mut data.declared),
        }
    }

    fn declared(&mut self, declared: &mut parser::Declared) -> Result<(), MacroError> {
        match declared {
            parser::Declared::TypedHead(typed_head) => self.typed_head(typed_head),
            parser::Declared::Head(head) => self.head(head),
        }
    }

    fn typed_head(&mut self, typed_head: &mut parser::TypedHead) -> Result<(), MacroError> {
        self.head(&mut typed_head.head)?;
        match &mut typed_head.result {
            parser::SignatureResult::Kind(_) => Ok(()),
            parser::SignatureResult::Expression(result) => self.expression(result),
        }
    }

    fn head(&mut self, head: &mut Head) -> Result<(), MacroError> {
        let Head::WithParameters { arguments, .. } = head else {
            return Ok(());
        };
        for argument in arguments {
            match argument {
                HeadArgument::Doc(_) => {}
                HeadArgument::Parameter(parameter) => self.parameter(parameter)?,
                HeadArgument::OptionalPart(part) => {
                    self.head(&mut part.value.part)?;
                    self.expression(&mut part.value.entry)?;
                }
            }
        }
        Ok(())
    }

    fn parameter(&mut self, parameter: &mut Parameter) -> Result<(), MacroError> {
        self.expression(&mut parameter.r#type)
    }

    fn expression(&mut self, expression: &mut Expression) -> Result<(), MacroError> {
        match expression {
            Expression::MacroUse {
                name,
                arguments,
                span,
            } => {
                // Arguments first, so a use inside one, as an `IF` in a
                // branch of an `IF`, isn't taken for the macro using itself.
                for argument in arguments.iter_mut() {
                    self.expression(argument)?;
                }
                let declaration = self.visible(name)?;
                if self.expanding.contains(&name.text) {
                    return Err(self.error(
                        name.span,
                        format!("`{}` uses itself in its template", name.text),
                    ));
                }
                let slots: HashMap<&str, &Expression> = declaration
                    .head
                    .arguments
                    .iter()
                    .map(|binder| binder.name.value.as_str())
                    .zip(arguments.iter())
                    .collect();
                let mut expanded = substitute(&declaration.template.expression, &slots, *span);
                self.expanding.push(name.text.clone());
                let result = self.expression(&mut expanded);
                self.expanding.pop();
                result?;
                *expression = expanded;
                Ok(())
            }
            Expression::Unquote { span, .. } => Err(self.error(
                *span,
                "`UNQUOTE` goes only in a macro's template".to_owned(),
            )),
            Expression::FunctionType {
                parameter, result, ..
            } => {
                self.parameter(parameter)?;
                self.expression(result)
            }
            Expression::Match { subject, cases, .. } => {
                self.expression(subject)?;
                for case in &mut cases.value {
                    self.expression(&mut case.result)?;
                }
                Ok(())
            }
            Expression::Ascription { value, r#type, .. } => {
                self.expression(value)?;
                self.expression(r#type)
            }
            Expression::Call { arguments, .. } => {
                for argument in arguments {
                    self.expression(argument)?;
                }
                Ok(())
            }
            Expression::Implicit(parameter) => self.parameter(&mut parameter.value),
            Expression::List(items) => {
                for item in &mut items.value {
                    self.expression(item)?;
                }
                Ok(())
            }
            Expression::RecordValue(entries) => {
                for entry in &mut entries.value {
                    match entry {
                        Entry::Unnamed { value, .. } | Entry::Named(value) => {
                            self.expression(value)?;
                        }
                    }
                }
                Ok(())
            }
            Expression::Name { .. }
            | Expression::Hole(_)
            | Expression::Number(_)
            | Expression::Text(_) => Ok(()),
        }
    }

    /// The macro `name` names here: declared in this file, or `PUBLIC` in a
    /// file this one uses.
    fn visible(&self, name: &CallName) -> Result<&parser::Macro, MacroError> {
        let declared = self.macros.declared.get(&name.text);
        let found = declared.into_iter().flatten().find(|declared| {
            declared.file == self.file || (declared.public && self.uses.contains(&declared.file))
        });
        match (found, declared) {
            (Some(found), _) => Ok(&found.declaration),
            (None, Some(_)) => Err(self.error(
                name.span,
                format!(
                    "the macro `{}` is declared in a file this one doesn't `USE`, or without `PUBLIC`",
                    name.text
                ),
            )),
            (None, None) => Err(self.error(
                name.span,
                format!(
                    "no macro is called `{}`: a call whose name holds a keyword is a macro use",
                    name.text
                ),
            )),
        }
    }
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
            Expression::MacroUse { arguments, .. } | Expression::Call { arguments, .. } => {
                pending.extend(arguments);
            }
            Expression::Implicit(parameter) => pending.push(&parameter.value.r#type),
            Expression::List(items) => pending.extend(&items.value),
            Expression::RecordValue(entries) => {
                pending.extend(entries.value.iter().map(|entry| match entry {
                    Entry::Unnamed { value, .. } | Entry::Named(value) => value,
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

/// `template` with each `UNQUOTE (name)` replaced by `slots[name]`. What
/// comes from the template is placed at `at`, the use, so an error in it
/// points there and not into the file that declares the macro.
fn substitute(template: &Expression, slots: &HashMap<&str, &Expression>, at: Span) -> Expression {
    let each = |expression: &Expression| substitute(expression, slots, at);
    let boxed = |expression: &Expression| Box::new(each(expression));
    let parameter = |parameter: &Parameter| Parameter {
        binder: parser::Binder {
            name: spanned(parameter.binder.name.value.clone(), at),
            span: at,
        },
        r#type: boxed(&parameter.r#type),
        span: at,
    };
    match template {
        Expression::Unquote { binder, .. } => (*slots[binder.name.value.as_str()]).clone(),
        Expression::FunctionType {
            parameter: from,
            result,
            ..
        } => Expression::FunctionType {
            parameter: parameter(from),
            result: boxed(result),
            span: at,
        },
        Expression::Match { subject, cases, .. } => Expression::Match {
            subject: boxed(subject),
            cases: spanned(
                cases
                    .value
                    .iter()
                    .map(|case| Case {
                        pattern: placed_pattern(&case.pattern, at),
                        result: each(&case.result),
                        span: at,
                    })
                    .collect(),
                at,
            ),
            span: at,
        },
        Expression::Ascription { value, r#type, .. } => Expression::Ascription {
            value: boxed(value),
            r#type: boxed(r#type),
            span: at,
        },
        Expression::MacroUse {
            name, arguments, ..
        } => Expression::MacroUse {
            name: placed_name(name, at),
            arguments: arguments.iter().map(each).collect(),
            span: at,
        },
        Expression::Call {
            name, arguments, ..
        } => Expression::Call {
            name: placed_name(name, at),
            arguments: arguments.iter().map(each).collect(),
            span: at,
        },
        Expression::Name {
            name, arguments, ..
        } => Expression::Name {
            name: placed_name(name, at),
            arguments: arguments.clone(),
            span: at,
        },
        Expression::Implicit(from) => Expression::Implicit(spanned(parameter(&from.value), at)),
        Expression::Hole(_) => Expression::Hole(at),
        Expression::Number(number) => Expression::Number(spanned(number.value.clone(), at)),
        Expression::Text(text) => Expression::Text(spanned(text.value.clone(), at)),
        Expression::List(items) => {
            Expression::List(spanned(items.value.iter().map(each).collect(), at))
        }
        Expression::RecordValue(entries) => Expression::RecordValue(spanned(
            entries
                .value
                .iter()
                .map(|entry| match entry {
                    Entry::Unnamed { value, .. } => Entry::Unnamed {
                        value: each(value),
                        span: at,
                    },
                    Entry::Named(value) => Entry::Named(each(value)),
                })
                .collect(),
            at,
        )),
    }
}

fn spanned<T>(value: T, span: Span) -> Spanned<T> {
    Spanned { value, span }
}

fn placed_name(name: &CallName, at: Span) -> CallName {
    CallName {
        text: name.text.clone(),
        parts: name
            .parts
            .iter()
            .map(|part| match part {
                NamePart::Word { text, .. } => NamePart::Word {
                    text: text.clone(),
                    span: at,
                },
                NamePart::Slot => NamePart::Slot,
            })
            .collect(),
        span: at,
    }
}

fn placed_pattern(pattern: &Pattern, at: Span) -> Pattern {
    match pattern {
        Pattern::Constructor {
            name, arguments, ..
        } => Pattern::Constructor {
            name: placed_name(name, at),
            arguments: arguments
                .iter()
                .map(|argument| placed_pattern(argument, at))
                .collect(),
            span: at,
        },
        Pattern::Name {
            name, arguments, ..
        } => Pattern::Name {
            name: placed_name(name, at),
            arguments: arguments.clone(),
            span: at,
        },
    }
}
