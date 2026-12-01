use anyx_core::parser::{Declaration, Expression, SignatureResult, parse_document};

#[test]
fn parses_core_declarations() {
    let source = "
DATA Natural AS Type WITH [zero AS Natural, successor of (number AS Natural) AS Natural],
FUNCTION predecessor of (number AS Natural) AS Natural IS (MATCH number WITH [WHEN zero THEN zero, WHEN successor of (previous) THEN previous]),
FUNCTION successor function AS ((number AS Natural) TO Natural) IS (successor of _),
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
        Declaration::Function(predecessor),
        Declaration::Function(successor_function),
    ] = document.declaration.as_slice()
    else {
        panic!("expected Natural and two function declarations");
    };
    assert_eq!(natural.constructors.value.len(), 2);
    assert!(matches!(&predecessor.body, Expression::Match { cases, .. } if cases.value.len() == 2));
    assert!(matches!(
        successor_function.result,
        SignatureResult::Expression(Expression::FunctionType { .. })
    ));
    assert!(
        matches!(&successor_function.body, Expression::Call { arguments, .. }
        if matches!(arguments.as_slice(), [Expression::Hole(_)]))
    );
}

#[test]
fn a_function_without_a_body_is_served() {
    let source = "DATA Natural AS Type WITH [],\nSERVER FUNCTION served number AS Natural";
    let parsed = parse_document(source);
    assert!(
        parsed.syntax_errors.is_empty(),
        "{:?}",
        parsed.syntax_errors
    );
    let document = parsed.document.unwrap();
    assert!(matches!(
        document.declaration.as_slice(),
        [_, anyx_core::parser::Declaration::ServedFunction(_)]
    ));
}

#[test]
fn parses_integer_and_text_literals() {
    for (literal, expected) in [("12", "12"), ("-3", "-3")] {
        let source = format!("FUNCTION example AS Integer IS {literal}");
        let document = parse_document(&source).document.unwrap();
        let [Declaration::Function(example)] = document.declaration.as_slice() else {
            panic!("expected one function");
        };
        assert!(matches!(&example.body, Expression::Number(number) if number.value == expected));
    }
    let document = parse_document("FUNCTION example AS Text IS \"src\"")
        .document
        .unwrap();
    let [Declaration::Function(example)] = document.declaration.as_slice() else {
        panic!("expected one function");
    };
    assert!(matches!(&example.body, Expression::Text(text) if text.value.value == "src"));

    let source = "FUNCTION example AS Natural IS 1.5";
    let parsed = parse_document(source);
    assert!(parsed.syntax_errors.is_empty());
    let rendered = parsed.document.unwrap_err().render(source, "sample.anyx");
    assert!(rendered.starts_with("sample.anyx:1:32:"), "{rendered}");
}

#[test]
fn requires_as_between_the_binder_and_its_type() {
    for parameter in ["(number ⁽Natural)", "(number + Natural)"] {
        let source = format!("FUNCTION identity of {parameter} AS Natural IS number");
        let parsed = parse_document(&source);
        assert!(parsed.syntax_errors.is_empty());
        assert!(parsed.document.is_err(), "{source}");
    }
}
