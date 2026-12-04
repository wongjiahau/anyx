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
DATA (access AS Access) Credential WITH [
  anonymous AS (public) Credential,
  bearer token (token AS Text) AS (authenticated) Credential,
],
DATA (access AS Access) Endpoint returning (response AS Type) WITH [
  sign in AS (public) Endpoint returning (Text),
  list files AS (authenticated) Endpoint returning (List of (Text)),
],
SERVER FUNCTION handle (endpoint AS (| access AS Access |) Endpoint returning (| response AS Type |))
  AS Optional (response),
FUNCTION serve (endpoint AS (| access AS Access |) Endpoint returning (| response AS Type |))
  with (credential AS (access) Credential) AS Optional (response) IS handle (endpoint),
";

#[test]
fn a_call_leaves_out_what_its_arguments_types_say() {
    check(&format!(
        "{ENDPOINTS}
         FUNCTION a AS Optional (Text) IS serve (sign in) with (anonymous),
         FUNCTION b AS Optional (List of (Text)) IS serve (list files) with (bearer token \"t\"),"
    ))
    .unwrap();
}

#[test]
fn what_an_implicit_is_worked_out_as_types_the_rest_of_the_call() {
    // `list files` is `authenticated`, so `anonymous` doesn't fit.
    let error = check(&format!(
        "{ENDPOINTS}
         FUNCTION b AS Optional (List of (Text)) IS serve (list files) with (anonymous),"
    ))
    .unwrap_err();
    assert!(
        error.ends_with(
            "`anonymous` is `(public) Credential`, where `(authenticated) Credential` is expected"
        ),
        "{error}"
    );
}

#[test]
fn an_implicit_goes_only_in_a_slot_of_a_data_type() {
    let error = check("FUNCTION f (x AS (| a AS Type |)) AS Type IS Type,").unwrap_err();
    assert!(
        error.contains("goes only in a slot of a data type"),
        "{error}"
    );
    let error = check("FUNCTION f AS Type IS List of ((| a AS Type |)),").unwrap_err();
    assert!(
        error.contains("goes only in a slot of a data type"),
        "{error}"
    );
}

#[test]
fn an_argument_with_no_type_of_its_own_is_ascribed() {
    check(
        "FUNCTION count (items AS List of ((| item AS Type |))) AS Natural IS 0,
         FUNCTION n AS Natural IS count ([] AS List of (Text)),",
    )
    .unwrap();
    let error = check(
        "FUNCTION count (items AS List of ((| item AS Type |))) AS Natural IS 0,
         FUNCTION n AS Natural IS count [],",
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
         DATA (access AS Access) Caller WITH [
           nobody AS (public) Caller,
           signed in AS (authenticated) Caller,
         ],
         SERVER FUNCTION answer (endpoint AS (| access AS Access |) Endpoint returning (| response AS Type |))
           as (caller AS (access) Caller) AS Optional (response),
         FUNCTION route (endpoint AS (| access AS Access |) Endpoint returning (| response AS Type |))
           with (credential AS (access) Credential) AS Optional (response) IS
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
DATA (a AS List of (Natural)) equals (b AS List of (Natural)) AS Type WITH [
  same (numbers AS List of (Natural)) AS (numbers) equals (numbers),
],
DATA Kept from (input AS List of (Natural)) AS Type WITH [
  kept (rest AS List of (Natural))
    because (proof AS (rest) equals ((| input AS List of (Natural) |))) AS Kept from (input),
],
FUNCTION rebuilt (kept AS Kept from ((| input AS List of (Natural) |))) AS Kept from (input) IS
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

#[test]
fn overloads_with_implicits_in_the_same_places_leave_them_out() {
    // Two types share `_ leaving _ because _`; the type expected picks one.
    let source = "
DATA (a AS List of (Natural)) equals (b AS List of (Natural)) AS Type WITH [
  same (numbers AS List of (Natural)) AS (numbers) equals (numbers),
],
DATA Number read from (input AS List of (Natural)) AS Type WITH [
  (value AS Natural) leaving (rest AS List of (Natural))
    because (kept AS (rest) equals ((| input AS List of (Natural) |))) AS Number read from (input),
],
DATA Flag read from (input AS List of (Natural)) AS Type WITH [
  (value AS Boolean) leaving (rest AS List of (Natural))
    because (kept AS (rest) equals ((| input AS List of (Natural) |))) AS Flag read from (input),
],
FUNCTION more (read AS Number read from ((| input AS List of (Natural) |))) AS Number read from (input) IS
  ⁽MATCH read WITH [
    WHEN (value) leaving (rest) because (kept) THEN (successor of (value)) leaving (rest) because (kept),
  ],
FUNCTION flag (numbers AS List of (Natural)) AS Flag read from (numbers) IS
  (true) leaving (numbers) because (same (numbers)),
";
    check(source).unwrap();
    // `pair _ _`'s implicit comes first in one type, second in the other.
    let different = "
DATA Left WITH [pair (items AS List of ((| item AS Type |))) (n AS Natural)],
DATA Right WITH [pair (n AS Natural) (items AS List of ((| item AS Type |)))],
FUNCTION f AS Right IS pair 1 (empty list of (Natural)),
";
    let error = check(different).unwrap_err();
    assert!(error.contains("in different places"), "{error}");
}
