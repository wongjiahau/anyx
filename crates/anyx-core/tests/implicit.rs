//! Implicit parameters, `(| name: Type |)`: a call doesn't write them; the
//! checker works them out from a later argument's type.

use anyx_core::files;

fn check(source: &str) -> Result<(), String> {
    files::single("main.anyx", source)
        .and_then(|files| files.check().map(|_| ()))
        .map_err(|error| error.message)
}

const ENDPOINTS: &str = "
DATA Access WITH [public, authenticated],
DATA (access: Access) Credential WITH [
  anonymous : (public) Credential,
  bearer token (token: Text) : (authenticated) Credential,
],
DATA (access: Access) Endpoint returning (response: Type) WITH [
  sign in : (public) Endpoint returning (Text),
  list files : (authenticated) Endpoint returning (List of (Text)),
],
SERVER FUNCTION handle (endpoint: (| access: Access |) Endpoint returning (| response: Type |))
  : Optional (response),
FUNCTION serve (endpoint: (| access: Access |) Endpoint returning (| response: Type |))
  with (credential: (access) Credential) : Optional (response) IS handle (endpoint),
";

#[test]
fn a_call_leaves_out_what_its_arguments_types_say() {
    check(&format!(
        "{ENDPOINTS}
         FUNCTION a : Optional (Text) IS serve (sign in) with (anonymous),
         FUNCTION b : Optional (List of (Text)) IS serve (list files) with (bearer token \"t\"),"
    ))
    .unwrap();
}

#[test]
fn what_an_implicit_is_worked_out_as_types_the_rest_of_the_call() {
    // `list files` is `authenticated`, so `anonymous` doesn't fit.
    let error = check(&format!(
        "{ENDPOINTS}
         FUNCTION b : Optional (List of (Text)) IS serve (list files) with (anonymous),"
    ))
    .unwrap_err();
    assert!(error.contains("does not have the expected type"), "{error}");
}

#[test]
fn an_implicit_goes_only_in_a_slot_of_a_data_type() {
    let error = check("FUNCTION f (x: (| a: Type |)) : Type IS Type,").unwrap_err();
    assert!(
        error.contains("goes only in a slot of a data type"),
        "{error}"
    );
    let error = check("FUNCTION f : Type IS List of ((| a: Type |)),").unwrap_err();
    assert!(
        error.contains("goes only in a slot of a data type"),
        "{error}"
    );
}

#[test]
fn an_argument_with_no_type_of_its_own_is_ascribed() {
    check(
        "FUNCTION count (items: List of ((| item: Type |))) : Natural IS 0,
         FUNCTION n : Natural IS count ([] : List of (Text)),",
    )
    .unwrap();
    let error = check(
        "FUNCTION count (items: List of ((| item: Type |))) : Natural IS 0,
         FUNCTION n : Natural IS count [],",
    )
    .unwrap_err();
    assert!(
        error.contains("implicit arguments can't be worked out"),
        "{error}"
    );
}

#[test]
fn an_implicit_is_worked_out_inside_a_match_branch() {
    // In the `anonymous` branch, `access` is `public`: the implicit worked
    // out from `endpoint` must be read in the branch's scope.
    check(&format!(
        "{ENDPOINTS}
         DATA (access: Access) Caller WITH [
           nobody : (public) Caller,
           signed in : (authenticated) Caller,
         ],
         SERVER FUNCTION answer (endpoint: (| access: Access |) Endpoint returning (| response: Type |))
           as (caller: (access) Caller) : Optional (response),
         FUNCTION route (endpoint: (| access: Access |) Endpoint returning (| response: Type |))
           with (credential: (access) Credential) : Optional (response) IS
           ⁽MATCH credential WITH [
             WHEN anonymous THEN answer (endpoint) as (nobody),
             WHEN bearer token (token) THEN answer (endpoint) as (signed in),
           ],"
    ))
    .unwrap();
}

#[test]
fn a_pattern_leaves_out_implicit_parameters_and_refines_their_types() {
    // `because (proof)` binds the proof; the implicit `input` isn't written.
    // Matching `rest` then refines the proof's type.
    let source = "
DATA (a: List of (Natural)) equals (b: List of (Natural)) : Type WITH [
  same (numbers: List of (Natural)) : (numbers) equals (numbers),
],
DATA Kept from (input: List of (Natural)) : Type WITH [
  kept (rest: List of (Natural))
    because (proof: (rest) equals ((| input: List of (Natural) |))) : Kept from (input),
],
FUNCTION rebuilt (kept: Kept from ((| input: List of (Natural) |))) : Kept from (input) IS
  ⁽MATCH kept WITH [
    WHEN kept (rest) because (proof) THEN ⁽MATCH rest WITH [
      WHEN empty list of (item) THEN kept (empty list of (Natural)) because (proof),
      WHEN list of (item) starting (first) then (more) THEN
        kept (list of (Natural) starting (first) then (more)) because (proof),
    ],
  ],
";
    check(source).unwrap();
    let wrong = source.replace(
        "kept (list of (Natural) starting (first) then (more)) because (proof)",
        "kept (more) because (proof)",
    );
    assert!(check(&wrong).is_err());
}
