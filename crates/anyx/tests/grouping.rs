//! Every row of the grouping table, asserted on the abstract view.

mod common;

use anyx::{NamePart, NodeKind};
use common::{nodes, tree};

#[test]
fn left_group_is_left_associative_over_runs() {
    assert_eq!(tree("a b₎ c d₎ e f"), "(`_ e f` (`_ c d` `a b`))");
}

#[test]
fn right_group_is_right_associative() {
    assert_eq!(tree("a ⁽b ⁽c"), "(`a _` (`b _` c))");
}

#[test]
fn left_group_binds_tighter_than_right_group() {
    assert_eq!(tree("k ⁽x₎ f"), "(`k _` (`_ f` x))");
}

#[test]
fn right_group_inside_braces() {
    assert_eq!(
        tree("search { max depth ⁽3 }"),
        "(`search _` Braces[(`max depth _` 3)])"
    );
}

#[test]
fn negation_binds_hardest() {
    assert_eq!(tree("-5"), "-5");
    // A `-` with a space after it is a word.
    assert_eq!(tree("- 5"), "(`- _` 5)");
    assert_eq!(tree("x - 5"), "(`_ - _` x 5)");
    assert_eq!(tree("x - y"), "(`_ - _` x y)");
    assert_eq!(tree("x-y"), "(`_ - _` x y)");
    // A `-` before a digit always starts a number.
    assert_eq!(tree("x-5"), "(`x _` -5)");
    assert_eq!(tree("x-5"), tree("x -5"));
    assert_eq!(tree("5-3"), "(`_ _` 5 -3)");
    assert_eq!(tree("f -5"), "(`f _` -5)");
    assert_eq!(tree("[1, -2]"), "Brackets[1, -2]");
    assert_eq!(tree("a<-5"), "(`_ < _` a -5)");
    assert_eq!(tree("--5"), "(`- _` -5)");
    assert_eq!(tree("1₎ -5"), "(`_ _` 1 -5)");
    assert_eq!(tree("1₎ - 5"), "(`_ - _` 1 5)");
}

#[test]
fn switching_character_kind_splits_words() {
    assert_eq!(tree("x+1"), "(`_ + _` x 1)");
    assert_eq!(tree("a->b"), "(`_ -> _` a b)");
    assert_eq!(tree("null?"), "(`_ ?` null)");
}

#[test]
fn call_with_parens() {
    assert_eq!(tree("f(x)"), "(`f _` x)");
}

#[test]
fn left_group_after_a_number() {
    let nodes = nodes("1₎ to");
    let NodeKind::Call(call) = &nodes[0].kind else {
        panic!("expected a call, got {nodes:?}")
    };
    assert_eq!(call.name_text(), "_ to");
    assert_eq!(call.arguments[0].kind, NodeKind::Number("1".into()));
}

#[test]
fn a_number_has_at_most_one_fraction() {
    assert_eq!(tree("1.2.3"), "(`_ . _` 1.2 3)");
}

#[test]
fn left_group_takes_the_whole_run_on_its_right() {
    assert_eq!(
        tree(r#"rg₎ search "TODO" in "src""#),
        r#"(`_ search _ in _` rg "TODO" "src")"#
    );
    assert_eq!(tree("fd₎ (option) argument"), "(`_ _ argument` fd option)");
}

#[test]
fn commas_separate_inside_parens() {
    assert_eq!(tree(r#"("rg", x)"#), r#"Parens["rg", x]"#);
}

#[test]
fn empty_brackets_are_empty_sequences() {
    assert_eq!(tree("()"), "Parens[]");
    assert_eq!(tree("[]"), "Brackets[]");
    assert_eq!(tree("{}"), "Braces[]");
    assert_eq!(tree(""), "");
}

#[test]
fn trailing_comma_is_allowed() {
    assert_eq!(tree("[a, b,]"), "Brackets[a, b]");
    assert_eq!(tree("a, b,"), "a, b");
}

#[test]
fn newlines_are_plain_whitespace() {
    assert_eq!(tree("a\nb₎\n c ⁽d"), "(`_ c _` `a b` d)");
}

#[test]
fn semiright_group_is_an_ordinary_word() {
    assert_eq!(tree("a; b"), "(`_ ; _` a b)");
}

#[test]
fn spans_cover_each_node() {
    let nodes = nodes("f (a, b)₎ g");
    assert_eq!(nodes[0].span, anyx::Span::new(0, 13));
    let NodeKind::Call(call) = &nodes[0].kind else {
        unreachable!()
    };
    assert_eq!(call.arguments[0].span, anyx::Span::new(0, 8));
    let NamePart::Word { span, .. } = &call.name[1] else {
        unreachable!()
    };
    assert_eq!(*span, anyx::Span::new(12, 13));
}

#[test]
fn spans_cover_parens_that_only_group() {
    let text = |source: &str| {
        let nodes = nodes(source);
        source[nodes[0].span.start..nodes[0].span.end].to_string()
    };
    // The grouped node is the inner one, but a run holding it covers the parens.
    assert_eq!(text("(y)"), "y");
    assert_eq!(text("f (y)"), "f (y)");
    assert_eq!(text("x₎ f (y)"), "x₎ f (y)");
    assert_eq!(text("a ⁽(b)"), "a ⁽(b)");
    assert_eq!(text("(a)₎ f"), "(a)₎ f");
    assert_eq!(text("(a) < b"), "(a) < b");
    assert_eq!(text("IF (a) THEN b"), "IF (a) THEN b");
    let nodes = nodes("IF (a) b THEN c");
    let NodeKind::Call(call) = &nodes[0].kind else {
        unreachable!()
    };
    assert_eq!(call.arguments[0].span, anyx::Span::new(3, 8));
}

#[test]
fn line_column_is_one_based_and_counts_characters() {
    let source = "λ x\n  y";
    assert_eq!(
        anyx::line_column(source, 0),
        anyx::LineColumn { line: 1, column: 1 }
    );
    assert_eq!(
        anyx::line_column(source, 3),
        anyx::LineColumn { line: 1, column: 3 }
    );
    let y = source.find('y').unwrap();
    assert_eq!(
        anyx::line_column(source, y),
        anyx::LineColumn { line: 2, column: 3 }
    );
}

#[test]
fn left_group_puts_the_value_at_an_underscore() {
    assert_eq!(tree("x₎ y _"), "(`y _` x)");
    assert_eq!(tree("x₎ y _ z"), "(`y _ z` x)");
    assert_eq!(tree("x₎ y (z)"), "(`_ y _` x z)");
}

#[test]
fn right_group_puts_the_value_at_an_underscore() {
    assert_eq!(tree("f ⁽x"), "(`f _` x)");
    assert_eq!(tree("_ f ⁽x"), "(`_ f` x)");
    assert_eq!(tree("f _ g ⁽x"), "(`f _ g` x)");
}

#[test]
fn underscore_inside_brackets_belongs_to_the_brackets() {
    assert_eq!(tree("x₎ f (_)"), "(`_ f _` x Parens[_])");
    assert_eq!(tree("x₎ f [_]"), "(`_ f _` x Brackets[_])");
    assert_eq!(tree("_"), "_");
}

#[test]
fn user_defined_infix_operators() {
    assert_eq!(tree("1₎ + 1₎ + 2"), "(`_ + _` (`_ + _` 1 1) 2)");
}

#[test]
fn left_group_takes_the_underscore_before_right_group_can() {
    assert_eq!(tree("x₎ y _ ⁽z"), "(`y _ _` x z)");
}

#[test]
fn symbol_words_bind_looser_than_the_rest_of_the_run() {
    assert_eq!(tree("x < y < z"), "(`_ < _ < _` x y z)");
    assert_eq!(
        tree("my weight <= average (all weights) < max (all weights)"),
        "(`_ <= _ < _` `my weight` (`average _` `all weights`) (`max _` `all weights`))"
    );
    assert_eq!(tree("a + - b"), "(`_ + - _` a b)");
    assert_eq!(tree("x₎ _ + 1"), "(`_ + _` x 1)");
}

#[test]
fn keywords_bind_looser_than_symbol_words() {
    assert_eq!(
        tree("IF x > 0 THEN x ELSE 0 - x"),
        "(`IF _ THEN _ ELSE _` (`_ > _` x 0) x (`_ - _` 0 x))"
    );
    assert_eq!(
        tree("LET sign BE 1 + 2"),
        "(`LET _ BE _` sign (`_ + _` 1 2))"
    );
    assert_eq!(
        tree("FUNCTION max (items) by (order) RETURNS Item DO { x }"),
        "(`FUNCTION _ RETURNS _ DO _` (`max _ by _` items order) Item Braces[x])"
    );
}

#[test]
fn keyword_forms_are_flat_and_nest_through_right_group() {
    assert_eq!(
        tree("LET s BE IF a THEN b ELSE c"),
        "(`LET _ BE IF _ THEN _ ELSE _` s a b c)"
    );
    assert_eq!(
        tree("LET s BE ⁽IF a THEN b ELSE ⁽IF c THEN d ELSE e"),
        "(`LET _ BE _` s (`IF _ THEN _ ELSE _` a b (`IF _ THEN _ ELSE _` c d e)))"
    );
    assert_eq!(
        tree("x₎ IF _ THEN a ELSE b"),
        "(`IF _ THEN _ ELSE _` x a b)"
    );
}

#[test]
fn a_keyword_is_any_all_caps_name_word() {
    assert_eq!(tree("RETURNS T"), "`RETURNS T`");
    assert_eq!(tree("f X1 g"), "(`_ X1 _` f g)");
    assert_eq!(tree("If x Then y"), "`If x Then y`");
    assert_eq!(tree("f _1 g"), "`f _1 g`");
    assert_eq!(tree("parse URL (s)"), "(`_ URL _` parse s)");
}

#[test]
fn empty_stretches_between_keywords_are_not_slots() {
    assert_eq!(tree("FOR ALL [a] DO b"), "(`FOR ALL _ DO _` Brackets[a] b)");
    assert_eq!(tree("x DONE"), "(`_ DONE` x)");
}

#[test]
fn words_name_the_call_and_other_items_fill_its_slots() {
    assert_eq!(tree("my weight"), "`my weight`");
    assert_eq!(tree("list file in (dir)"), "(`list file in _` dir)");
    assert_eq!(tree(r#"print "hello""#), r#"(`print _` "hello")"#);
    assert_eq!(tree("f (a b)"), "(`f _` `a b`)");
    assert_eq!(tree("f _"), "(`f _` _)");
}

#[test]
fn parens_around_one_element_only_group() {
    assert_eq!(tree("(x)"), "x");
    assert_eq!(tree("((a b))"), "`a b`");
    assert_eq!(tree("(a,)"), "Parens[a]");
    assert_eq!(tree("(_)"), "Parens[_]");
}

#[test]
fn name_text_separates_words_with_spaces() {
    let nodes = nodes("x_ (y)");
    let NodeKind::Call(call) = &nodes[0].kind else {
        unreachable!()
    };
    // `x_` is one word, so it can't be mistaken for `x` then a slot.
    assert_eq!(call.name_text(), "x_ _");
}

#[test]
fn half_parentheses_match_full_parentheses() {
    for (source, explicit) in [
        ("a + b₎ + c₎ + d", "((a + b) + c) + d"),
        (
            "IF p THEN x ELSE ⁽IF q THEN y ELSE ⁽z",
            "IF p THEN x ELSE (IF q THEN y ELSE z)",
        ),
        ("A -> ⁽B -> ⁽C -> D", "A -> (B -> (C -> D))"),
        ("A -> B₎ -> ⁽C -> D", "(A -> B) -> (C -> D)"),
        (
            "new revision = ⁽revision + x₎ + 1",
            "new revision = ((revision + x) + 1)",
        ),
        ("1 :: ⁽2 :: ⁽3 :: nil", "1 :: (2 :: (3 :: nil))"),
        (
            "xs |> map f₎ |> filter p₎ |> sum",
            "((xs |> map f) |> filter p) |> sum",
        ),
    ] {
        assert_eq!(tree(source), tree(explicit), "{source}");
    }
}

#[test]
fn a_node_written_as_a_group_of_its_own_is_marked_alike_however_it_is_grouped() {
    // `(x)`, `x₎` and `⁽x` make the same call tree, so each marks `x`.
    // `₎` and `⁽` need a run on both sides, so only `( )` makes a whole
    // element a group.
    let grouped = |source: &str| match &nodes(source)[..] {
        [node] => match &node.kind {
            NodeKind::Braces(elements) => elements.iter().map(|e| e.grouped).collect::<Vec<_>>(),
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    };
    assert_eq!(grouped("{ (never retry), runs x }"), [true, false]);
    assert_eq!(grouped("{ never retry, (runs x) }"), [false, true]);
    assert_eq!(grouped("{ runs ⁽x y }"), [false]);
    // `(a, b)` is a parenthesis of its own, not a group.
    assert_eq!(grouped("{ (a, b) }"), [false]);
}

#[test]
fn left_and_right_groups_mark_what_they_group() {
    let arguments = |source: &str| match &nodes(source)[..] {
        [node] => match &node.kind {
            NodeKind::Call(call) => call.arguments.iter().map(|a| a.grouped).collect::<Vec<_>>(),
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    };
    assert_eq!(arguments("f ⁽x y"), arguments("f (x y)"));
    assert_eq!(arguments("x y₎ f"), arguments("(x y) f"));
    assert_eq!(arguments("f (x y)"), [true]);
}
