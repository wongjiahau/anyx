//! `ONCE` and `ERASED`: how often what runs uses each parameter.

use anyx_core::files;

fn problem(source: &str) -> Option<String> {
    files::single("main.anyx", source)
        .and_then(|files| files.check())
        .err()
        .map(|error| error.message)
}

#[track_caller]
fn accepts(source: &str) {
    assert_eq!(problem(source), None, "{source}");
}

#[track_caller]
fn rejects(source: &str, expected: &str) {
    let message = problem(source).unwrap_or_else(|| panic!("accepted:\n{source}"));
    assert!(message.contains(expected), "{message}\n{source}");
}

/// A file handle, which closing uses up.
const FILE: &str = "
DATA File WITH [file],
DATA Closed WITH [closed],
SERVER close (ONCE file : File) : Closed,
SERVER write to (ONCE file : File) : File,
DATA Two files WITH [(ONCE left : File) beside (ONCE right : File)],
SERVER close both (ONCE files : Two files) : Closed,
SERVER peek at (file : File) : Closed,
";

#[track_caller]
fn accepts_file(source: &str) {
    accepts(&format!("{FILE}{source}"));
}

#[track_caller]
fn rejects_file(source: &str, expected: &str) {
    rejects(&format!("{FILE}{source}"), expected);
}

#[test]
fn a_once_parameter_is_used_exactly_once() {
    accepts_file("f (ONCE handle : File) : Closed = close (write to (handle)),");
    rejects_file("f (ONCE handle : File) : Closed = closed,", "never used");
    rejects_file(
        "f (ONCE handle : File) : Two files = (handle) beside (handle),",
        "used more than once",
    );
}

#[test]
fn a_once_value_is_not_given_where_it_may_be_reused() {
    rejects_file(
        "f (ONCE handle : File) : Closed = peek at (handle),",
        "used more than once",
    );
    // An unmarked constructor field may be read any number of times.
    rejects_file(
        "DATA Box WITH [box (file : File)],
         f (ONCE handle : File) : Box = box (handle),",
        "used more than once",
    );
    rejects_file(
        "f (ONCE handle : File) : List of (File) = [handle],",
        "used more than once",
    );
    rejects_file(
        "Kept : Type = ⁽RECORD {file (File)},
         f (ONCE handle : File) : Kept = {file (handle)},",
        "used more than once",
    );
}

#[test]
fn every_case_uses_a_once_value() {
    accepts_file(
        "f (flag : Boolean) (ONCE handle : File) : Closed = ⁽MATCH flag WITH [
           WHEN true THEN close (handle),
           WHEN false THEN close (write to (handle)),
         ],",
    );
    rejects_file(
        "f (flag : Boolean) (ONCE handle : File) : Closed = ⁽MATCH flag WITH [
           WHEN true THEN close (handle),
           WHEN false THEN closed,
         ],",
        "only in some cases",
    );
}

#[test]
fn taking_a_once_value_apart_gives_once_parts() {
    accepts_file(
        "f (ONCE files : Two files) : Two files = ⁽MATCH files WITH [
           WHEN (left) beside (right) THEN (right) beside (left),
         ],",
    );
    rejects_file(
        "f (ONCE files : Two files) : Closed = ⁽MATCH files WITH [
           WHEN (left) beside (right) THEN close (left),
         ],",
        "never used",
    );
    // What `LET` binds is as linear as what it is made from.
    accepts_file(
        "f (ONCE handle : File) : Closed = ⁽LET next BE (write to (handle)) IN close (next),",
    );
    rejects_file(
        "f (ONCE handle : File) : Two files =
           ⁽LET next BE (write to (handle)) IN (next) beside (next),",
        "used more than once",
    );
}

#[test]
fn a_function_type_says_how_often_it_uses_its_parameter() {
    accepts_file(
        "f (use : ((ONCE it : File) -> Closed)) (ONCE handle : File) : Closed = use (handle),
         g (ONCE handle : File) : Closed = f (LAMBDA it = close (it)) (handle),",
    );
    rejects_file(
        "f (use : ((it : File) -> Closed)) (ONCE handle : File) : Closed = use (handle),",
        "used more than once",
    );
    rejects_file(
        "f (use : ((ONCE it : File) -> Closed)) : Closed = closed,
         g : Closed = f (LAMBDA it = closed),",
        "never used",
    );
    // A function that may be called again can't hold a `ONCE` value.
    rejects_file(
        "f (use : ((n : Natural) -> Closed)) : Closed = use (0),
         g (ONCE handle : File) : Closed = f (LAMBDA n = close (handle)),",
        "used more than once",
    );
    accepts_file(
        "f (ONCE use : ((n : Natural) -> Closed)) : Closed = use (0),
         g (ONCE handle : File) : Closed = f (LAMBDA n = close (handle)),",
    );
    // The two function types are different types.
    rejects_file(
        "f (use : ((ONCE it : File) -> Closed)) : Closed = closed,
         g (use : ((it : File) -> Closed)) : Closed = f (use),",
        "type",
    );
}

/// Numbers with their count in the type, which a cell keeps erased.
const VECTOR: &str = "
DATA Vector of length (n : Natural) : Type WITH [
  empty : Vector of length 0,
  (first : Natural) before (ERASED n : Natural) in (rest : Vector of length (n))
    : Vector of length (successor of (n)),
],
";

#[test]
fn an_erased_parameter_is_only_for_types() {
    accepts("same (ERASED n : Natural) : Type = ⁽RECORD {at (index : Natural)},");
    accepts("f (ERASED n : Natural) (m : Natural) : Natural = m,");
    rejects("f (ERASED n : Natural) : Natural = n,", "used by what runs");
    rejects(
        "f (ERASED n : Natural) : Natural = ⁽MATCH n WITH [
           WHEN zero THEN 0,
           WHEN successor of (m) THEN 1,
         ],",
        "used by what runs",
    );
    // It may be given to another erased parameter.
    accepts(
        "f (ERASED n : Natural) : Natural = 0,
         g (ERASED n : Natural) : Natural = f (n),",
    );
}

#[test]
fn an_implicit_parameter_can_be_erased() {
    let vector = |source: &str| format!("{VECTOR}{source}");
    accepts(&vector(
        "f (it : Vector of length ((| ERASED n : Natural |))) : Natural = 0,",
    ));
    rejects(
        &vector("f (it : Vector of length ((| ERASED n : Natural |))) : Natural = n,"),
        "used by what runs",
    );
    // What a call works out for an unmarked implicit parameter does run.
    rejects(
        &vector(
            "length of (it : Vector of length ((| n : Natural |))) : Natural = n,
             f (ERASED n : Natural) (it : Vector of length (n)) : Natural
               = length of (it),",
        ),
        "used by what runs",
    );
}

#[test]
fn types_do_not_count_as_use() {
    accepts(
        "DATA (left : Natural) equals (right : Natural) : Type WITH [
           same (ERASED n : Natural) : (n) equals (n),
         ],
         f (ONCE n : Natural) (proof : (n) equals (n)) : Natural = n,",
    );
    accepts("identity (ERASED item : Type) (value : item) : item = value,");
    // A type is never run, so an `ERASED` one can be given anywhere.
    accepts(
        "wrap (ERASED item : Type) (value : item) : Optional (item)
           = something of (item) is (value),",
    );
}

#[test]
fn a_record_field_has_no_quantity() {
    rejects(
        "Kept : Type = ⁽RECORD {file (ONCE file : Text)},",
        "can't be marked",
    );
}
