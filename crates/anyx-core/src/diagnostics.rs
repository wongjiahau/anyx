//! Source locations for declaration checking errors.

use crate::{
    kernel::DeclarationCheckingError,
    lowering::{constructor_head, head_parts, overload_name},
    parser,
};
use anyx::Span;

impl DeclarationCheckingError {
    /// Locate the signature, body, or first declaration in a recursive group.
    pub fn span(&self, document: &parser::Document) -> Span {
        self.find(document).unwrap_or(document.span)
    }

    /// Locate the error in the first of `documents` that declares what
    /// failed: the document's index and the span. The last document, the
    /// entry, when none does.
    pub fn locate(&self, documents: &[&parser::Document]) -> (usize, Span) {
        documents
            .iter()
            .enumerate()
            .find_map(|(index, document)| Some((index, self.find(document)?)))
            .unwrap_or_else(|| {
                let last = documents.len() - 1;
                (last, documents[last].span)
            })
    }

    fn find(&self, document: &parser::Document) -> Option<Span> {
        for declaration in &document.declaration {
            match declaration {
                parser::Declaration::Use(_)
                | parser::Declaration::Macro(_)
                | parser::Declaration::Root(_) => {}
                parser::Declaration::Definition(definition) => {
                    let head = definition.head();
                    let equation = definition.equation();
                    if matches!(self, Self::Body { name, .. } if declares(head, name)) {
                        return Some(equation.body.span());
                    }
                    if matches!(self, Self::NonTerminatingFunctions(names) if names.iter().any(|name| declares(head, name)))
                    {
                        return Some(head.span());
                    }
                    if let Some(span) = self.signature_span(head, equation.result.span()) {
                        return Some(span);
                    }
                }
                parser::Declaration::ServedDefinition(served) => {
                    if let Some(span) =
                        self.signature_span(&served.typed.head, served.typed.result.span())
                    {
                        return Some(span);
                    }
                }
                parser::Declaration::ServerData(data) => {
                    if let Some(span) = self.signature_span(
                        data.declared.head(),
                        returns_span(data.declared.head(), data.declared.result()),
                    ) {
                        return Some(span);
                    }
                }
                parser::Declaration::Data(data) => {
                    if let Some(span) = self.signature_span(
                        data.declared.head(),
                        returns_span(data.declared.head(), data.declared.result()),
                    ) {
                        return Some(span);
                    }
                    for constructor in &data.constructors.value {
                        let head = constructor_head(constructor);
                        let result = match constructor {
                            parser::Constructor::Returning { r#type, .. } => r#type.span(),
                            parser::Constructor::Head(head) => head.span(),
                        };
                        if let Some(span) = self.signature_span(head, result) {
                            return Some(span);
                        }
                    }
                }
            }
        }
        None
    }

    fn signature_span(&self, head: &parser::Head, result: Span) -> Option<Span> {
        let (name, _) = head_parts(head);
        let (failed, span) = match self {
            Self::DuplicateGlobal(name) => (name, head.span()),
            Self::Signature { name, .. } => (name, head.span().to(result)),
            Self::DataMustReturnUniverse(name) => (name, result),
            Self::ConstructorMustReturnData { constructor, .. } => (constructor, result),
            Self::ServedFunctionMustReturnAValue(name) | Self::ServerFunctionMayBeEmpty(name) => {
                (name, result)
            }
            Self::CallableMentionsServer { name, .. } => (name, head.span().to(result)),
            Self::NonPositiveOccurrence { declaration, .. } => {
                (declaration, head.span().to(result))
            }
            Self::OverloadsClash { second, .. } => (second, head.span()),
            Self::Body { .. } | Self::NonTerminatingFunctions(_) => return None,
        };
        (failed == &name.text || declares(head, failed)).then_some(span)
    }
}

/// Where a declaration's result is written, or its head when it isn't.
fn returns_span(head: &parser::Head, result: Option<&parser::SignatureResult>) -> Span {
    result.map_or(head.span(), parser::SignatureResult::span)
}

/// Whether `head` declares the function the kernel knows as `name`: its
/// own name, or its name as an overload, `path of (Details) : Text`.
fn declares(head: &parser::Head, name: &str) -> bool {
    let own = overload_name(head, None);
    head_parts(head).0.text == name
        || own == name
        || name
            .strip_prefix(own.as_str())
            .is_some_and(|rest| rest.starts_with(" : "))
}
