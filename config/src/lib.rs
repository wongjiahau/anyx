//! anyx config: data and configuration files written in anyx, checked
//! against a schema that is itself an anyx config file. See `README.md`.
//!
//! ```
//! let schema = anyx_config::Schema::parse(
//!     "{ root ⁽Server, definitions [record (Server) [listens on (natural)]] }",
//! )
//! .unwrap();
//! assert!(schema.check("{ listens on 8080 }").is_empty());
//! assert_eq!(schema.check("{ listens on -1 }").len(), 1);
//! ```

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use anyx::{Node, NodeKind, Span};

/// The schema of schemas, which checks itself.
pub const META_SCHEMA: &str = include_str!("../schema.anyx");

/// One thing wrong with a file: where, and what, in one line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub span: Span,
    pub message: String,
}

impl Problem {
    fn new(span: Span, message: impl Into<String>) -> Self {
        Problem {
            span,
            message: message.into(),
        }
    }

    /// `path:line:column: message`.
    pub fn render(&self, path: &str, source: &str) -> String {
        let at = anyx::line_column(source, self.span.start);
        format!("{path}:{at}: {}", self.message)
    }
}

/// A compiled schema: the type of a file, and the types it names.
#[derive(Clone, Debug)]
pub struct Schema {
    root: Type,
    definitions: HashMap<String, Definition>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Type {
    Text,
    Natural,
    Integer,
    Decimal,
    /// A bare name, such as `Service`: a call of words only.
    Name,
    /// A field or case written with types in its slots.
    Shape,
    Value,
    List(Box<Type>),
    Defined(String),
}

/// The built-in types, by name.
const BUILT_IN: [(&str, Type); 7] = [
    ("text", Type::Text),
    ("natural", Type::Natural),
    ("integer", Type::Integer),
    ("decimal", Type::Decimal),
    ("name", Type::Name),
    ("shape", Type::Shape),
    ("value", Type::Value),
];

/// How a field or a case is written: its name, with `_` for each slot, and
/// the type of each slot. A value alone, such as `(text)`, is the name `_`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Shape {
    name: String,
    slots: Vec<Type>,
}

impl Shape {
    /// Whether it is a value alone, which takes any value of its type.
    fn is_value_alone(&self) -> bool {
        self.name == "_" && self.slots.len() == 1
    }
}

#[derive(Clone, Debug)]
struct Field {
    shape: Shape,
    presence: Presence,
}

#[derive(Clone, Debug)]
enum Presence {
    Required,
    Optional,
    /// The entry the field takes when a record leaves it out.
    Default(Node),
}

#[derive(Clone, Debug)]
enum Definition {
    Record(Vec<Field>),
    Variant(Vec<Shape>),
}

/// The one value a file holds.
fn document(source: &str) -> Result<Node, Vec<Problem>> {
    let parsed = anyx::parse(source);
    if !parsed.errors.is_empty() {
        return Err(parsed
            .errors
            .into_iter()
            .map(|error| Problem::new(error.span, error.message))
            .collect());
    }
    let mut nodes = parsed.syntax.nodes().into_iter();
    match (nodes.next(), nodes.next()) {
        (Some(node), None) => Ok(node),
        (None, _) => Err(vec![Problem::new(
            Span::empty(0),
            "the file holds no value",
        )]),
        (Some(_), Some(second)) => Err(vec![Problem::new(
            second.span,
            "the file holds more than one value; wrap them in `{ }` or `[ ]`",
        )]),
    }
}

/// How an entry or a value is written: its name, with `_` for each slot,
/// and what fills each slot. A value that is not a call, such as `"web"`,
/// is the name `_` around itself. So is an entry alone in parentheses, such
/// as `(C major)`, which a record reads as a value, not a name. A value's
/// own grouping, as in `restarts ⁽always`, only shapes the call around it.
fn written(node: &Node, entry: bool) -> (String, Vec<&Node>) {
    match &node.kind {
        NodeKind::Call(call) if !(entry && node.grouped) => {
            (call.name_text(), call.arguments.iter().collect())
        }
        _ => ("_".to_string(), vec![node]),
    }
}

/// A call of words only, such as `Restart policy`: its words.
fn bare_name(node: &Node) -> Option<String> {
    match &node.kind {
        NodeKind::Call(call) if call.arguments.is_empty() => Some(call.name_text()),
        _ => None,
    }
}

/// How a value is described in a message.
fn describe(node: &Node) -> String {
    match &node.kind {
        NodeKind::Number(text) => format!("the number {text}"),
        NodeKind::String(_) => "text".to_string(),
        NodeKind::Call(call) if call.arguments.is_empty() => {
            format!("the constructor `{}`", call.name_text())
        }
        NodeKind::Call(call) => format!("`{}`", call.name_text()),
        NodeKind::Parens(_) => "`( )`".to_string(),
        NodeKind::Brackets(_) => "a list".to_string(),
        NodeKind::Braces(_) => "a record".to_string(),
        NodeKind::CustomBracket(..) => "a custom bracket".to_string(),
        NodeKind::Underscore => "`_`".to_string(),
        NodeKind::Missing => "nothing".to_string(),
    }
}

fn type_text(ty: &Type) -> String {
    match ty {
        Type::List(item) => format!("list of ({})", type_text(item)),
        Type::Defined(name) => name.clone(),
        built_in => BUILT_IN
            .iter()
            .find(|(_, candidate)| candidate == built_in)
            .map_or_else(String::new, |(name, _)| (*name).to_string()),
    }
}

/// A shape as a reader writes it: `limited to (decimal) cores`.
fn shape_text(shape: &Shape) -> String {
    let mut slots = shape.slots.iter();
    shape
        .name
        .split(' ')
        .map(|part| match part {
            "_" => format!("({})", slots.next().map(type_text).unwrap_or_default()),
            word => word.to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether a number's text is a whole number: no point and no exponent.
fn is_whole(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let based = ["0x", "0X", "0b", "0B", "0o", "0O"]
        .iter()
        .any(|prefix| digits.starts_with(prefix));
    based
        || digits
            .chars()
            .all(|character| character.is_ascii_digit() || character == '_')
}

impl Schema {
    /// The schema of schemas.
    pub fn meta() -> &'static Schema {
        static META: OnceLock<Schema> = OnceLock::new();
        META.get_or_init(|| {
            let node = document(META_SCHEMA).expect("the meta-schema parses");
            Schema::compile(&node).expect("the meta-schema compiles")
        })
    }

    /// Reads a schema: checked against the meta-schema, then compiled, which
    /// resolves its type names and checks its defaults.
    pub fn parse(source: &str) -> Result<Schema, Vec<Problem>> {
        let node = document(source)?;
        let mut problems = Vec::new();
        Schema::meta().check_value(&node, &Schema::meta().root, &mut problems);
        if !problems.is_empty() {
            return Err(problems);
        }
        Schema::compile(&node)
    }

    /// Everything wrong with `source` as a file of this schema.
    pub fn check(&self, source: &str) -> Vec<Problem> {
        match document(source) {
            Ok(node) => {
                let mut problems = Vec::new();
                self.check_value(&node, &self.root, &mut problems);
                problems
            }
            Err(problems) => problems,
        }
    }

    fn compile(node: &Node) -> Result<Schema, Vec<Problem>> {
        let mut problems = Vec::new();
        let NodeKind::Braces(entries) = &node.kind else {
            return Err(vec![Problem::new(node.span, "a schema is a record `{ }`")]);
        };
        let entry = |name: &str| {
            entries.iter().find_map(|entry| match written(entry, true) {
                (written_name, values) if written_name == name => values.first().copied(),
                _ => None,
            })
        };
        let (Some(root), Some(listed)) = (entry("root _"), entry("definitions _")) else {
            return Err(vec![Problem::new(
                node.span,
                "a schema has `root (Type)` and `definitions [ ... ]`",
            )]);
        };
        let NodeKind::Brackets(listed) = &listed.kind else {
            return Err(vec![Problem::new(
                listed.span,
                "expected a list `[ ]` of definitions",
            )]);
        };
        // Each definition: its name, whether a record, its name's node, and
        // its fields or cases.
        let mut declared = Vec::new();
        for definition in listed {
            let (kind, values) = written(definition, false);
            let ([name, members], "record _ _" | "variant _ _") =
                (values.as_slice(), kind.as_str())
            else {
                problems.push(Problem::new(
                    definition.span,
                    "expected `record (Name) [ ... ]` or `variant (Name) [ ... ]`",
                ));
                continue;
            };
            let Some(text) = bare_name(name) else {
                problems.push(Problem::new(name.span, "a type's name is words only"));
                continue;
            };
            let NodeKind::Brackets(members) = &members.kind else {
                problems.push(Problem::new(members.span, "expected a list `[ ]`"));
                continue;
            };
            declared.push((text, kind == "record _ _", *name, members));
        }
        let mut names = HashSet::new();
        for (text, _, node, _) in &declared {
            if BUILT_IN.iter().any(|(built_in, _)| built_in == text) || text == "list of _" {
                problems.push(Problem::new(
                    node.span,
                    format!("`{text}` is a built-in type"),
                ));
            } else if !names.insert(text.clone()) {
                problems.push(Problem::new(
                    node.span,
                    format!("`{text}` is defined twice"),
                ));
            }
        }
        let resolve = |node: &Node, problems: &mut Vec<Problem>| type_of(node, &names, problems);
        let root = resolve(root, &mut problems);
        let mut definitions = HashMap::new();
        for (text, record, _, members) in &declared {
            let definition = if *record {
                let fields: Vec<Field> = members
                    .iter()
                    .filter_map(|member| field_of(member, &resolve, &mut problems))
                    .collect();
                no_clash(
                    fields.iter().map(|field| &field.shape),
                    members,
                    &mut problems,
                );
                Definition::Record(fields)
            } else {
                let cases: Vec<Shape> = members
                    .iter()
                    .filter_map(|member| shape_of(member, true, &resolve, &mut problems))
                    .collect();
                no_clash(cases.iter(), members, &mut problems);
                Definition::Variant(cases)
            };
            definitions.entry(text.clone()).or_insert(definition);
        }
        let schema = Schema {
            root: root.unwrap_or(Type::Value),
            definitions,
        };
        // A default is an entry of its field, checked as one.
        for (_, record, _, members) in &declared {
            if !record {
                continue;
            }
            for member in members.iter() {
                let Some(Field {
                    shape,
                    presence: Presence::Default(default),
                }) = field_of(member, &resolve, &mut Vec::new())
                else {
                    continue;
                };
                let (name, values) = written(&default, false);
                if name != shape.name || values.len() != shape.slots.len() {
                    problems.push(Problem::new(
                        default.span,
                        format!(
                            "a default is an entry of its field, `{}`",
                            shape_text(&shape)
                        ),
                    ));
                    continue;
                }
                for (value, slot) in values.into_iter().zip(&shape.slots) {
                    schema.check_value(value, slot, &mut problems);
                }
            }
        }
        if problems.is_empty() {
            Ok(schema)
        } else {
            Err(problems)
        }
    }

    fn check_value(&self, node: &Node, ty: &Type, problems: &mut Vec<Problem>) {
        let expected = |what: &str| {
            Problem::new(
                node.span,
                format!("expected {what}, found {}", describe(node)),
            )
        };
        match ty {
            Type::Text => {
                if !matches!(node.kind, NodeKind::String(_)) {
                    problems.push(expected("text in quotes"));
                }
            }
            Type::Natural | Type::Integer | Type::Decimal => {
                let fits = match &node.kind {
                    NodeKind::Number(text) => match ty {
                        Type::Natural => is_whole(text) && !text.starts_with('-'),
                        Type::Integer => is_whole(text),
                        _ => true,
                    },
                    _ => false,
                };
                if !fits {
                    problems.push(expected(match ty {
                        Type::Natural => "a whole number, 0 or more",
                        Type::Integer => "a whole number",
                        _ => "a number",
                    }));
                }
            }
            Type::Name => {
                if bare_name(node).is_none() {
                    problems.push(expected("a name of words only"));
                }
            }
            Type::Shape | Type::Value => {}
            Type::List(item) => match &node.kind {
                NodeKind::Brackets(items) => {
                    for each in items {
                        self.check_value(each, item, problems);
                    }
                }
                _ => problems.push(expected("a list `[ ]`")),
            },
            Type::Defined(name) => match &self.definitions[name] {
                Definition::Record(fields) => self.check_record(node, fields, problems),
                Definition::Variant(cases) => self.check_variant(node, name, cases, problems),
            },
        }
    }

    /// Whether `node` fits `ty`, without reporting why not.
    fn fits(&self, node: &Node, ty: &Type) -> bool {
        let mut problems = Vec::new();
        self.check_value(node, ty, &mut problems);
        problems.is_empty()
    }

    fn fits_shape(&self, values: &[&Node], shape: &Shape) -> bool {
        values.len() == shape.slots.len()
            && values
                .iter()
                .zip(&shape.slots)
                .all(|(value, slot)| self.fits(value, slot))
    }

    /// Each field, in order, takes the entry of its name; where fields share
    /// a name, the first entry whose values fit. An entry whose name no
    /// field has fills the first free field that is a value alone, as
    /// `(Part kind)`, when it fits.
    fn check_record(&self, node: &Node, fields: &[Field], problems: &mut Vec<Problem>) {
        let NodeKind::Braces(entries) = &node.kind else {
            problems.push(Problem::new(
                node.span,
                format!("expected a record `{{ }}`, found {}", describe(node)),
            ));
            return;
        };
        let written: Vec<_> = entries.iter().map(|entry| written(entry, true)).collect();
        let mut used = vec![false; entries.len()];
        let mut filled = vec![false; fields.len()];
        for (index, field) in fields.iter().enumerate() {
            let shared = fields
                .iter()
                .filter(|other| other.shape.name == field.shape.name)
                .count()
                > 1;
            for (position, (name, values)) in written.iter().enumerate() {
                if used[position] || *name != field.shape.name {
                    continue;
                }
                if shared {
                    if !self.fits_shape(values, &field.shape) {
                        continue;
                    }
                } else {
                    self.check_entry(&entries[position], values, &field.shape, problems);
                }
                used[position] = true;
                filled[index] = true;
                break;
            }
        }
        for (position, entry) in entries.iter().enumerate() {
            if used[position]
                || fields
                    .iter()
                    .any(|field| field.shape.name == written[position].0)
            {
                continue;
            }
            let free: Vec<usize> = (0..fields.len())
                .filter(|&index| !filled[index] && fields[index].shape.is_value_alone())
                .collect();
            let fitting = free
                .iter()
                .copied()
                .find(|&index| self.fits(entry, &fields[index].shape.slots[0]));
            // With one field to go to, say why the entry doesn't fit it.
            let taken = match (fitting, free.as_slice()) {
                (Some(index), _) => Some(index),
                (None, [index]) => {
                    self.check_value(entry, &fields[*index].shape.slots[0], problems);
                    Some(*index)
                }
                (None, _) => None,
            };
            if let Some(index) = taken {
                used[position] = true;
                filled[index] = true;
            }
        }
        for (position, entry) in entries.iter().enumerate() {
            if !used[position] {
                problems.push(Problem::new(
                    entry.span,
                    format!("no field `{}` is left to fill", written[position].0),
                ));
            }
        }
        for (index, field) in fields.iter().enumerate() {
            if !filled[index] && matches!(field.presence, Presence::Required) {
                problems.push(Problem::new(
                    Span::empty(node.span.start),
                    format!("missing the field `{}`", shape_text(&field.shape)),
                ));
            }
        }
    }

    fn check_entry(
        &self,
        entry: &Node,
        values: &[&Node],
        shape: &Shape,
        problems: &mut Vec<Problem>,
    ) {
        if values.len() != shape.slots.len() {
            problems.push(Problem::new(
                entry.span,
                format!("expected `{}`", shape_text(shape)),
            ));
            return;
        }
        for (value, slot) in values.iter().zip(&shape.slots) {
            self.check_value(value, slot, problems);
        }
    }

    /// A case of its name whose values fit; failing that, a case that is a
    /// value alone, such as `(text)`, which the value fits.
    fn check_variant(
        &self,
        node: &Node,
        type_name: &str,
        cases: &[Shape],
        problems: &mut Vec<Problem>,
    ) {
        let (name, values) = written(node, false);
        let named: Vec<&Shape> = cases
            .iter()
            .filter(|case| !case.is_value_alone() && case.name == name)
            .collect();
        if let [case] = named.as_slice() {
            return self.check_entry(node, &values, case, problems);
        }
        if named.iter().any(|case| self.fits_shape(&values, case)) {
            return;
        }
        let alone: Vec<&Shape> = cases.iter().filter(|case| case.is_value_alone()).collect();
        if named.is_empty() {
            if let [case] = alone.as_slice() {
                return self.check_value(node, &case.slots[0], problems);
            }
            if alone.iter().any(|case| self.fits(node, &case.slots[0])) {
                return;
            }
        }
        let cases = cases
            .iter()
            .map(|case| format!("`{}`", shape_text(case)))
            .collect::<Vec<_>>()
            .join(", ");
        problems.push(Problem::new(
            node.span,
            format!(
                "expected a `{type_name}`: one of {cases}; found {}",
                describe(node)
            ),
        ));
    }
}

/// The type a node names: a built-in, `list of (Type)`, or a definition.
fn type_of(node: &Node, names: &HashSet<String>, problems: &mut Vec<Problem>) -> Option<Type> {
    if let NodeKind::Call(call) = &node.kind
        && call.name_text() == "list of _"
    {
        return type_of(&call.arguments[0], names, problems).map(|item| Type::List(Box::new(item)));
    }
    let Some(name) = bare_name(node) else {
        problems.push(Problem::new(
            node.span,
            format!("{} is not a type", describe(node)),
        ));
        return None;
    };
    if let Some((_, built_in)) = BUILT_IN.iter().find(|(built_in, _)| *built_in == name) {
        return Some(built_in.clone());
    }
    if names.contains(&name) {
        Some(Type::Defined(name))
    } else {
        problems.push(Problem::new(
            node.span,
            format!("no type `{name}` is defined"),
        ));
        None
    }
}

/// A field or case as declared: written as it is used, with a type in each
/// slot.
fn shape_of(
    node: &Node,
    entry: bool,
    resolve: &impl Fn(&Node, &mut Vec<Problem>) -> Option<Type>,
    problems: &mut Vec<Problem>,
) -> Option<Shape> {
    let (name, values) = written(node, entry);
    let slots: Vec<Option<Type>> = values
        .iter()
        .map(|value| resolve(value, problems))
        .collect();
    Some(Shape {
        name,
        slots: slots.into_iter().collect::<Option<_>>()?,
    })
}

fn field_of(
    node: &Node,
    resolve: &impl Fn(&Node, &mut Vec<Problem>) -> Option<Type>,
    problems: &mut Vec<Problem>,
) -> Option<Field> {
    let (name, values) = written(node, true);
    let (shape, presence) = match (name.as_str(), values.as_slice()) {
        ("_ is optional", [shape]) => (*shape, Presence::Optional),
        ("_ defaults to _", [shape, default]) => (*shape, Presence::Default((*default).clone())),
        _ => {
            return shape_of(node, true, resolve, problems).map(|shape| Field {
                shape,
                presence: Presence::Required,
            });
        }
    };
    shape_of(shape, false, resolve, problems).map(|shape| Field { shape, presence })
}

/// Fields, or cases, may share a name, as overloads do, only when their
/// slot types tell them apart.
fn no_clash<'a>(
    shapes: impl Iterator<Item = &'a Shape>,
    members: &[Node],
    problems: &mut Vec<Problem>,
) {
    let shapes: Vec<&Shape> = shapes.collect();
    for (position, shape) in shapes.iter().enumerate() {
        if shapes[..position].contains(shape) {
            let span = members
                .get(position)
                .map_or(Span::empty(0), |member| member.span);
            problems.push(Problem::new(
                span,
                format!("`{}` is declared twice", shape_text(shape)),
            ));
        }
    }
}
