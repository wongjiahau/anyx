//! The formatter simplifies grouping, lays the rest out canonically,
//! keeps every comment, and never changes the call tree.

mod common;

use anyx::{ErrorCode, Layout, TriviaKind, format, format_with, parse};
use common::tree;

/// Formats `source`, asserting the result has the same tree, keeps every
/// comment, and formats to itself.
fn fmt(source: &str) -> String {
    let formatted = format(source).unwrap_or_else(|errors| panic!("{source:?}: {errors:?}"));
    assert_eq!(tree(&formatted), tree(source), "tree of {source:?}");
    assert_eq!(
        comments(&formatted),
        comments(source),
        "comments of {source:?}"
    );
    assert_eq!(
        format(&formatted).unwrap(),
        formatted,
        "not idempotent: {source:?}"
    );
    formatted
}

fn comments(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    let parsed = parse(source);
    let mut collect = |token: &anyx::Token| {
        for trivia in token.leading.iter().chain(&token.trailing) {
            if trivia.kind == TriviaKind::Comment {
                found.push(trivia.text.clone());
            }
        }
    };
    visit_sequence(&parsed.syntax.sequence, &mut collect);
    collect(&parsed.syntax.end);
    found
}

fn visit_sequence(sequence: &anyx::Sequence, f: &mut impl FnMut(&anyx::Token)) {
    for element in &sequence.elements {
        visit_expression(&element.expression, f);
        if let Some(comma) = &element.comma {
            f(comma);
        }
    }
}

fn visit_expression(expression: &anyx::Expression, f: &mut impl FnMut(&anyx::Token)) {
    use anyx::{Expression, Item};
    match expression {
        Expression::Run(run) => {
            for item in &run.items {
                match item {
                    Item::Atom(token) | Item::Skipped(token) => f(token),
                    Item::Group(group) => {
                        f(&group.open);
                        visit_sequence(&group.sequence, f);
                        if let Some(close) = &group.close {
                            f(close);
                        }
                    }
                }
            }
        }
        Expression::LeftGroup(binary) | Expression::RightGroup(binary) => {
            visit_expression(&binary.left, f);
            f(&binary.operator);
            visit_expression(&binary.right, f);
        }
    }
}

#[test]
fn redundant_sugar_and_parens_are_removed() {
    let cases = [
        ("1₎ f", "1 f\n"),
        ("f ⁽1", "f 1\n"),
        ("f ⁽[a]", "f [a]\n"),
        ("f ((1))", "f 1\n"),
        ("f ((x))", "f ⁽x\n"),
        ("(a₎ b)₎ c", "a₎ b₎ c\n"),
        ("1₎ + 2", "1 + 2\n"),
        ("a₎ + b₎ + c", "a + b₎ + c\n"),
        ("f ⁽1₎ g", "f ⁽1 g\n"),
        (
            "IF (x > 0) THEN (x) ELSE (0 - x)",
            "IF x > 0 THEN x ELSE 0 - x\n",
        ),
    ];
    for (source, expected) in cases {
        assert_eq!(fmt(source), expected, "{source:?}");
    }
}

/// An element alone in parentheses is a value, not a name: a record reads
/// `{ (any case) }` as a field without a name, and `{ any case }` as the field
/// `any case`. Parentheses nested in it still go.
#[test]
fn an_element_alone_in_parentheses_keeps_them() {
    let cases = [
        ("(x)", "(x)\n"),
        (
            "{ (any case), max depth (zero) }",
            "{ (any case), max depth ⁽zero }\n",
        ),
        ("[(text), x]", "[(text), x]\n"),
        ("(((x)))", "(x)\n"),
    ];
    for (source, expected) in cases {
        assert_eq!(fmt(source), expected, "{source:?}");
    }
}

#[test]
fn needed_sugar_and_parens_stay() {
    let cases = [
        "x₎ f\n",
        "f ⁽x\n",
        "f (_)\n",
        "(x,)\n",
        "x₎ y _\n",
        "a₎ (b₎ c)\n",
        "IF (T) THEN y\n",
        "LET s BE ⁽IF a THEN b ELSE c\n",
        "a ⁽b ⁽c\n",
    ];
    for source in cases {
        assert_eq!(fmt(source), source, "{source:?}");
    }
}

#[test]
fn grouping_parens_become_markers_when_the_call_tree_allows_it() {
    assert_eq!(fmt("f (x)"), "f ⁽x\n");
    assert_eq!(fmt("(x) f"), "x₎ f\n");
    assert_eq!(fmt("f (x) g"), "f (x) g\n");
    assert_eq!(fmt("f (x,)"), "f (x,)\n");
    assert_eq!(fmt("x < (+)"), "x < ⁽+\n");
}

#[test]
fn operators_are_spaced_canonically() {
    assert_eq!(fmt("a   ⁽   b"), "a ⁽b\n");
    assert_eq!(fmt("a   ₎   f"), "a₎ f\n");
    assert_eq!(fmt("x₎ +y₎ - z"), "x + y₎ - z\n");
    // A symbol word that starts a run is a prefix and hugs what follows,
    // except a number, which `-` would make negative.
    assert_eq!(
        fmt("{ @ by name, @ \"src\", @ (x), @ 3}"),
        "{ @by name, @\"src\", @x, @ 3 }\n"
    );
    assert_eq!(fmt("f(x)"), "f ⁽x\n");
    assert_eq!(fmt("{a ⁽b}"), "{ a ⁽b }\n");
    assert_eq!(fmt("[ a , b , ]"), "[a, b]\n");
    assert_eq!(fmt("( a , b )"), "(a, b)\n");
    assert_eq!(fmt("{ }"), "{}\n");
}

#[test]
fn top_level_elements_get_their_own_lines() {
    assert_eq!(fmt("a, b"), "a,\nb,\n");
    assert_eq!(fmt("a,"), "a\n");
    assert_eq!(fmt(""), "");
}

#[test]
fn long_sequences_break_with_a_trailing_comma() {
    let long = (0..30)
        .map(|i| format!("item{i}"))
        .collect::<Vec<_>>()
        .join(", ");
    let formatted = fmt(&format!("list [{long}]"));
    assert!(
        formatted.starts_with("list [\n    item0,\n    item1,\n"),
        "{formatted}"
    );
    assert!(formatted.ends_with("    item29,\n]\n"), "{formatted}");
    assert!(
        formatted
            .lines()
            .all(|line| line.chars().count() <= anyx::WIDTH)
    );
}

#[test]
fn a_trailing_comma_keeps_a_single_element_in_parens() {
    let long = "x ".repeat(60);
    let grouped = fmt(&format!("f ({long})"));
    assert!(grouped.starts_with("f ⁽x"), "{grouped}");
    let parens = fmt(&format!("f ({long},)"));
    assert!(parens.trim_end().ends_with("x,\n)"), "{parens}");
}

#[test]
fn long_left_group_chains_break_after_each_marker() {
    let source = format!("{}₎ first step₎ second step", "word ".repeat(18).trim_end());
    let formatted = fmt(&source);
    assert!(
        formatted.contains("₎\n    first step₎\n    second step\n"),
        "{formatted}"
    );
}

#[test]
fn blank_lines_collapse_to_one() {
    assert_eq!(fmt("a,\n\n\n\nb"), "a,\n\nb,\n");
    assert_eq!(fmt("{\n\n a,\n\n\n b }"), "{\n    a,\n\n    b,\n}\n");
}

#[test]
fn comments_are_kept_in_place() {
    assert_eq!(
        fmt("## head\n\na, ## after a\nb"),
        "## head\n\na, ## after a\nb,\n"
    );
    assert_eq!(
        fmt("{ a, ## one\n  ## own line\n  b,\n  ## before close\n}"),
        "{\n    a, ## one\n    ## own line\n    b,\n    ## before close\n}\n"
    );
    assert_eq!(fmt("a\n## the end\n"), "a\n## the end\n");
    assert_eq!(fmt("{ ## open\n a }"), "{ ## open\n    a,\n}\n");
}

#[test]
fn comments_on_removed_tokens_move_to_a_neighbour() {
    assert_eq!(fmt("f ( ## note\n 1 )"), "f ## note\n    1\n");
    assert_eq!(fmt("1 ## one\n₎ f"), "1 ## one\n    f\n");
    assert_eq!(
        fmt("[a ## one\n ## two\n , b]"),
        "[\n    a, ## one\n    ## two\n    b,\n]\n"
    );
}

#[test]
fn comments_never_swallow_code() {
    // A comment in the middle of a run ends its line, and the run continues
    // one level in. So does one before a raw string, which must open a line's end.
    assert_eq!(fmt("f ## c\n x"), "f ## c\n    x\n");
    assert_eq!(fmt("x₎ f ## c\n₎ g"), "x₎ f₎ ## c\n    g\n");
    let formatted = fmt("f ## c\n \"\"\"\n  raw\n  \"\"\"");
    assert_eq!(
        formatted,
        "f ## c\n    \"\"\"\n        raw\n        \"\"\"\n"
    );
}

#[test]
fn raw_strings_are_reindented_with_their_value_kept() {
    let source = "score {\n        voice \"\"\"\n          bpm=90 # content\n\n            [S1] 3 3\n          \"\"\" }";
    let formatted = fmt(source);
    assert_eq!(
        formatted,
        "score {\n    voice \"\"\"\n        bpm=90 # content\n\n          [S1] 3 3\n        \"\"\",\n}\n"
    );
    assert_eq!(
        fmt("x \"\"\"\r\n  a\r\n  b\r\n  \"\"\""),
        "x \"\"\"\n    a\r\n    b\n    \"\"\"\n"
    );
    assert_eq!(fmt("x \"\"\"\n\"\"\""), "x \"\"\"\n    \"\"\"\n");
    assert_eq!(
        fmt("x \"\"\"\"\n  \"\"\"\n  \"\"\"\""),
        "x \"\"\"\"\n    \"\"\"\n    \"\"\"\"\n"
    );
}

#[test]
fn inline_raw_strings_preserve_their_spelling() {
    assert_eq!(
        fmt("f(\"\"\"  ^\\d+$  \"\"\",x)"),
        "f (\"\"\"  ^\\d+$  \"\"\", x)\n"
    );
}

#[test]
fn documents_with_errors_are_not_formatted() {
    let errors = format("f (a").unwrap_err();
    assert_eq!(errors[0].code, ErrorCode::UnclosedBracket);
}

#[test]
fn fixtures_format_stably() {
    for name in ["config", "grammar", "json", "rg"] {
        let path = format!("{}/tests/fixtures/{name}.anyx", env!("CARGO_MANIFEST_DIR"));
        fmt(&std::fs::read_to_string(path).unwrap());
    }
}

/// Random documents built from every kind of token, comments and line breaks
/// included. Those that parse without errors must format to the same tree.
#[test]
fn random_documents_format_to_the_same_tree() {
    const PIECES: [&str; 34] = [
        "x",
        "y z",
        "IF",
        "THEN",
        "T",
        "+",
        "<=",
        "-",
        "_",
        "1",
        "2.5",
        "\"s\"",
        "₎",
        "₎",
        "⁽",
        "⁽",
        "(",
        ")",
        "(",
        ")",
        "[",
        "]",
        "{",
        "}",
        ",",
        " ",
        "\n",
        "\n\n",
        "## c\n",
        "# s\n",
        "# s\n  # t\n",
        "( _ )",
        "\"\"\"\n  raw\n  \"\"\"",
        "(a,)",
    ];
    let mut state: u64 = 0x1234_5678_9ABC_DEF0;
    let mut next = |bound: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % bound as u64) as usize
    };
    let mut formatted = 0;
    for _ in 0..20_000 {
        let length = 1 + next(24);
        let source: String = (0..length)
            .map(|_| format!("{} ", PIECES[next(PIECES.len())]))
            .collect();
        if parse(&source).errors.is_empty() {
            fmt(&source);
            formatted += 1;
        }
    }
    assert!(
        formatted > 500,
        "only {formatted} random documents were valid"
    );
}

#[test]
fn line_strings_end_their_line() {
    // The text after a line string goes on the next line: at the same level
    // when the string starts its line, one level in when it follows text.
    assert_eq!(
        fmt("# A record.\nRECORD x { # The path.\n path ⁽TEXT }"),
        "# A record.\nRECORD x {\n    # The path.\n    path ⁽TEXT,\n}\n"
    );
    assert_eq!(fmt("f # s\n x"), "f # s\n    x\n");
    assert_eq!(fmt("#\n# two\n#\nx"), "#\n# two\n#\nx\n");
}

#[test]
fn line_strings_in_a_row_stay_apart() {
    // Without the blank line, the second would continue the first.
    assert_eq!(fmt("# a\n\n# b\nx"), "# a\n\n# b\nx\n");
    assert_eq!(fmt("y # a\n# b\nx"), "y # a\n\n    # b\n    x\n");
}

/// Formats `source`, letting lines break before each of `words`.
fn fmt_breaking_before(source: &str, words: &[&str]) -> String {
    let mut layout = Layout::new();
    for word in words {
        for (offset, _) in source.match_indices(word) {
            layout.break_before(offset);
        }
    }
    let formatted = format_with(source, &layout).unwrap();
    assert_eq!(tree(&formatted), tree(source), "tree of {source:?}");
    formatted
}

#[test]
fn a_layout_breaks_a_call_only_when_it_is_too_long() {
    let short = "METHOD list files RETURNS files ⁽LIST file summary";
    assert_eq!(
        fmt_breaking_before(short, &["RETURNS"]),
        format!("{short}\n")
    );
    let long = "METHOD write (path ⁽TEXT) at revision (revision ⁽INTEGER) content (content ⁽TEXT) \
                RETURNS (new revision ⁽INTEGER) ERRORS [conflict at revision content, rejected, file errors]";
    assert_eq!(
        fmt_breaking_before(long, &["RETURNS", "ERRORS"]),
        "METHOD write (path ⁽TEXT) at revision (revision ⁽INTEGER) content (content ⁽TEXT)\n    \
         RETURNS (new revision ⁽INTEGER)\n    \
         ERRORS [conflict at revision content, rejected, file errors]\n"
    );
}

#[test]
fn a_layout_breaks_calls_inside_a_sequence_one_level_deeper() {
    let source = "[METHOD write (path ⁽TEXT) at revision (revision ⁽INTEGER) content (content ⁽TEXT) \
                  RETURNS (new revision ⁽INTEGER), METHOD list files RETURNS (files ⁽LIST ⁽file)]";
    assert_eq!(
        fmt_breaking_before(source, &["RETURNS"]),
        "[\n    METHOD write (path ⁽TEXT) at revision (revision ⁽INTEGER) content (content ⁽TEXT)\n        \
         RETURNS new revision ⁽INTEGER,\n    METHOD list files RETURNS files ⁽LIST file,\n]\n"
    );
}

#[test]
fn a_mark_on_the_first_item_of_a_call_is_ignored() {
    assert_eq!(
        fmt_breaking_before("RETURNS x", &["RETURNS"]),
        "RETURNS x\n"
    );
}

/// Marks only move line breaks, wherever they are.
#[test]
fn random_layouts_keep_the_tree() {
    for name in ["config", "grammar", "json", "rg"] {
        let path = format!("{}/tests/fixtures/{name}.anyx", env!("CARGO_MANIFEST_DIR"));
        let source = std::fs::read_to_string(path).unwrap();
        for step in 1..8 {
            let mut layout = Layout::new();
            (0..source.len())
                .step_by(step)
                .for_each(|offset| layout.break_before(offset));
            let formatted = format_with(&source, &layout).unwrap();
            assert_eq!(tree(&formatted), tree(&source), "{name}, every {step}");
        }
    }
}

#[test]
fn a_blank_line_or_comment_before_a_call_does_not_break_it() {
    let source = "f,\n\n## c\nMETHOD x RETURNS (y ⁽TEXT)";
    assert_eq!(
        fmt_breaking_before(source, &["RETURNS"]),
        "f,\n\n## c\nMETHOD x RETURNS y ⁽TEXT,\n"
    );
}

#[test]
fn a_prefix_after_a_keyword_hugs_what_follows() {
    assert_eq!(
        anyx::format("add 1 to 2 ERROR ` overflow").unwrap(),
        "add 1 to 2 ERROR `overflow\n"
    );
    assert_eq!(anyx::format("x RETURNS ` red").unwrap(), "x RETURNS `red\n");
    assert_eq!(anyx::format("a - b").unwrap(), "a - b\n");
    assert_eq!(
        anyx::format("[\n  # Gone.\n  ` trashed,\n]").unwrap(),
        "[\n    # Gone.\n    `trashed,\n]\n"
    );
}

#[test]
fn formats_dot_and_colon_symbol_runs() {
    assert_eq!(fmt(".. File Errors").trim_end(), "..File Errors");
    assert_eq!(fmt(":: Name").trim_end(), "::Name");
    assert_eq!(fmt("a::b").trim_end(), "a :: b");
    assert_eq!(fmt("1..3").trim_end(), "1 .. 3");
    fmt("left₎ .. right");
    fmt("left ⁽:: right");
}

/// A group a grammar reads with `PARENTHESIS` stays as written, though
/// dropping it leaves the same call tree; nested parentheses still go.
#[test]
fn a_kept_group_stays_as_written() {
    let kept = |source: &str, group: &str| {
        let mut layout = Layout::new();
        layout.keep_group(source.find(group).unwrap());
        format_with(source, &layout).unwrap()
    };
    assert_eq!(fmt("(a : b) DEFAULT c"), "a : b DEFAULT c\n");
    assert_eq!(kept("(a : b) DEFAULT c", "a :"), "(a : b) DEFAULT c\n");
    assert_eq!(kept("a : b₎ DEFAULT c", "a :"), "a : b₎ DEFAULT c\n");
    assert_eq!(kept("(m : M) x", "m :"), "(m : M) x\n");
    assert_eq!(kept("f (((x)))", "x"), "f (x)\n");
}

/// Parens around a call split at an operator stay parens: `n : Natural₎
/// points` would read as if `:` reached `points`.
#[test]
fn parens_around_an_operator_call_stay() {
    assert_eq!(fmt("(n : Natural) points"), "(n : Natural) points\n");
    assert_eq!(fmt("f (a + b)"), "f (a + b)\n");
    assert_eq!(fmt("f ((a + b))"), "f (a + b)\n");
    assert_eq!(fmt("f (g x)"), "f ⁽g x\n");
}

/// A run that breaks once, before the word that leads to its last bracket
/// or `⁽`, stays on one line, and only that last part breaks.
#[test]
fn a_last_bracket_breaks_before_its_run() {
    let fields: Vec<String> = (1..=12).map(|n| format!("field number {n}")).collect();
    let record = format!("RECORD Score WITH {{ {} }}", fields.join(", "));
    let expected = format!(
        "RECORD Score WITH {{\n{}}}\n",
        fields
            .iter()
            .map(|field| format!("    {field},\n"))
            .collect::<String>()
    );
    assert_eq!(fmt_breaking_before(&record, &["WITH"]), expected);
    // A comment in the bracket breaks it, not the run.
    assert_eq!(
        fmt_breaking_before("RECORD Score WITH {\n ## c\n a, b }", &["WITH"]),
        "RECORD Score WITH {\n    ## c\n    a,\n    b,\n}\n"
    );
    let function = "FUNCTION size of (shape : Shape) : Natural = ⁽MATCH shape WITH [\
        WHEN circle of (radius) THEN radius, WHEN square of (side) THEN side]";
    assert_eq!(
        fmt_breaking_before(function, &["="]),
        "FUNCTION size of (shape : Shape) : Natural = ⁽MATCH shape WITH [\n    \
         WHEN circle of (radius) THEN radius,\n    WHEN square of (side) THEN side,\n]\n"
    );
    // When the run's line is too long, it breaks, and the last part fits.
    let long = function.replace("size of", &"very ".repeat(12));
    assert_eq!(
        fmt_breaking_before(&long, &["="]),
        format!(
            "FUNCTION {}(shape : Shape) : Natural\n    \
             = ⁽MATCH shape WITH [WHEN circle of (radius) THEN radius, WHEN square of (side) THEN side]\n",
            "very ".repeat(12)
        )
    );
}

/// A comment above an element doesn't break the element's first bracket.
#[test]
fn a_comment_above_an_element_leaves_its_brackets_alone() {
    assert_eq!(
        fmt("[\n  a,\n  ## c\n  (s : T) z,\n]"),
        "[\n    a,\n    ## c\n    (s : T) z,\n]\n"
    );
}
