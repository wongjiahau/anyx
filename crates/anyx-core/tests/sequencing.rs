use anyx_core::{
    files,
    kernel::{Declaration, Term},
};

const RESULT: &str = "
DATA Result of (item : Type) WITH [
  success of (item : Type) with (value : item) : Result of (item),
  failure of (item : Type) because (reason : Text) : Result of (item),
],
FUNCTION continue (action : Result of (| item : Type |))
  on success with (next : ⁽(value : item) -> Result of (Natural))
  : Result of (Natural) = ⁽MATCH action WITH [
    WHEN success of (item) with (value) THEN next (value),
    WHEN failure of (item) because (reason) THEN failure of (Natural) because (reason),
  ],
FUNCTION continue on success
  : ((action : Result of (Natural)) ->
      ⁽(next : ⁽(value : Natural) -> Result of (Natural)) -> Result of (Natural))
  = ⁽LAMBDA action = ⁽LAMBDA next = continue (action) on success with (next),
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
        "FUNCTION choose (first : Natural) : ((other : Natural) -> Natural)
           = ⁽LAMBDA other = first,
         FUNCTION use (get value : ⁽(n : Natural) -> Natural) : Natural = get value 0,
         FUNCTION answer : Natural = use (choose 7),",
    )
    .unwrap();
    assert_eq!(body(&checked, "answer"), Term::Natural(7));
}

#[test]
fn a_named_lambda_uses_the_existing_type_and_termination_checks() {
    assert!(
        check("FUNCTION wrong : Natural = ⁽LAMBDA n = n,")
            .err()
            .unwrap()
            .contains("expected a function type")
    );
    let error = check(
        "FUNCTION looping (n : Natural) : ((other : Natural) -> Natural)
               = ⁽LAMBDA other = use (looping (n)),
             FUNCTION use (f : ⁽(n : Natural) -> Natural) : Natural = f 0,",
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
         FUNCTION load (works : Boolean) : Result of (Text) = ⁽IF works
           THEN (success of (Text) with \"4\") ELSE (failure of (Text) because \"load\"),
         FUNCTION parse revision (text : Text) for (works : Boolean) : Result of (Natural)
           = ⁽IF works THEN (success of (Natural) with 4) ELSE (failure of (Natural) because \"parse\"),
         FUNCTION revision (loads : Boolean) and (parses : Boolean) : Result of (Natural)
           = ⁽USING (continue _ on success with _) IN ⁽success of (Natural) with
             ⁽successor of ⁽GET ⁽parse revision (GET ⁽load (loads)) for (parses),
         FUNCTION explicit revision (loads : Boolean) and (parses : Boolean) : Result of (Natural)
           = continue (load (loads)) on success with ⁽LAMBDA text =
             ⁽continue (parse revision (text) for (parses)) on success with ⁽LAMBDA number =
               ⁽success of (Natural) with ⁽successor of (number),
         FUNCTION written : Result of (Natural) = revision (true) and (true),
         FUNCTION explicit : Result of (Natural) = explicit revision (true) and (true),
         FUNCTION first failure : Result of (Natural) = revision (false) and (false),
         FUNCTION second failure : Result of (Natural) = revision (true) and (false),
         FUNCTION load error : Result of (Natural) = failure of (Natural) because \"load\",
         FUNCTION parse error : Result of (Natural) = failure of (Natural) because \"parse\","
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
         FUNCTION combine (a : Natural) with (b : Natural) : Result of (Natural)
           = success of (Natural) with (a),
         FUNCTION written : Result of (Natural) = ⁽USING (continue on success) IN
           ⁽combine (GET ⁽failure of (Natural) because \"left\") with
                    (GET ⁽failure of (Natural) because \"right\"),
         FUNCTION expected : Result of (Natural) = failure of (Natural) because \"left\","
    ))
    .unwrap();
    assert_eq!(body(&checked, "written"), body(&checked, "expected"));
}

#[test]
fn get_requires_a_scope_in_the_current_body() {
    for body in [
        "GET (success of (Natural) with 1)",
        "USING (continue on success) IN ⁽IF true THEN (GET ⁽success of (Natural) with 1) ELSE 0",
        "USING (continue on success) IN ⁽LAMBDA n = ⁽GET ⁽success of (Natural) with (n)",
        "USING (continue on success) IN ⁽LET n BE 1 IN ⁽GET ⁽success of (Natural) with (n)",
        "USING (continue on success) IN ⁽success of _ with (GET ⁽success of (Natural) with 1)",
    ] {
        let error = check(&format!("{RESULT} FUNCTION wrong : Natural = ⁽{body},"))
            .err()
            .unwrap();
        assert!(error.contains("`GET` needs a `USING ... IN`"), "{error}");
    }
}

#[test]
fn a_branch_can_delimit_its_own_get() {
    let checked = check(&format!(
        "{RESULT}
         FUNCTION written : Result of (Natural)
           = ⁽USING (continue on success) IN
             ⁽success of (Natural) with ⁽GET ⁽IF true
               THEN (success of (Natural) with 1)
               ELSE ⁽USING (continue on success) IN ⁽success of (Natural) with
                 ⁽GET ⁽failure of (Natural) because \"not selected\",
         FUNCTION expected : Result of (Natural) = success of (Natural) with 1,"
    ))
    .unwrap();
    assert_eq!(body(&checked, "written"), body(&checked, "expected"));
}

#[test]
fn a_lambda_cannot_introduce_an_implicit_declaration_parameter() {
    let error = check(
        "DATA Indexed by (family : ⁽(n : Natural) -> Type) WITH [],
         FUNCTION wrong (value : Indexed by
              (LAMBDA n = Optional (| item : Type |))) : Natural = 0,",
    )
    .err()
    .unwrap();
    assert!(
        error.contains("goes only in a slot of a data type"),
        "{error}"
    );
}
