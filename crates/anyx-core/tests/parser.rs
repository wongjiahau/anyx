use anyx_core::parser::{Declaration, Expression, SignatureResult, parse_document};

#[test]
fn parses_core_declarations() {
    let source = "
DATA Natural : Type WITH [zero : Natural, successor of (number : Natural) : Natural],
predecessor of (number : Natural) : Natural = (MATCH number WITH [WHEN zero THEN zero, WHEN successor of (previous) THEN previous]),
successor function : ((number : Natural) -> Natural) = (successor of _),
";
    let parsed = parse_document(source);
    assert!(
        parsed.syntax_errors.is_empty(),
        "{:?}",
        parsed.syntax_errors
    );
    let document = parsed.document.unwrap();
    let [
        Declaration::Data(natural),
        Declaration::Definition(predecessor),
        Declaration::Definition(successor_function),
    ] = document.declaration.as_slice()
    else {
        panic!("expected Natural and two function declarations");
    };
    assert_eq!(natural.constructors.value.len(), 2);
    assert!(
        matches!(&predecessor.equation().body, Expression::Match { cases, .. } if cases.value.len() == 2)
    );
    assert!(matches!(
        successor_function.equation().result,
        SignatureResult::Expression(Expression::FunctionType { .. })
    ));
    assert!(
        matches!(&successor_function.equation().body, Expression::Call { arguments, .. }
        if matches!(arguments.as_slice(), [Expression::Hole(_)]))
    );
}

#[test]
fn a_function_without_a_body_is_served() {
    let source = "DATA Natural : Type WITH [],\nSERVER served number : Natural";
    let parsed = parse_document(source);
    assert!(
        parsed.syntax_errors.is_empty(),
        "{:?}",
        parsed.syntax_errors
    );
    let document = parsed.document.unwrap();
    assert!(matches!(
        document.declaration.as_slice(),
        [_, anyx_core::parser::Declaration::ServedDefinition(_)]
    ));
}

#[test]
fn parses_integer_and_text_literals() {
    for (literal, expected) in [("12", "12"), ("-3", "-3")] {
        let source = format!("example : Integer = {literal}");
        let document = parse_document(&source).document.unwrap();
        let [Declaration::Definition(example)] = document.declaration.as_slice() else {
            panic!("expected one function");
        };
        assert!(
            matches!(&example.equation().body, Expression::Number(number) if number.value == expected)
        );
    }
    let document = parse_document("example : Text = \"src\"").document.unwrap();
    let [Declaration::Definition(example)] = document.declaration.as_slice() else {
        panic!("expected one function");
    };
    assert!(
        matches!(&example.equation().body, Expression::Text(text) if text.value.value == "src")
    );

    let source = "example : Natural = 1.5";
    let parsed = parse_document(source);
    assert!(parsed.syntax_errors.is_empty());
    let rendered = parsed.document.unwrap_err().render(source, "sample.anyx");
    assert!(rendered.starts_with("sample.anyx:1:21:"), "{rendered}");
}

#[test]
fn requires_a_colon_between_the_binder_and_its_type() {
    for parameter in ["(number ⁽Natural)", "(number + Natural)"] {
        let source = format!("identity of {parameter} : Natural = number");
        let parsed = parse_document(&source);
        assert!(parsed.syntax_errors.is_empty());
        // It parses as a slot written as its type alone, which only a
        // record field of one slot may be.
        let document = parsed.document.expect(&source);
        let error = anyx_core::lowering::lower_document(&document).unwrap_err();
        assert!(
            error.message.contains("may leave out its binder"),
            "{source}: {}",
            error.message
        );
    }
}

#[test]
fn a_definition_needs_no_keyword() {
    let source = "
# Three.
three : Natural = 3,
# The first.
((a : Natural) && (b : Natural)) : Natural = a,
PUBLIC Range : Type = ⁽RECORD { between (low : Natural) and (high : Natural) },
";
    let document = parse_document(source).document.unwrap();
    let definitions: Vec<_> = document
        .declaration
        .iter()
        .map(|declaration| match declaration {
            Declaration::Definition(definition) => definition,
            _ => panic!("expected only definitions"),
        })
        .collect();
    let docs: Vec<_> = definitions
        .iter()
        .map(|definition| definition.doc().map(|doc| doc.value.value.trim()))
        .collect();
    assert_eq!(docs, [Some("Three."), Some("The first."), None]);
    assert!(definitions[2].is_public() && !definitions[0].is_public());
    let fields = definitions[2].equation().record_fields().unwrap();
    assert_eq!(fields.value.len(), 1);
    let files = anyx_core::files::single("main.anyx", source).unwrap();
    files
        .check()
        .unwrap_or_else(|error| panic!("{}", error.message));
}

#[test]
fn a_definition_whose_keyword_is_not_grouped_says_so() {
    let error = anyx_core::files::single("main.anyx", "three : Natural = MATCH 3 WITH []")
        .err()
        .unwrap();
    assert!(
        error
            .message
            .contains("a definition, `name : Type = value`")
            && error.message.contains("= ⁽MATCH"),
        "{}",
        error.message
    );
}
