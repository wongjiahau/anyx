//! `core/self-hosted/parser.anyx`, the surface parser written in the core,
//! against `crates/anyx`: for each input, the tree the core computes must be
//! the tree `anyx::parse` builds, written as the core's values.

use anyx::{Expression, GroupKind, Item, Sequence, Token, TokenKind};
use anyx_core::{
    files,
    kernel::{Index, Term, read_back},
    parser,
    parser::support,
};
use std::time::{Duration, Instant};

const PARSER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../core/self-hosted/parser.anyx"
);

#[test]
fn the_core_parser_builds_the_tree_crates_anyx_builds() {
    // The checker and the evaluator recurse once per list cell.
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(compare)
        .unwrap()
        .join()
        .unwrap();
}

// cargo test --release -p anyx-core --test self_hosted_parser parser_timings -- --ignored --nocapture
#[test]
#[ignore = "release benchmark"]
fn parser_timings() {
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(measure_parser)
        .unwrap()
        .join()
        .unwrap();
}

fn measure_parser() {
    let started = Instant::now();
    let files = files::load(PARSER, |path: &str| std::fs::read_to_string(path)).unwrap();
    let loaded = started.elapsed();
    let started = Instant::now();
    let checker = files.check().unwrap().checker;
    println!("load {loaded:?}, check {:?}", started.elapsed());
    println!("bytes | lex | parse supplied tokens | parse from text | tree readback (median of 5)");

    let mut parse_tokens = term(&files, "parsing tokens (empty list of (Token))");
    checker.synthesize(&parse_tokens).unwrap();
    let Term::Apply { arguments, .. } = &mut parse_tokens else {
        panic!("expected a call of parsing tokens");
    };
    arguments[0] = Term::Local(Index(0));

    for count in [2, 4, 8, 16] {
        let input = "f (x),".repeat(count);
        let characters = characters(&input);
        let lex = term(&files, &format!("tokens of ({characters})"));
        let parse = term(&files, &format!("parse ({characters})"));
        checker.synthesize(&lex).unwrap();
        checker.synthesize(&parse).unwrap();
        let tokens = checker.evaluate_in(&lex, &[]).unwrap();
        let tree = checker.evaluate_in(&parse, &[]).unwrap();
        let lex_time = median_time(|| checker.evaluate_in(&lex, &[]).unwrap());
        let parse_tokens_time = median_time(|| {
            checker
                .evaluate_in(&parse_tokens, std::slice::from_ref(&tokens))
                .unwrap()
        });
        let parse_time = median_time(|| checker.evaluate_in(&parse, &[]).unwrap());
        let read_back_time = median_time(|| read_back(&tree, 0).unwrap());
        println!(
            "{} | {lex_time:?} | {parse_tokens_time:?} | {parse_time:?} | {read_back_time:?}",
            input.len(),
        );
    }
}

fn median_time<T>(mut operation: impl FnMut() -> T) -> Duration {
    let mut samples: [Duration; 5] = std::array::from_fn(|_| {
        let started = Instant::now();
        let result = std::hint::black_box(operation());
        let elapsed = started.elapsed();
        drop(result);
        elapsed
    });
    samples.sort_unstable();
    samples[2]
}

fn compare() {
    let files =
        files::load(PARSER, |path: &str| std::fs::read_to_string(path)).unwrap_or_else(|error| {
            panic!("{}", error.message);
        });
    let checker = files
        .check()
        .unwrap_or_else(|error| panic!("{}", error.message))
        .checker;
    let evaluate = |source: &str, r#type: &str| {
        let term = term(&files, source);
        checker
            .check(&term, &self::term(&files, r#type))
            .unwrap_or_else(|error| {
                panic!("{error}: {source}");
            });
        checker.normalize(&term).unwrap()
    };
    for input in [
        "",
        "f (x)",
        "a, b",
        "a,,b",
        "a,",
        ",",
        "a ⁽b₎ c ⁽d",
        "(a, b,)",
        "sum of (x) + 1",
        "1₎ + 1₎ + 2",
        "f ⁽x",
        "a ⁽b ⁽c",
        "a₎ b ⁽c₎ d",
        "LAMBDA order = ⁽save ⁽approve (order)",
        "USING (continue _ on success with _) IN ⁽save ⁽GET ⁽load order (id)",
        "[a, {b}]",
        "(<| x |>)",
        "(< x)",
        "(<x)",
        "|>)",
        "( x",
        ") x",
        "(x]",
        "[(x])",
        "<= 10mb",
        "x_1 y2",
    ] {
        let parsed = anyx::parse(input);
        let expected = expressions(&parsed.syntax.sequence);
        let actual = evaluate(&format!("parse ({})", characters(input)), "Expressions");
        assert_eq!(
            actual,
            evaluate(&expected, "Expressions"),
            "for {input:?}, crates/anyx builds {expected}"
        );
        // The types prove the tree and what is left over are the tokens;
        // that fuel never runs out, so nothing is left over, is tested.
        assert_eq!(
            evaluate(
                &format!("left over of (parsing ({}))", characters(input)),
                "List of (Token)"
            ),
            evaluate("empty list of (Token)", "List of (Token)"),
            "for {input:?}, tokens are left over"
        );
    }
}

fn term(files: &files::Files, source: &str) -> Term {
    let parsed = support::parse(source, |nodes| {
        let mut expressions = support::document(nodes);
        let expression = expressions.one(parser::decode_expression, "an expression")?;
        expressions.finish()?;
        Ok(expression)
    });
    assert!(parsed.syntax_errors.is_empty(), "{source}");
    let expression = parsed.document.unwrap_or_else(|_| panic!("{source}"));
    let lowered = files
        .lower_expression(&expression)
        .unwrap_or_else(|error| panic!("{}: {source}", error.message));
    Term::try_from(&lowered).unwrap()
}

/// `text` as the core's `Character`s, as a host would read it in.
fn characters(text: &str) -> String {
    list(
        "Character",
        text.chars().map(|character| match character {
            ',' => "comma".to_owned(),
            '₎' => "left group".to_owned(),
            '⁽' => "right group".to_owned(),
            '(' => "opening (parenthesis)".to_owned(),
            '[' => "opening (square bracket)".to_owned(),
            '{' => "opening (brace)".to_owned(),
            ')' => "closing (parenthesis)".to_owned(),
            ']' => "closing (square bracket)".to_owned(),
            '}' => "closing (brace)".to_owned(),
            '#' | '"' => panic!("the core parser doesn't read comments or strings yet"),
            c if c.is_whitespace() => "space".to_owned(),
            c if c.is_alphabetic() || c == '_' => format!("letter {}", u32::from(c)),
            c if c.is_ascii_digit() => format!("digit {}", u32::from(c) - u32::from('0')),
            '<' => "symbol (less than)".to_owned(),
            '>' => "symbol (greater than)".to_owned(),
            c => format!("symbol (coded {})", u32::from(c)),
        }),
    )
}

/// The core's `List of (item)`, from its constructors.
fn list(item: &str, items: impl DoubleEndedIterator<Item = String>) -> String {
    items
        .rev()
        .fold(format!("empty list of ({item})"), |rest, first| {
            format!("list of ({item}) starting ({first}) then ({rest})")
        })
}

/// The core's `Expressions`: each element with its `,`, or, only for the
/// last, without one.
fn expressions(sequence: &Sequence) -> String {
    let last = sequence.elements.len();
    sequence.elements.iter().enumerate().rev().fold(
        "no expressions".to_owned(),
        |rest, (index, element)| match &element.comma {
            Some(_) => format!(
                "({}) and comma then ({rest})",
                expression(&element.expression)
            ),
            None => {
                assert_eq!(
                    index + 1,
                    last,
                    "only the last element goes without a comma"
                );
                format!("({}) at the end", expression(&element.expression))
            }
        },
    )
}

fn expression(expression: &Expression) -> String {
    match expression {
        Expression::Run(run) => format!(
            "run ({})",
            run.items
                .iter()
                .rev()
                .fold("no items".to_owned(), |rest, item| {
                    format!("({}) then ({rest})", self::item(item))
                })
        ),
        Expression::LeftGroup(binary) => format!(
            "({}) grouped before ({})",
            self::expression(&binary.left),
            self::expression(&binary.right)
        ),
        Expression::RightGroup(binary) => format!(
            "({}) before grouped ({})",
            self::expression(&binary.left),
            self::expression(&binary.right)
        ),
    }
}

fn item(item: &Item) -> String {
    match item {
        Item::Atom(token) => format!("atom ({})", self::token(token)),
        Item::Skipped(token) => format!("stray ({})", self::token(token)),
        Item::Group(group) => {
            let kind = group_kind(&group.kind);
            let elements = expressions(&group.sequence);
            match &group.close {
                Some(close) => format!(
                    "({kind}) group holding ({elements}) closed by ({})",
                    token(close)
                ),
                None => format!("unclosed ({kind}) group holding ({elements})"),
            }
        }
    }
}

fn token(token: &Token) -> String {
    match &token.kind {
        TokenKind::Word => format!("word ({})", characters(&token.text)),
        TokenKind::Number => format!("number ({})", characters(&token.text)),
        TokenKind::CloseParen => "closing (plain (parenthesis))".to_owned(),
        TokenKind::CloseBracket => "closing (plain (square bracket))".to_owned(),
        TokenKind::CloseBrace => "closing (plain (brace))".to_owned(),
        TokenKind::CloseCustom(bracket) => {
            format!(
                "closing ({})",
                group_kind(&GroupKind::Custom(bracket.clone()))
            )
        }
        kind => panic!("a tree doesn't hold a {kind:?} token as an item"),
    }
}

fn group_kind(kind: &GroupKind) -> String {
    match kind {
        GroupKind::Parens => "plain (parenthesis)".to_owned(),
        GroupKind::Brackets => "plain (square bracket)".to_owned(),
        GroupKind::Braces => "plain (brace)".to_owned(),
        GroupKind::Custom(bracket) => {
            let mut characters = bracket.open().chars();
            let bracket_name = match characters.next() {
                Some('(') => "parenthesis",
                Some('[') => "square bracket",
                _ => "brace",
            };
            format!(
                "custom ({bracket_name}) with ({})",
                self::characters(characters.as_str())
            )
        }
    }
}
