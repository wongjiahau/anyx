//! The canonical formatter.
//!
//! It works in two passes. The first deletes every `₎`, `⁽` and pair of
//! grouping `( )` whose removal leaves the tree unchanged. It also tries
//! replacing grouping parens with a single marker, checking the parsed tree.
//! The second lays out the tokens at [`WIDTH`] columns, with comments attached
//! where they were.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::error::Error;
use crate::lexer::{is_keyword, is_symbol_word};
use crate::node::{NamePart, Node, NodeKind};
use crate::parser::parse;
use crate::span::Span;
use crate::string::StringKind;
use crate::syntax::{
    Expression, Group, GroupKind, Item, Sequence, SyntaxTree, Token, TokenKind, TriviaKind,
};

/// The line width the layout aims for.
pub const WIDTH: usize = 100;
const INDENT: usize = 4;

/// Where a layout may break lines, beyond what [`format`] does by itself.
/// A consumer that knows what a document means, such as a decoder generated
/// from a grammar, marks words to start a line when their call is too long.
///
/// Marks only move line breaks, so the formatted document has the same tree
/// whatever they are. A mark that isn't at the start of a word, or is the
/// first item of its call, is ignored.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    break_before: BTreeSet<usize>,
    kept_groups: BTreeSet<usize>,
}

impl Layout {
    pub fn new() -> Self {
        Self::default()
    }

    /// Lets the line break before the item that starts at byte `offset` of
    /// the source. The breaks in one call go together: when the call doesn't
    /// fit on its line, each of them starts a new line, indented one level.
    pub fn break_before(&mut self, offset: usize) {
        self.break_before.insert(offset);
    }

    /// Keeps as written the grouping of the node that starts at byte
    /// `offset` of the source: its parentheses, `₎` or `⁽`. A grammar that
    /// reads the node with `PARENTHESIS` tells it from the same node
    /// ungrouped, though the call tree around it is the same: a record field
    /// `(checked : Proof) DEFAULT obviously` has no name, and `checked :
    /// Proof DEFAULT obviously` is another field.
    pub fn keep_group(&mut self, offset: usize) {
        self.kept_groups.insert(offset);
    }
}

/// Formats a document canonically, or returns its parse errors.
///
/// A `₎`, `⁽` or `( )` is removed only when the tree stays the same, so
/// `1₎ f` becomes `1 f` but `x₎ f` stays (`x f` is another call). The
/// formatter also tries replacing grouping parens with `⁽`, then `₎`. The
/// result has the same tree as the input, keeps every comment, and formats to
/// itself.
///
/// ```
/// let formatted = anyx::format("f ⁽1₎ g, ((x)) y").unwrap();
/// assert_eq!(formatted, "f ⁽1 g,\nx₎ y,\n");
/// ```
pub fn format(source: &str) -> Result<String, Vec<Error>> {
    format_with(source, &Layout::default())
}

/// Formats a document like [`format`], also breaking lines where `layout`
/// allows.
///
/// ```
/// let source = "METHOD read (path ⁽Text) RETURNS (file ⁽File) ERRORS [trashed, missing, gone, renamed, locked, moved]";
/// let mut layout = anyx::Layout::new();
/// layout.break_before(source.find("RETURNS").unwrap());
/// layout.break_before(source.find("ERRORS").unwrap());
/// let formatted = anyx::format_with(source, &layout).unwrap();
/// assert_eq!(
///     formatted,
///     "METHOD read (path ⁽Text)\n    RETURNS (file ⁽File)\n    ERRORS [trashed, missing, gone, renamed, locked, moved]\n"
/// );
/// ```
pub fn format_with(source: &str, layout: &Layout) -> Result<String, Vec<Error>> {
    let parsed = parse(source);
    if !parsed.errors.is_empty() {
        return Err(parsed.errors);
    }
    let mut original = Walk::new(&parsed.syntax);
    for element in &mut original.elements {
        element
            .candidates
            .retain(|candidate| !layout.kept_groups.contains(&candidate.group_start));
    }
    let mut kept = vec![true; original.tokens.len()];
    let mut replacements = vec![None; kept.len()];
    for &id in &original.top {
        original.simplify(id, &mut kept, &mut replacements);
    }
    let kept_ids: Vec<usize> = (0..kept.len()).filter(|&i| kept[i]).collect();
    let reparsed = parse(&join(
        kept_ids
            .iter()
            .map(|&i| (original.tokens[i], replacements[i])),
    ));
    assert!(
        reparsed.errors.is_empty(),
        "simplifying grouping broke {source:?}"
    );
    let simplified = Walk::new(&reparsed.syntax);
    assert_eq!(simplified.tokens.len(), kept_ids.len());
    let comments = Comments::new(source, &original.tokens, &kept_ids);
    let mut builder = Builder {
        index: simplified
            .tokens
            .iter()
            .enumerate()
            .map(|(k, token)| (token.span.start, k))
            .collect(),
        comments: &comments,
        tokens: &simplified.tokens,
        start: None,
        after_left_group: false,
        defer_chain: false,
        deferred: None,
        breaks: kept_ids
            .iter()
            .enumerate()
            .filter(|&(_, &i)| layout.break_before.contains(&original.tokens[i].span.start))
            .map(|(k, _)| k)
            .collect(),
    };
    let output = print(&builder.document(&reparsed.syntax));
    let check = parse(&output);
    assert!(
        check.errors.is_empty() && same_nodes(&check.syntax.nodes(), &parsed.syntax.nodes()),
        "the formatter changed the tree of {source:?} into {output:?}"
    );
    Ok(output)
}

/// The tokens' text, separated by spaces. A line string ends its line, and
/// starts one so that its continuation lines still join it. Two in a row get
/// a blank line between them, or they would read back as one.
fn join<'a>(tokens: impl Iterator<Item = (&'a Token, Option<&'static str>)>) -> String {
    let mut joined = String::new();
    let mut after_line_string = false;
    for (token, replacement) in tokens {
        let line_string = is_line_string(token);
        joined.push_str(match (after_line_string, line_string) {
            (true, true) => "\n\n",
            (true, false) | (false, true) => "\n",
            (false, false) => " ",
        });
        joined.push_str(replacement.unwrap_or(&token.text));
        after_line_string = line_string;
    }
    joined
}

fn is_line_string(token: &Token) -> bool {
    matches!(token.kind, TokenKind::String(_)) && token.text.starts_with('#')
}

// ---------------------------------------------------------------------------
// Pass 1: removing redundant tokens

/// The tokens of a tree in source order, the end token last, and the elements
/// they make up.
struct Walk<'a> {
    tokens: Vec<&'a Token>,
    elements: Vec<ElementInfo>,
    top: Vec<usize>,
}

struct ElementInfo {
    /// The element's tokens, not counting its comma.
    tokens: std::ops::Range<usize>,
    /// Sets of tokens that may be redundant: each `₎` and `⁽`, and each pair
    /// of parens around one element with no comma.
    candidates: Vec<Candidate>,
    /// The elements inside its brackets.
    children: Vec<usize>,
    /// Whether it is alone in parentheses that only group, as in `f ((1))`,
    /// so its own grouping shapes nothing.
    grouped_anyway: bool,
}

struct Candidate {
    tokens: Vec<usize>,
    /// Where the source of the node it groups starts.
    group_start: usize,
    /// Whether it is a pair of parens around a call split at a keyword or a
    /// symbol word, as `(count : Natural)`. Those stay parens: a marker
    /// would read as if the operator reached past it, as `count :
    /// Natural₎ points` does.
    around_operator: bool,
}

/// Whether a run, joined by `₎` and `⁽` or not, is a call split at a keyword
/// or a symbol word: one of its own words is one, and it has other items.
/// Parens alone around one look through to it.
fn splits_at_operator(expression: &Expression) -> bool {
    fn items(expression: &Expression, all: &mut Vec<bool>) {
        match expression {
            Expression::Run(run) => all.extend(run.items.iter().map(|item| {
                matches!(item, Item::Atom(token)
                    if token.kind == TokenKind::Word
                        && (is_keyword(&token.text) || is_symbol_word(&token.text)))
            })),
            Expression::LeftGroup(binary) | Expression::RightGroup(binary) => {
                items(&binary.left, all);
                all.push(false);
                items(&binary.right, all);
            }
        }
    }
    // Parens nested alone may go, leaving what they hold.
    if let Expression::Run(run) = expression
        && let [Item::Group(group)] = run.items.as_slice()
        && group.kind == GroupKind::Parens
        && let [element] = group.sequence.elements.as_slice()
        && element.comma.is_none()
    {
        return splits_at_operator(&element.expression);
    }
    let mut all = Vec::new();
    items(expression, &mut all);
    all.len() > 1 && all.contains(&true)
}

impl<'a> Walk<'a> {
    fn new(tree: &'a SyntaxTree) -> Self {
        let mut walk = Walk {
            tokens: Vec::new(),
            elements: Vec::new(),
            top: Vec::new(),
        };
        walk.top = walk.sequence(&tree.sequence, false);
        walk.tokens.push(&tree.end);
        walk
    }

    fn sequence(&mut self, sequence: &'a Sequence, grouped_anyway: bool) -> Vec<usize> {
        let mut ids = Vec::new();
        for element in &sequence.elements {
            let start = self.tokens.len();
            let mut candidates = Vec::new();
            let mut children = Vec::new();
            self.expression(&element.expression, &mut candidates, &mut children);
            ids.push(self.elements.len());
            self.elements.push(ElementInfo {
                tokens: start..self.tokens.len(),
                candidates,
                children,
                grouped_anyway,
            });
            if let Some(comma) = &element.comma {
                self.tokens.push(comma);
            }
        }
        ids
    }

    fn expression(
        &mut self,
        expression: &'a Expression,
        candidates: &mut Vec<Candidate>,
        children: &mut Vec<usize>,
    ) {
        match expression {
            Expression::Run(run) => {
                for item in &run.items {
                    match item {
                        Item::Atom(token) | Item::Skipped(token) => self.tokens.push(token),
                        Item::Group(group) => {
                            let open = self.tokens.len();
                            self.tokens.push(&group.open);
                            let groups_one = group.kind == GroupKind::Parens
                                && matches!(
                                    &group.sequence.elements[..],
                                    [element] if element.comma.is_none()
                                );
                            children.extend(self.sequence(&group.sequence, groups_one));
                            if let Some(close) = &group.close {
                                if groups_one {
                                    candidates.push(Candidate {
                                        tokens: vec![open, self.tokens.len()],
                                        group_start: self.tokens[open + 1].span.start,
                                        around_operator: splits_at_operator(
                                            &group.sequence.elements[0].expression,
                                        ),
                                    });
                                }
                                self.tokens.push(close);
                            }
                        }
                    }
                }
            }
            Expression::LeftGroup(binary) | Expression::RightGroup(binary) => {
                let left_start = self.tokens.len();
                self.expression(&binary.left, candidates, children);
                let operator = self.tokens.len();
                let candidate = candidates.len();
                candidates.push(Candidate {
                    tokens: vec![operator],
                    group_start: 0,
                    around_operator: false,
                });
                self.tokens.push(&binary.operator);
                self.expression(&binary.right, candidates, children);
                // `₎` groups what is left of it, `⁽` what is right of it.
                let first = match expression {
                    Expression::LeftGroup(_) => left_start,
                    _ => operator + 1,
                };
                candidates[candidate].group_start = self.tokens[first].span.start;
            }
        }
    }

    /// Simplifies element `id`, innermost elements first. Retry deletions
    /// after each rewrite since a rewrite can make another marker redundant.
    fn simplify(&self, id: usize, kept: &mut [bool], replacements: &mut [Option<&'static str>]) {
        let element = &self.elements[id];
        for &child in &element.children {
            self.simplify(child, kept, replacements);
        }
        let reparse = |kept: &[bool], replacements: &[Option<&'static str>]| {
            let tokens = element.tokens.clone().filter(|&i| kept[i]);
            parse(&join(tokens.map(|i| (self.tokens[i], replacements[i]))))
        };
        let target = reparse(kept, replacements).syntax.nodes();
        let same = |nodes: &[Node]| {
            if element.grouped_anyway {
                same_arguments(nodes, &target)
            } else {
                same_nodes(nodes, &target)
            }
        };
        loop {
            let mut changed = false;
            for candidate in &element.candidates {
                let tokens = candidate.tokens.as_slice();
                let candidate = match tokens {
                    [open, _] if replacements[*open].is_some() => &tokens[..1],
                    [_, close] if replacements[*close].is_some() => &tokens[1..],
                    _ => tokens,
                };
                if !candidate.iter().all(|&i| kept[i]) {
                    continue;
                }
                candidate.iter().for_each(|&i| kept[i] = false);
                let parsed = reparse(kept, replacements);
                if parsed.errors.is_empty() && same(&parsed.syntax.nodes()) {
                    changed = true;
                } else {
                    candidate.iter().for_each(|&i| kept[i] = true);
                }
            }
            if !changed {
                for candidate in &element.candidates {
                    let &[open, close] = candidate.tokens.as_slice() else {
                        continue;
                    };
                    if candidate.around_operator {
                        continue;
                    }
                    if !kept[open] || !kept[close] {
                        continue;
                    }
                    for (marker, removed, text) in [(open, close, "⁽"), (close, open, "₎")] {
                        kept[removed] = false;
                        replacements[marker] = Some(text);
                        let parsed = reparse(kept, replacements);
                        if parsed.errors.is_empty() && same(&parsed.syntax.nodes()) {
                            changed = true;
                            break;
                        }
                        replacements[marker] = None;
                        kept[removed] = true;
                    }
                    if changed {
                        break;
                    }
                }
            }
            if !changed {
                break;
            }
        }
    }
}

/// Whether two lists of elements are the same. An element alone in
/// parentheses, as `(any case)`, differs from one without, as `any case`: a
/// record reads the first as a value and the second as a field's name.
fn same_nodes(a: &[Node], b: &[Node]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(a, b)| a.grouped == b.grouped && same_node(a, b))
}

/// Whether two lists of arguments are the same. An argument's grouping only
/// shapes the call around it, which `same_node` compares.
fn same_arguments(a: &[Node], b: &[Node]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_node(a, b))
}

/// Whether two nodes are the same tree, ignoring spans.
fn same_node(a: &Node, b: &Node) -> bool {
    match (&a.kind, &b.kind) {
        (NodeKind::Number(a), NodeKind::Number(b)) => a == b,
        (NodeKind::String(a), NodeKind::String(b)) => a.value == b.value,
        (NodeKind::Call(a), NodeKind::Call(b)) => {
            a.name.len() == b.name.len()
                && a.name.iter().zip(&b.name).all(|parts| match parts {
                    (NamePart::Word { text: a, .. }, NamePart::Word { text: b, .. }) => a == b,
                    (NamePart::Slot, NamePart::Slot) => true,
                    _ => false,
                })
                && same_arguments(&a.arguments, &b.arguments)
        }
        (NodeKind::Parens(a), NodeKind::Parens(b))
        | (NodeKind::Brackets(a), NodeKind::Brackets(b))
        | (NodeKind::Braces(a), NodeKind::Braces(b)) => same_nodes(a, b),
        (NodeKind::CustomBracket(a, left), NodeKind::CustomBracket(b, right)) => {
            a == b && same_nodes(left, right)
        }
        (NodeKind::Underscore, NodeKind::Underscore) | (NodeKind::Missing, NodeKind::Missing) => {
            true
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Comments

/// Every comment of the original source, attached to a kept token by
/// position. Indexed by the kept token's position in the kept sequence.
struct Comments {
    /// Comments on their own lines before the token.
    leading: Vec<Vec<Comment>>,
    /// The comment after the token on the same line.
    trailing: Vec<Option<String>>,
    /// Whether a blank line came before the token.
    blank: Vec<bool>,
}

struct Comment {
    text: String,
    /// Whether a blank line came before the comment.
    blank: bool,
}

impl Comments {
    /// A comment on the same line as the kept token before it trails that
    /// token. Any other comment leads the next kept token. Comments on deleted
    /// tokens move this way too.
    fn new(source: &str, tokens: &[&Token], kept_ids: &[usize]) -> Self {
        let spans: Vec<Span> = kept_ids.iter().map(|&i| tokens[i].span).collect();
        let found: Vec<(&str, Span)> = tokens
            .iter()
            .flat_map(|token| token.leading.iter().chain(&token.trailing))
            .filter(|trivia| trivia.kind == TriviaKind::Comment)
            .map(|trivia| (trivia.text.as_str(), trivia.span))
            .collect();

        let mut blank = vec![false; spans.len()];
        let mut comment_blank = vec![false; found.len()];
        let (mut k, mut j, mut previous_end) = (0, 0, None);
        while k < spans.len() || j < found.len() {
            let comment =
                j < found.len() && (k == spans.len() || found[j].1.start < spans[k].start);
            let span = if comment { found[j].1 } else { spans[k] };
            let is_blank =
                previous_end.is_some_and(|end| source[end..span.start].matches('\n').count() >= 2);
            if comment {
                comment_blank[j] = is_blank;
                j += 1;
            } else {
                blank[k] = is_blank;
                k += 1;
            }
            previous_end = Some(span.end);
        }

        let mut leading: Vec<Vec<Comment>> = spans.iter().map(|_| Vec::new()).collect();
        let mut trailing = vec![None; spans.len()];
        for ((text, span), blank) in found.into_iter().zip(comment_blank) {
            let next = spans.partition_point(|token| token.start < span.start);
            match next.checked_sub(1) {
                Some(previous) if !source[spans[previous].end..span.start].contains('\n') => {
                    trailing[previous] = Some(text.to_string());
                }
                _ => leading[next].push(Comment {
                    text: text.to_string(),
                    blank,
                }),
            }
        }
        // A comment on its own line before a comma belongs with the next
        // element. So does one after a comma whose element already has a
        // trailing comment, since a line holds only one.
        for k in 0..spans.len() {
            if tokens[kept_ids[k]].kind != TokenKind::Comma {
                continue;
            }
            let mut moved = std::mem::take(&mut leading[k]);
            if k > 0
                && trailing[k - 1].is_some()
                && let Some(text) = trailing[k].take()
            {
                moved.push(Comment { text, blank: false });
            }
            moved.append(&mut leading[k + 1]);
            leading[k + 1] = moved;
        }
        // Let a left grouping marker stay attached when a trailing comment
        // would otherwise force it onto the next line.
        for k in 1..spans.len() {
            if tokens[kept_ids[k]].kind == TokenKind::LeftGroup
                && leading[k].is_empty()
                && trailing[k].is_none()
            {
                trailing[k] = trailing[k - 1].take();
            }
        }
        Comments {
            leading,
            trailing,
            blank,
        }
    }
}

// ---------------------------------------------------------------------------
// Pass 2: layout

#[derive(Debug)]
enum Doc {
    Text(String),
    /// A space, or a line break when its group breaks.
    Line,
    /// Nothing, or a line break when its group breaks.
    SoftLine,
    HardLine,
    Indent(Box<Doc>),
    Concat(Vec<Doc>),
    Group {
        doc: Box<Doc>,
        /// The group must break.
        force: bool,
        /// It holds a hard line break, so every enclosing group breaks too.
        hard: bool,
        /// It holds a trailing comment, so every enclosing bracket breaks too.
        suffix: bool,
    },
    /// A comma. Unlike other text, it may follow a trailing comment on the
    /// same line, since the comment is printed after it.
    Punct(&'static str),
    /// A comma printed only when its group breaks.
    IfBreak(&'static str),
    /// A bracket that ends a [`Doc::HuggingChain`].
    Hug(Box<Doc>),
    /// A run whose line may break, ending in a bracket. When the bracket
    /// must break anyway, holding a comment, or wouldn't fit on a line of
    /// its own, the run stays on one line and only the bracket breaks:
    /// `RECORD Score WITH {`. `segment` is how wide the run's last line
    /// would be, from its last break to the bracket's end, written flat.
    HuggingChain {
        doc: Box<Doc>,
        segment: Option<usize>,
        force: bool,
    },
    /// Indented when its enclosing group breaks.
    IndentIfBreak(Box<Doc>),
    /// A trailing comment, printed at the end of the line.
    LineSuffix(String),
    /// A raw string: its opening quotes and the lines of its value, indented
    /// one level past the current line.
    Raw {
        quotes: String,
        lines: Vec<String>,
    },
    /// A line string: the lines of its value, each after a `#`. It ends its
    /// line, so what follows goes on the next one.
    LineString(Vec<String>),
}

fn indent(doc: Doc) -> Doc {
    Doc::Indent(Box::new(doc))
}

/// Whether `doc` holds a hard line break and whether it holds a trailing
/// comment, outside the groups it holds (whose own flags count instead).
fn holds(doc: &Doc) -> (bool, bool) {
    match doc {
        Doc::HardLine => (true, false),
        // A raw string breaks the brackets around it, like a trailing comment.
        Doc::LineSuffix(_) | Doc::Raw { .. } | Doc::LineString(_) => (false, true),
        Doc::Indent(doc) => holds(doc),
        Doc::Concat(docs) => docs
            .iter()
            .map(holds)
            .fold((false, false), |(a, b), (c, d)| (a || c, b || d)),
        Doc::Group { hard, suffix, .. } => (*hard, *suffix),
        Doc::Hug(doc) | Doc::IndentIfBreak(doc) => holds(doc),
        Doc::HuggingChain { doc, .. } => holds(doc),
        _ => (false, false),
    }
}

impl Chain {
    /// The run laid out, ending in `last` when given: a bracket, or what a
    /// `⁽` after it groups. That last part breaks inside itself before the
    /// run breaks, when it must break anyway or wouldn't fit on a line of its
    /// own, or when the run breaks only once, to put one word on its own
    /// line before it, as `WITH` before `[` or `=` before `⁽MATCH`.
    fn into_doc(self, last: Option<Doc>) -> Doc {
        let Chain {
            first,
            mut head,
            mut tail,
        } = self;
        let Some(last) = last else {
            head.push(indent(Doc::Concat(tail)));
            return Doc::Concat(vec![first, chain_group(Doc::Concat(head))]);
        };
        // What the last part holds breaks it, not the run.
        let hard = head.iter().chain(&tail).any(|doc| holds(doc).0);
        let from = tail
            .iter()
            .rposition(|doc| matches!(doc, Doc::Line))
            .map_or(0, |line| line + 1);
        let lone_word = from == 1
            && tail[from..]
                .iter()
                .filter(|doc| !matches!(doc, Doc::Text(text) if text == " "))
                .count()
                == 1;
        let segment = tail[from..]
            .iter()
            .chain(std::iter::once(&last))
            .map(flat_width)
            .sum::<Option<usize>>();
        tail.push(Doc::Hug(Box::new(last)));
        head.push(Doc::IndentIfBreak(Box::new(Doc::Concat(tail))));
        Doc::Concat(vec![
            first,
            Doc::HuggingChain {
                doc: Box::new(Doc::Concat(head)),
                segment: segment.filter(|_| !lone_word),
                force: hard,
            },
        ])
    }
}

/// How wide `doc` is written flat, unless something in it must break.
fn flat_width(doc: &Doc) -> Option<usize> {
    match doc {
        Doc::Text(text) if text.contains('\n') => None,
        Doc::Text(text) => Some(text.chars().count()),
        Doc::Line => Some(1),
        Doc::SoftLine | Doc::IfBreak(_) => Some(0),
        Doc::Punct(text) => Some(text.len()),
        Doc::Indent(doc) | Doc::Hug(doc) | Doc::IndentIfBreak(doc) => flat_width(doc),
        Doc::Concat(docs) => docs.iter().map(flat_width).sum(),
        Doc::Group { doc, force, .. } | Doc::HuggingChain { doc, force, .. } => {
            (!force).then(|| flat_width(doc)).flatten()
        }
        Doc::HardLine | Doc::LineSuffix(_) | Doc::Raw { .. } | Doc::LineString(_) => None,
    }
}

/// A bracketed sequence, which breaks when it holds a comment, or when `force`.
fn bracket_group(doc: Doc, force: bool) -> Doc {
    let (hard, suffix) = holds(&doc);
    Doc::Group {
        doc: Box::new(doc),
        force: force || hard || suffix,
        hard: hard || force,
        suffix,
    }
}

/// A `₎` chain. A trailing comment inside moves to the end of its line
/// instead of breaking the chain.
fn chain_group(doc: Doc) -> Doc {
    let (hard, suffix) = holds(&doc);
    Doc::Group {
        doc: Box::new(doc),
        force: hard,
        hard,
        suffix,
    }
}

struct Builder<'a> {
    /// A kept token's index, by where it starts in the simplified source.
    index: HashMap<usize, usize>,
    comments: &'a Comments,
    tokens: &'a [&'a Token],
    /// Set at the start of an element, holding whether a blank line may come
    /// before it. Taken by the element's first token.
    start: Option<bool>,
    /// The kept tokens a line may break before, from the [`Layout`].
    breaks: HashSet<usize>,
    /// Set while formatting the run after a `₎`, whose symbol word is an
    /// operator spaced from what follows, `a₎ + c`, rather than a prefix.
    after_left_group: bool,
    /// Set while formatting the left of a `⁽`: a run whose line may break
    /// leaves its parts in `deferred`, so what `⁽` groups joins its last line.
    defer_chain: bool,
    deferred: Option<Chain>,
}

/// A run whose line may break: its first item, the items up to its first
/// break, and the rest, indented when it breaks.
struct Chain {
    first: Doc,
    head: Vec<Doc>,
    tail: Vec<Doc>,
}

impl Builder<'_> {
    fn document(&mut self, tree: &SyntaxTree) -> Doc {
        let elements = &tree.sequence.elements;
        let mut parts = Vec::new();
        for (i, element) in elements.iter().enumerate() {
            if i > 0 {
                parts.push(Doc::HardLine);
            }
            self.start = Some(i > 0);
            parts.push(self.expression(&element.expression));
            if elements.len() > 1 {
                parts.push(Doc::Punct(","));
            }
            if let Some(comma) = &element.comma {
                parts.push(self.comma_comments(comma));
            }
        }
        let end = self.index[&tree.end.span.start];
        for (j, comment) in self.comments.leading[end].iter().enumerate() {
            if !elements.is_empty() || j > 0 {
                parts.push(Doc::HardLine);
                if comment.blank {
                    parts.push(Doc::HardLine);
                }
            }
            parts.push(Doc::Text(comment.text.clone()));
        }
        Doc::Concat(parts)
    }

    fn expression(&mut self, expression: &Expression) -> Doc {
        let defer = std::mem::take(&mut self.defer_chain);
        match expression {
            Expression::Run(run) => {
                let after_left_group = std::mem::take(&mut self.after_left_group);
                let breaks: Vec<bool> = run
                    .items
                    .iter()
                    .enumerate()
                    .map(|(i, item)| {
                        let first = match item {
                            Item::Atom(token) | Item::Skipped(token) => token,
                            Item::Group(group) => &group.open,
                        };
                        i > 0 && self.breaks.contains(&self.index[&first.span.start])
                    })
                    .collect();
                // The items up to the first break, then the rest indented,
                // each break a line break when the run doesn't fit.
                let mut head = Vec::new();
                let mut tail = Vec::new();
                for (i, item) in run.items.iter().enumerate() {
                    let parts = match breaks[..=i].contains(&true) {
                        true => &mut tail,
                        false => &mut head,
                    };
                    if i > 0 && !((i > 1 || !after_left_group) && prefix_hugs(&run.items, i)) {
                        parts.push(match breaks[i] {
                            true => Doc::Line,
                            false => Doc::Text(" ".into()),
                        });
                    }
                    parts.push(match item {
                        Item::Atom(token) => self.token(token),
                        Item::Group(group) => self.group(group),
                        Item::Skipped(_) => unreachable!("a document with errors is not formatted"),
                    });
                }
                match tail.is_empty() {
                    true => Doc::Concat(head),
                    // The first item stays out of the group, so that a
                    // blank line or a comment before the run doesn't force
                    // it to break.
                    false => {
                        let hugged = matches!(
                            run.items.last(),
                            Some(Item::Group(group))
                                if matches!(group.kind, GroupKind::Brackets | GroupKind::Braces)
                        ) && !breaks[run.items.len() - 1];
                        let last = match hugged {
                            true => tail.pop(),
                            false => None,
                        };
                        let first = head.remove(0);
                        let chain = Chain { first, head, tail };
                        if defer && last.is_none() {
                            self.deferred = Some(chain);
                            return Doc::Concat(Vec::new());
                        }
                        chain.into_doc(last)
                    }
                }
            }
            Expression::LeftGroup(_) => {
                let mut links = Vec::new();
                let mut first = expression;
                while let Expression::LeftGroup(binary) = first {
                    links.push(binary);
                    first = &binary.left;
                }
                let first = self.expression(first);
                let mut rest = Vec::new();
                for binary in links.into_iter().rev() {
                    rest.push(self.token(&binary.operator));
                    rest.push(Doc::Line);
                    self.after_left_group = true;
                    rest.push(self.expression(&binary.right));
                    self.after_left_group = false;
                }
                chain_group(Doc::Concat(vec![first, indent(Doc::Concat(rest))]))
            }
            Expression::RightGroup(binary) => {
                self.defer_chain = true;
                let left = self.expression(&binary.left);
                self.defer_chain = false;
                let chain = self.deferred.take();
                let trailing = Doc::Concat(vec![
                    Doc::Text(" ".into()),
                    self.token(&binary.operator),
                    self.expression(&binary.right),
                ]);
                match chain {
                    Some(chain) => chain.into_doc(Some(trailing)),
                    None => Doc::Concat(vec![left, trailing]),
                }
            }
        }
    }

    fn group(&mut self, group: &Group) -> Doc {
        // Comments above an element stay outside its first bracket, or
        // their line breaks would break the bracket too.
        let (above, open) = match self.start.is_some() {
            true => (
                self.comments_above(&group.open),
                self.bare_token(&group.open),
            ),
            false => (Doc::Concat(Vec::new()), self.token(&group.open)),
        };
        let close = group
            .close
            .as_ref()
            .expect("a document with errors is not formatted");
        let close_index = self.index[&close.span.start];
        let close_comments = &self.comments.leading[close_index];
        let close_doc = Doc::Text(close.text.clone());
        let close_trailing = self.trailing(close_index);
        let elements = &group.sequence.elements;
        let custom = matches!(group.kind, GroupKind::Custom(_));
        if elements.is_empty() && close_comments.is_empty() {
            let pad = Doc::Text(if custom { " " } else { "" }.into());
            return Doc::Concat(vec![above, open, pad, close_doc, close_trailing]);
        }

        let mut inner = Vec::new();
        for (i, element) in elements.iter().enumerate() {
            self.start = Some(i > 0);
            inner.push(self.expression(&element.expression));
            let last = i + 1 == elements.len();
            // In parens, one element's comma decides the tree: `(x,)` is
            // `Parens[x]` but `(x)` is `x`. So it stays exactly as written.
            let lone_parens = group.kind == GroupKind::Parens && elements.len() == 1;
            inner.push(if lone_parens {
                Doc::Punct(if element.comma.is_some() { "," } else { "" })
            } else if !last || !close_comments.is_empty() {
                Doc::Punct(",")
            } else {
                Doc::IfBreak(",")
            });
            if let Some(comma) = &element.comma {
                inner.push(self.comma_comments(comma));
            }
            if !last {
                inner.push(Doc::Line);
            }
        }
        for (j, comment) in close_comments.iter().enumerate() {
            if !elements.is_empty() || j > 0 {
                inner.push(Doc::HardLine);
                if comment.blank {
                    inner.push(Doc::HardLine);
                }
            }
            inner.push(Doc::Text(comment.text.clone()));
        }

        let first_index = self.index[&group.open.span.start] + 1;
        let first = self.tokens[first_index];
        let before_close = self.tokens[close_index - 1];
        let last = if before_close.kind == TokenKind::Comma {
            self.tokens[close_index - 2]
        } else {
            before_close
        };
        let hugged_prefix = elements.first().is_some_and(|element| {
            prefix_hugs(&first_run(&element.expression).items, 1)
                && self.comments.trailing[first_index].is_none()
                && self.comments.leading[first_index + 1].is_empty()
                && !is_line_string(self.tokens[first_index + 1])
        });
        // Keep a lone symbol tight, as in `[||]`. Otherwise pad a symbol
        // at either edge so it cannot become part of an ordinary delimiter.
        let lone_token = first.span == last.span;
        let pad = |neighbor: &Token, tight: bool| {
            if custom
                || group.kind == GroupKind::Braces
                || (!tight && neighbor.kind == TokenKind::Word && is_symbol_word(&neighbor.text))
            {
                Doc::Line
            } else {
                Doc::SoftLine
            }
        };
        let mut body = vec![pad(first, lone_token || hugged_prefix)];
        body.extend(inner);
        let group = bracket_group(
            Doc::Concat(vec![
                open,
                indent(Doc::Concat(body)),
                pad(last, lone_token),
                close_doc,
            ]),
            !close_comments.is_empty(),
        );
        Doc::Concat(vec![above, group, close_trailing])
    }

    /// A token with its comments. At the start of an element, leading comments
    /// sit on their own lines above it. Elsewhere they break the line and
    /// continue one level in.
    fn token(&mut self, token: &Token) -> Doc {
        let k = self.index[&token.span.start];
        let leading = &self.comments.leading[k];
        let mut parts = Vec::new();
        match self.start {
            Some(_) => parts.push(self.comments_above(token)),
            None if !leading.is_empty() => {
                for comment in leading {
                    parts.push(indent(Doc::HardLine));
                    parts.push(Doc::Text(comment.text.clone()));
                }
                parts.push(indent(Doc::HardLine));
            }
            None => {}
        }
        parts.push(self.bare_token(token));
        Doc::Concat(parts)
    }

    /// The comments on their own lines above the token that starts an
    /// element, and the blank line before it.
    fn comments_above(&mut self, token: &Token) -> Doc {
        let k = self.index[&token.span.start];
        let mut parts = Vec::new();
        if let Some(mut allow_blank) = self.start.take() {
            for comment in &self.comments.leading[k] {
                if allow_blank && comment.blank {
                    parts.push(Doc::HardLine);
                }
                parts.push(Doc::Text(comment.text.clone()));
                parts.push(Doc::HardLine);
                allow_blank = true;
            }
            if allow_blank && self.comments.blank[k] {
                parts.push(Doc::HardLine);
            }
        }
        Doc::Concat(parts)
    }

    /// A token and the comment after it on its line.
    fn bare_token(&mut self, token: &Token) -> Doc {
        let k = self.index[&token.span.start];
        Doc::Concat(vec![token_text(token), self.trailing(k)])
    }

    fn trailing(&self, k: usize) -> Doc {
        match &self.comments.trailing[k] {
            Some(text) => Doc::LineSuffix(format!(" {text}")),
            None => Doc::Concat(Vec::new()),
        }
    }

    /// A comma's comments, which all go to the end of its line, since the
    /// comma itself is printed by the layout.
    fn comma_comments(&self, comma: &Token) -> Doc {
        let k = self.index[&comma.span.start];
        let mut parts: Vec<Doc> = self.comments.leading[k]
            .iter()
            .map(|comment| Doc::LineSuffix(format!(" {}", comment.text)))
            .collect();
        parts.push(self.trailing(k));
        Doc::Concat(parts)
    }
}

fn first_run(mut expression: &Expression) -> &crate::syntax::Run {
    loop {
        match expression {
            Expression::Run(run) => return run,
            Expression::LeftGroup(binary) | Expression::RightGroup(binary) => {
                expression = &binary.left
            }
        }
    }
}

/// Whether the item at `index` hugs the one before it: a symbol word that
/// starts a run, or a part of it after a keyword or a `#` line string,
/// hugs a name word, string
/// or group after it, as a prefix: `@glob`, `@"src"`, `` ERROR `missing ``.
/// A number stays apart, since `-` and a digit would read as a negative
/// number.
fn prefix_hugs(items: &[Item], index: usize) -> bool {
    let (Some(Item::Atom(first)), Some(second)) = (
        index.checked_sub(1).and_then(|before| items.get(before)),
        items.get(index),
    ) else {
        return false;
    };
    let starts = match index.checked_sub(2).map(|before| &items[before]) {
        None => true,
        Some(Item::Atom(token)) => match &token.kind {
            TokenKind::Word => is_keyword(&token.text),
            TokenKind::String(literal) => literal.kind == StringKind::Line,
            _ => false,
        },
        Some(_) => false,
    };
    starts
        && first.kind == TokenKind::Word
        && is_symbol_word(&first.text)
        && match second {
            Item::Group(_) => true,
            Item::Atom(token) => match token.kind {
                TokenKind::Word => !is_symbol_word(&token.text),
                TokenKind::String(_) => true,
                _ => false,
            },
            Item::Skipped(_) => false,
        }
}

fn token_text(token: &Token) -> Doc {
    match &token.kind {
        TokenKind::String(literal)
            if token.text.starts_with("\"\"\"") && token.text.contains('\n') =>
        {
            Doc::Raw {
                quotes: token.text.chars().take_while(|&c| c == '"').collect(),
                lines: if literal.value.is_empty() {
                    Vec::new()
                } else {
                    literal.value.split('\n').map(str::to_string).collect()
                },
            }
        }
        TokenKind::String(literal) if is_line_string(token) => {
            Doc::LineString(literal.value.split('\n').map(str::to_string).collect())
        }
        _ => Doc::Text(token.text.clone()),
    }
}

// ---------------------------------------------------------------------------
// Printing

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Flat,
    Break,
}

fn print(doc: &Doc) -> String {
    let mut printer = Printer {
        out: String::new(),
        column: 0,
        line_indent: 0,
        continuation: false,
        suffix: Vec::new(),
        after_line_string: None,
    };
    let mut stack = vec![(0, Mode::Break, doc)];
    while let Some((level, mode, doc)) = stack.pop() {
        match doc {
            Doc::Text(text) => printer.text(text),
            Doc::Line if mode == Mode::Flat => printer.text(" "),
            Doc::SoftLine if mode == Mode::Flat => {}
            Doc::Line | Doc::SoftLine | Doc::HardLine => printer.newline(level),
            Doc::Indent(doc) => stack.push((level + INDENT, mode, doc)),
            Doc::Concat(docs) => stack.extend(docs.iter().rev().map(|doc| (level, mode, doc))),
            Doc::Group { doc, force, .. } => {
                let width = WIDTH as isize - printer.column as isize;
                let mode = if *force {
                    Mode::Break
                } else if mode == Mode::Flat || fits(doc, width, &stack, false) {
                    Mode::Flat
                } else {
                    Mode::Break
                };
                stack.push((level, mode, doc));
            }
            Doc::Punct(text) => printer.punct(text),
            Doc::IfBreak(text) => {
                if mode == Mode::Break {
                    printer.punct(text);
                }
            }
            Doc::Hug(doc) => stack.push((level, Mode::Break, doc)),
            Doc::IndentIfBreak(doc) => stack.push((
                if mode == Mode::Break {
                    level + INDENT
                } else {
                    level
                },
                mode,
                doc,
            )),
            Doc::HuggingChain {
                doc,
                segment,
                force,
            } => {
                let width = WIDTH as isize - printer.column as isize;
                let alone = segment.is_some_and(|segment| level + INDENT + segment <= WIDTH);
                let mode = if *force {
                    Mode::Break
                } else if mode == Mode::Flat
                    || fits(doc, width, &stack, false)
                    || (!alone && fits(doc, width, &stack, true))
                {
                    Mode::Flat
                } else {
                    Mode::Break
                };
                stack.push((level, mode, doc));
            }
            Doc::LineSuffix(text) => printer.suffix.push(text.clone()),
            Doc::Raw { quotes, lines } => printer.raw(quotes, lines),
            Doc::LineString(lines) => printer.line_string(lines),
        }
    }
    printer.finish()
}

/// Whether `doc` fits flat in `width` columns, along with what follows it up
/// to the next line break.
fn fits(doc: &Doc, mut width: isize, rest: &[(usize, Mode, &Doc)], hug_breaks: bool) -> bool {
    let mut stack = vec![(Mode::Flat, doc)];
    let mut rest = rest.iter().rev();
    loop {
        let (mode, doc) = match stack.pop() {
            Some(next) => next,
            None => match rest.next() {
                Some(&(_, mode, doc)) => (mode, doc),
                None => return true,
            },
        };
        match doc {
            Doc::Text(text) => match text.split_once('\n') {
                Some((line, _)) => return width >= line.chars().count() as isize,
                None => width -= text.chars().count() as isize,
            },
            Doc::Line if mode == Mode::Flat => width -= 1,
            Doc::SoftLine if mode == Mode::Flat => {}
            Doc::Line | Doc::SoftLine | Doc::HardLine => return true,
            Doc::Indent(doc) => stack.push((mode, doc)),
            Doc::Concat(docs) => stack.extend(docs.iter().rev().map(|doc| (mode, doc))),
            Doc::Group { doc, force, .. } => {
                stack.push((if *force { Mode::Break } else { mode }, doc));
            }
            Doc::Punct(text) => width -= text.len() as isize,
            Doc::IfBreak(text) => {
                if mode == Mode::Break {
                    width -= text.len() as isize;
                }
            }
            Doc::Hug(doc) => stack.push((if hug_breaks { Mode::Break } else { mode }, doc)),
            Doc::IndentIfBreak(doc) => stack.push((mode, doc)),
            Doc::HuggingChain { doc, force, .. } => {
                stack.push((if *force { Mode::Break } else { mode }, doc));
            }
            Doc::LineSuffix(_) => {}
            Doc::Raw { quotes, .. } => return width >= quotes.len() as isize,
            Doc::LineString(lines) => {
                return width >= 2 + lines[0].chars().count() as isize;
            }
        }
        if width < 0 {
            return false;
        }
    }
}

struct Printer {
    out: String,
    column: usize,
    /// The indentation the current line started with.
    line_indent: usize,
    /// Whether the current line continues the one before, after a comment.
    continuation: bool,
    /// Trailing comments waiting for the end of the line.
    suffix: Vec<String>,
    /// A line string ended the current line, so the next text goes on a new
    /// one.
    after_line_string: Option<LineStringEnd>,
}

/// Where a line string stood, which decides where the text after it goes.
#[derive(Clone, Copy)]
enum LineStringEnd {
    /// It started its line: the text after it starts a line at that level.
    OwnLine,
    /// It followed other text: the text after it continues that line.
    AfterText,
}

impl Printer {
    /// Text after a trailing comment would be swallowed by it, so the comment
    /// ends its line first and the text continues one level in.
    fn text(&mut self, text: &str) {
        if self.after_line_string.is_some() {
            if text.trim().is_empty() {
                return;
            }
            self.leave_line_string();
        }
        if !self.suffix.is_empty() && !text.trim().is_empty() {
            self.continue_line();
        }
        self.out.push_str(text);
        self.column = match text.rsplit_once('\n') {
            Some((_, last)) => last.chars().count(),
            None => self.column + text.chars().count(),
        };
    }

    fn punct(&mut self, text: &str) {
        if self.after_line_string.is_some() {
            self.leave_line_string();
        }
        self.out.push_str(text);
        self.column += text.len();
    }

    fn newline(&mut self, level: usize) {
        self.end_line();
        self.out.push('\n');
        self.out.push_str(&" ".repeat(level));
        self.column = level;
        self.line_indent = level;
        self.continuation = false;
        self.after_line_string = None;
    }

    /// Starts the line after a line string.
    fn leave_line_string(&mut self) {
        match self.after_line_string {
            Some(LineStringEnd::OwnLine) => self.newline(self.line_indent),
            Some(LineStringEnd::AfterText) => self.continue_line(),
            None => {}
        }
    }

    /// Each line of the value after a `#`, the later ones at the column of the
    /// first `#`. Two line strings in a row get a blank line between them, or
    /// they would read back as one.
    fn line_string(&mut self, lines: &[String]) {
        if self.after_line_string.is_some() {
            self.trim();
            self.out.push('\n');
            self.leave_line_string();
        }
        // Only a line string that starts its line continues on the next, so
        // one of several lines must start a line.
        if !self.suffix.is_empty() || (lines.len() > 1 && self.column != self.line_indent) {
            self.continue_line();
        }
        let own_line = self.column == self.line_indent;
        let column = self.column;
        for (index, line) in lines.iter().enumerate() {
            if index > 0 {
                self.out.push('\n');
                self.out.push_str(&" ".repeat(column));
            }
            self.out.push('#');
            if !line.is_empty() {
                self.out.push(' ');
                self.out.push_str(line);
            }
            self.column = column
                + 1
                + if line.is_empty() {
                    0
                } else {
                    1 + line.chars().count()
                };
        }
        self.after_line_string = Some(if own_line {
            LineStringEnd::OwnLine
        } else {
            LineStringEnd::AfterText
        });
    }

    /// Breaks the line one level past the line it continues.
    fn continue_line(&mut self) {
        let level = if self.continuation {
            self.line_indent
        } else {
            self.line_indent + INDENT
        };
        self.newline(level);
        self.continuation = true;
    }

    fn end_line(&mut self) {
        self.trim();
        for text in self.suffix.drain(..) {
            self.out.push_str(&text);
        }
        self.trim();
    }

    fn trim(&mut self) {
        let trimmed = self.out.trim_end_matches(' ').len();
        self.out.truncate(trimmed);
    }

    /// The content lines and the closing line sit one level past the line
    /// the string opens on. Nothing may follow the opening quotes, so a
    /// waiting comment goes first.
    fn raw(&mut self, quotes: &str, lines: &[String]) {
        if self.after_line_string.is_some() {
            self.leave_line_string();
        }
        if !self.suffix.is_empty() {
            self.continue_line();
        }
        self.line_indent += INDENT;
        let inner = " ".repeat(self.line_indent);
        self.out.push_str(quotes);
        for line in lines {
            self.out.push('\n');
            if !line.is_empty() {
                self.out.push_str(&inner);
                self.out.push_str(line);
            }
        }
        self.out.push('\n');
        self.out.push_str(&inner);
        self.out.push_str(quotes);
        self.column = self.line_indent + quotes.len();
    }

    fn finish(mut self) -> String {
        self.end_line();
        if !self.out.is_empty() {
            self.out.push('\n');
        }
        self.out
    }
}
