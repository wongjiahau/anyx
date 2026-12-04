//! The abstract view consumers read, derived from the concrete tree.

use crate::lexer::{is_keyword, is_symbol_word};
use crate::span::Span;
use crate::string::StringLiteral;
use crate::syntax::{
    CustomBracket, Expression, Group, GroupKind, Item, Run, Sequence, SyntaxTree, TokenKind,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub kind: NodeKind,
    pub span: Span,
    /// Written as a group of its own: alone in `( )`, as in `(x)`, or by
    /// `₎` or `⁽`, as in `x₎` and `⁽x`. All three are the same call tree, so
    /// each sets this alike. Most grammars look past it; a `PARENTHESIS`
    /// around one element matches a node that has it.
    pub grouped: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NodeKind {
    /// The number's source text; its meaning is the consumer's.
    Number(String),
    /// The string literal: its decoded value, and where each part came from.
    String(StringLiteral),
    /// A word, or a run of items side by side, read as a call.
    Call(Call),
    /// `()`, `(a, b)` or `(a,)`. Parens around one element with no comma only
    /// group, so `(x)` is `x`.
    Parens(Vec<Node>),
    Brackets(Vec<Node>),
    Braces(Vec<Node>),
    CustomBracket(CustomBracket, Vec<Node>),
    /// The bare word `_`, left over when no `₎` or `⁽` consumed it. It is a
    /// placeholder in the scope of the nearest enclosing brackets, so `(_)`
    /// stays `Parens[_]`.
    Underscore,
    /// Where an operand or element is missing. Appears only when there are errors.
    Missing,
}

/// A run read as a call: its words form the name, and every other item fills
/// a slot. Keywords bind loosest, then symbol words, so the items between
/// them become one argument each: `my weight <= max (all)` is the call
/// `_ <= _` of `my weight` and `max _`, and `IF x > 0 THEN x ELSE 0` is the
/// call `IF _ THEN _ ELSE _` of `_ > _`, `x` and `0`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub name: Vec<NamePart>,
    /// One per `NamePart::Slot`, in order.
    pub arguments: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NamePart {
    Word { text: String, span: Span },
    Slot,
}

impl Call {
    /// The name with `_` for each slot, parts joined by spaces:
    /// `list file in _`, `_ <= _ < _`. A lone `_` is always a slot, since a
    /// bare `_` is never a word, so the text is unambiguous.
    pub fn name_text(&self) -> String {
        self.name
            .iter()
            .map(|part| match part {
                NamePart::Word { text, .. } => text.as_str(),
                NamePart::Slot => "_",
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// See [`Node::flat_words`].
    pub fn flat_words(&self) -> Result<Vec<FlatWord>, &Node> {
        flat_words(&self.name, &self.arguments)
    }
}

/// One word, number or string of a node written out flat: what a reader
/// sees in the source, in order, whatever calls anyx nested them in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlatWord {
    /// The word or number as written, or a string's value.
    pub text: String,
    /// Where the text is: for a string, between its quotes.
    pub span: Span,
    pub kind: FlatWordKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlatWordKind {
    /// A name word that is not a keyword: `to`, `sans`.
    Name,
    Keyword,
    Symbol,
    Number,
    String,
}

impl FlatWord {
    /// Whether it is a word of letters: a name word or a keyword.
    pub fn is_name_or_keyword(&self) -> bool {
        matches!(self.kind, FlatWordKind::Name | FlatWordKind::Keyword)
    }
}

impl Node {
    /// The node's words, numbers and strings in source order, or the first
    /// node inside it that is none of them, such as a bracket. `C3 to G4`,
    /// which anyx reads as the call `C3 _ G4` around `to`, is `C3`, `to`
    /// and `G4`.
    pub fn flat_words(&self) -> Result<Vec<FlatWord>, &Node> {
        match &self.kind {
            NodeKind::Number(text) => Ok(vec![FlatWord {
                text: text.clone(),
                span: self.span,
                kind: FlatWordKind::Number,
            }]),
            NodeKind::String(literal) => Ok(vec![FlatWord {
                text: literal.value.clone(),
                span: literal.content,
                kind: FlatWordKind::String,
            }]),
            NodeKind::Call(call) => call.flat_words(),
            _ => Err(self),
        }
    }
}

/// The words of a call's `name` with `arguments` flattened into its slots.
pub fn flat_words<'a>(name: &[NamePart], arguments: &'a [Node]) -> Result<Vec<FlatWord>, &'a Node> {
    let mut arguments = arguments.iter();
    let mut words = Vec::new();
    for part in name {
        match part {
            NamePart::Word { text, span } => words.push(FlatWord {
                text: text.clone(),
                span: *span,
                kind: if is_keyword(text) {
                    FlatWordKind::Keyword
                } else if is_symbol_word(text) {
                    FlatWordKind::Symbol
                } else {
                    FlatWordKind::Name
                },
            }),
            NamePart::Slot => {
                if let Some(argument) = arguments.next() {
                    words.extend(argument.flat_words()?);
                }
            }
        }
    }
    Ok(words)
}

impl SyntaxTree {
    /// The document's top-level sequence as abstract nodes, with spans.
    pub fn nodes(&self) -> Vec<Node> {
        sequence_nodes(&self.sequence)
    }
}

fn sequence_nodes(sequence: &Sequence) -> Vec<Node> {
    sequence
        .elements
        .iter()
        .filter(|element| !holds_only_skipped(&element.expression))
        .map(|element| expression_node(&element.expression))
        .collect()
}

/// An element made only of stray closers adds nothing to the abstract view.
fn holds_only_skipped(expression: &Expression) -> bool {
    matches!(expression, Expression::Run(run) if !run.items.is_empty() && run.is_empty())
}

/// A run's items before they become a node. `₎` and `⁽` fill a slot at this
/// level, where a bare `_` is still a top-level item of the run.
struct Pieces {
    items: Vec<Piece>,
    span: Span,
}

enum Piece {
    Word {
        text: String,
        span: Span,
    },
    /// `extent` is the source the argument came from. It is wider than
    /// `node.span` where parens only grouped: `(y)` is the node `y`, but a
    /// run holding it still covers the parens.
    Argument {
        node: Node,
        extent: Span,
    },
    Underscore(Span),
}

impl Piece {
    fn span(&self) -> Span {
        match self {
            Piece::Word { span, .. } | Piece::Underscore(span) => *span,
            Piece::Argument { extent, .. } => *extent,
        }
    }

    fn is_symbol_word(&self) -> bool {
        matches!(self, Piece::Word { text, .. } if is_symbol_word(text))
    }

    fn is_keyword(&self) -> bool {
        matches!(self, Piece::Word { text, .. } if is_keyword(text))
    }
}

fn expression_node(expression: &Expression) -> Node {
    pieces_node(expression_pieces(expression))
}

/// `₎` and `⁽` do not survive into the abstract view. Each hands its grouped
/// value to the run on its other side (see [`fill`]):
///
/// - `x₎ y (z)` is `(x) y (z)` and `x₎ y _` is `y (x)`;
/// - `f ⁽x` is `f (x)` and `_ f ⁽x` is `(x) f`.
fn expression_pieces(expression: &Expression) -> Pieces {
    match expression {
        Expression::Run(run) => run_pieces(run),
        Expression::LeftGroup(binary) => fill(
            grouped(expression_pieces(&binary.left)),
            expression_pieces(&binary.right),
            Side::Front,
        ),
        Expression::RightGroup(binary) => fill(
            grouped(expression_pieces(&binary.right)),
            expression_pieces(&binary.left),
            Side::Back,
        ),
    }
}

enum Side {
    Front,
    Back,
}

/// Puts `value` in a slot of `receiver`: in place of its first top-level `_`,
/// else at the `side`. A `_` inside brackets belongs to those brackets.
fn fill(value: Piece, receiver: Pieces, side: Side) -> Pieces {
    let span = cover(value.span(), receiver.span);
    let mut items = receiver.items;
    match items
        .iter()
        .position(|item| matches!(item, Piece::Underscore(_)))
    {
        Some(index) => items[index] = value,
        None => match side {
            Side::Front => items.insert(0, value),
            Side::Back => items.push(value),
        },
    }
    Pieces { items, span }
}

/// The node `pieces` become, as an argument covering all of their source.
fn argument(pieces: Pieces) -> Piece {
    let extent = pieces.span;
    Piece::Argument {
        node: pieces_node(pieces),
        extent,
    }
}

/// The argument `₎` or `⁽` makes of `pieces`, marked as written as a group.
fn grouped(pieces: Pieces) -> Piece {
    let extent = pieces.span;
    let mut node = pieces_node(pieces);
    node.grouped = true;
    Piece::Argument { node, extent }
}

fn cover(a: Span, b: Span) -> Span {
    Span::new(a.start.min(b.start), a.end.max(b.end))
}

fn run_pieces(run: &Run) -> Pieces {
    let items: Vec<Piece> = run.items.iter().filter_map(item_piece).collect();
    let span = match (items.first(), items.last()) {
        (Some(first), Some(last)) => first.span().to(last.span()),
        _ => Span::empty(run.position),
    };
    Pieces { items, span }
}

/// No items is `Missing` and a lone non-word item is itself. Otherwise the
/// items form a call. When keywords are present, the items between them are
/// first gathered into one argument each, and failing that the items between
/// symbol words are.
fn pieces_node(pieces: Pieces) -> Node {
    let Pieces { mut items, span } = pieces;
    let kind = match items.len() {
        0 => NodeKind::Missing,
        1 if !matches!(items[0], Piece::Word { .. }) => return piece_argument(items.remove(0)),
        _ if items.iter().any(Piece::is_keyword) => {
            NodeKind::Call(split_at(items, Piece::is_keyword))
        }
        _ if items.iter().any(Piece::is_symbol_word) => {
            NodeKind::Call(split_at(items, Piece::is_symbol_word))
        }
        _ => NodeKind::Call(call(items)),
    };
    Node {
        kind,
        span,
        grouped: false,
    }
}

/// The call named by the words `splits` picks, with the items between them
/// as one argument each.
fn split_at(items: Vec<Piece>, splits: fn(&Piece) -> bool) -> Call {
    let mut pieces = Vec::new();
    let mut stretch = Vec::new();
    for item in items {
        if splits(&item) {
            pieces.extend(gather(std::mem::take(&mut stretch)));
            pieces.push(item);
        } else {
            stretch.push(item);
        }
    }
    pieces.extend(gather(stretch));
    call(pieces)
}

/// The items between two splitting words, as the one argument they become.
fn gather(stretch: Vec<Piece>) -> Option<Piece> {
    let span = stretch.first()?.span().to(stretch.last()?.span());
    Some(argument(Pieces {
        items: stretch,
        span,
    }))
}

fn call(items: Vec<Piece>) -> Call {
    let (name, arguments): (Vec<NamePart>, Vec<Option<Node>>) = items
        .into_iter()
        .map(|item| match item {
            Piece::Word { text, span } => (NamePart::Word { text, span }, None),
            argument => (NamePart::Slot, Some(piece_argument(argument))),
        })
        .unzip();
    Call {
        name,
        arguments: arguments.into_iter().flatten().collect(),
    }
}

fn piece_argument(piece: Piece) -> Node {
    match piece {
        Piece::Argument { node, .. } => node,
        Piece::Underscore(span) => Node {
            kind: NodeKind::Underscore,
            span,
            grouped: false,
        },
        Piece::Word { text, span } => Node {
            kind: NodeKind::Call(Call {
                name: vec![NamePart::Word { text, span }],
                arguments: Vec::new(),
            }),
            span,
            grouped: false,
        },
    }
}

fn item_piece(item: &Item) -> Option<Piece> {
    match item {
        Item::Skipped(_) => None,
        Item::Atom(token) => {
            let span = token.span;
            let piece = match &token.kind {
                TokenKind::Word if token.text == "_" => Piece::Underscore(span),
                TokenKind::Word => Piece::Word {
                    text: token.text.clone(),
                    span,
                },
                TokenKind::Number => Piece::Argument {
                    node: Node {
                        kind: NodeKind::Number(token.text.clone()),
                        span,
                        grouped: false,
                    },
                    extent: span,
                },
                TokenKind::String(literal) => Piece::Argument {
                    node: Node {
                        kind: NodeKind::String(literal.as_ref().clone()),
                        span,
                        grouped: false,
                    },
                    extent: span,
                },
                other => unreachable!("an atom is a word, number or string, not {other:?}"),
            };
            Some(piece)
        }
        Item::Group(group) => {
            let node = group_node(group);
            let end = group
                .close
                .as_ref()
                .map_or(node.span.end, |close| close.span.end);
            Some(Piece::Argument {
                extent: Span::new(group.open.span.start, end),
                node,
            })
        }
    }
}

fn group_node(group: &Group) -> Node {
    let children = sequence_nodes(&group.sequence);
    let end = match &group.close {
        Some(close) => close.span.end,
        None => children
            .last()
            .map_or(group.open.span.end, |last| last.span.end),
    };
    if group.kind == GroupKind::Parens && only_groups(group, &children) {
        let mut child = children.into_iter().next().expect("one child");
        child.grouped = true;
        return child;
    }
    let kind = match &group.kind {
        GroupKind::Parens => NodeKind::Parens(children),
        GroupKind::Brackets => NodeKind::Brackets(children),
        GroupKind::Braces => NodeKind::Braces(children),
        GroupKind::Custom(bracket) => NodeKind::CustomBracket(bracket.clone(), children),
    };
    Node {
        kind,
        span: Span::new(group.open.span.start, end),
        grouped: false,
    }
}

/// Parens around a single element with no comma only group it, except around
/// a bare `_`, whose scope they mark.
fn only_groups(group: &Group, children: &[Node]) -> bool {
    matches!(&group.sequence.elements[..], [element] if element.comma.is_none())
        && matches!(children, [child] if child.kind != NodeKind::Underscore)
}
