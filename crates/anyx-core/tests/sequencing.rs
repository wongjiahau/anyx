use anyx_core::{
    files,
    kernel::{Declaration, Term},
};

const RESULT: &str = "
DATA Result of (item AS Type) WITH [
  success of (item AS Type) with (value AS item) AS Result of (item),
  failure of (item AS Type) because (reason AS Text) AS Result of (item),
],
FUNCTION continue (action AS Result of (| item AS Type |))
  on success with (next AS ⁽(value AS item) TO Result of (Natural))
  AS Result of (Natural) IS ⁽MATCH action WITH [
    WHEN success of (item) with (value) THEN next (value),
    WHEN failure of (item) because (reason) THEN failure of (Natural) because (reason),
  ],
FUNCTION continue on success
  AS ((action AS Result of (Natural)) TO
      ⁽(next AS ⁽(value AS Natural) TO Result of (Natural)) TO Result of (Natural))
  IS ⁽LAMBDA action IS ⁽LAMBDA next IS continue (action) on success with (next),
";

fn check(source: &str) -> Result<files::Checked, String> {
    files::single("main.anyx", source)
        .and_then(|files| files.check())
        .map_err(|error| error.message)
}

fn body(checked: &files::Checked, name: &str) -> Term {
    let declaration = checked
        .document
        .declarations
        .iter()
        .find_map(|declaration| match declaration {
            Declaration::Function { signature, body } if signature.name == name => Some(body),
            _ => None,
        })
        .unwrap();
    checked.checker.normalize(declaration).unwrap()
}

#[test]
fn a_named_lambda_captures_outer_bindings_and_can_call_a_local() {
    let checked = check(
        "FUNCTION choose (first AS Natural) AS ((other AS Natural) TO Natural)
           IS ⁽LAMBDA other IS first,
         FUNCTION use (get value AS ⁽(n AS Natural) TO Natural) AS Natural IS get value 0,
         FUNCTION answer AS Natural IS use (choose 7),",
    )
    .unwrap();
    assert_eq!(body(&checked, "answer"), Term::Natural(7));
}

#[test]
fn a_named_lambda_uses_the_existing_type_and_termination_checks() {
    assert!(
        check("FUNCTION wrong AS Natural IS ⁽LAMBDA n IS n,")
            .err()
            .unwrap()
            .contains("expected a function type")
    );
    let error = check(
        "FUNCTION looping (n AS Natural) AS ((other AS Natural) TO Natural)
               IS ⁽LAMBDA other IS use (looping (n)),
             FUNCTION use (f AS ⁽(n AS Natural) TO Natural) AS Natural IS f 0,",
    )
    .err()
    .unwrap();
    assert!(
        error.contains("cannot establish structural termination"),
        "{error}"
    );
}

#[test]
fn nested_gets_are_ordinary_bind_calls_with_fresh_continuations() {
    let checked = check(&format!(
        "{RESULT}
         FUNCTION load (works AS Boolean) AS Result of (Text) IS ⁽IF works
           THEN (success of (Text) with \"4\") ELSE (failure of (Text) because \"load\"),
         FUNCTION parse revision (text AS Text) for (works AS Boolean) AS Result of (Natural)
           IS ⁽IF works THEN (success of (Natural) with 4) ELSE (failure of (Natural) because \"parse\"),
         FUNCTION revision (loads AS Boolean) and (parses AS Boolean) AS Result of (Natural)
           IS ⁽USING (continue _ on success with _) IN ⁽success of (Natural) with
             ⁽successor of ⁽GET ⁽parse revision (GET ⁽load (loads)) for (parses),
         FUNCTION explicit revision (loads AS Boolean) and (parses AS Boolean) AS Result of (Natural)
           IS continue (load (loads)) on success with ⁽LAMBDA text IS
             ⁽continue (parse revision (text) for (parses)) on success with ⁽LAMBDA number IS
               ⁽success of (Natural) with ⁽successor of (number),
         FUNCTION written AS Result of (Natural) IS revision (true) and (true),
         FUNCTION explicit AS Result of (Natural) IS explicit revision (true) and (true),
         FUNCTION first failure AS Result of (Natural) IS revision (false) and (false),
         FUNCTION second failure AS Result of (Natural) IS revision (true) and (false),
         FUNCTION load error AS Result of (Natural) IS failure of (Natural) because \"load\",
         FUNCTION parse error AS Result of (Natural) IS failure of (Natural) because \"parse\","
    ))
    .unwrap();
    assert_eq!(body(&checked, "written"), body(&checked, "explicit"));
    assert_eq!(
        body(&checked, "first failure"),
        body(&checked, "load error")
    );
    assert_eq!(
        body(&checked, "second failure"),
        body(&checked, "parse error")
    );
}

#[test]
fn a_bind_value_sequences_sibling_gets_left_to_right() {
    let checked = check(&format!(
        "{RESULT}
         FUNCTION combine (a AS Natural) with (b AS Natural) AS Result of (Natural)
           IS success of (Natural) with (a),
         FUNCTION written AS Result of (Natural) IS ⁽USING (continue on success) IN
           ⁽combine (GET ⁽failure of (Natural) because \"left\") with
                    (GET ⁽failure of (Natural) because \"right\"),
         FUNCTION expected AS Result of (Natural) IS failure of (Natural) because \"left\","
    ))
    .unwrap();
    assert_eq!(body(&checked, "written"), body(&checked, "expected"));
}

#[test]
fn get_requires_a_scope_in_the_current_body() {
    for body in [
        "GET (success of (Natural) with 1)",
        "USING (continue on success) IN ⁽IF true THEN (GET ⁽success of (Natural) with 1) ELSE 0",
        "USING (continue on success) IN ⁽LAMBDA n IS ⁽GET ⁽success of (Natural) with (n)",
        "USING (continue on success) IN ⁽LET n BE 1 IN ⁽GET ⁽success of (Natural) with (n)",
        "USING (continue on success) IN ⁽success of _ with (GET ⁽success of (Natural) with 1)",
    ] {
        let error = check(&format!("{RESULT} FUNCTION wrong AS Natural IS ⁽{body},"))
            .err()
            .unwrap();
        assert!(error.contains("`GET` needs a `USING ... IN`"), "{error}");
    }
}

#[test]
fn a_branch_can_delimit_its_own_get() {
    let checked = check(&format!(
        "{RESULT}
         FUNCTION written AS Result of (Natural)
           IS ⁽USING (continue on success) IN
             ⁽success of (Natural) with ⁽GET ⁽IF true
               THEN (success of (Natural) with 1)
               ELSE ⁽USING (continue on success) IN ⁽success of (Natural) with
                 ⁽GET ⁽failure of (Natural) because \"not selected\",
         FUNCTION expected AS Result of (Natural) IS success of (Natural) with 1,"
    ))
    .unwrap();
    assert_eq!(body(&checked, "written"), body(&checked, "expected"));
}

#[test]
fn a_lambda_cannot_introduce_an_implicit_declaration_parameter() {
    let error = check(
        "DATA Indexed by (family AS ⁽(n AS Natural) TO Type) WITH [],
         FUNCTION wrong (value AS Indexed by
              (LAMBDA n IS Optional (| item AS Type |))) AS Natural IS 0,",
    )
    .err()
    .unwrap();
    assert!(
        error.contains("goes only in a slot of a data type"),
        "{error}"
    );
}
