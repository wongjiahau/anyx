use anyx_core::{
    kernel::{
        CheckingError, Declaration, DeclarationCheckingError, Document, FunctionCheckingError,
        Index, Term, TypeChecker,
    },
    lowering::lower_document,
    parser::parse_document,
};

#[test]
fn checks_a_hole_against_a_dependent_function_type() {
    let document = kernel_document(
        "FUNCTION choose (element AS Type) value (value AS element) AS element IS value,
         FUNCTION choose a natural AS ((value AS Natural) TO Natural)
           IS (choose (Natural) value _),",
    );
    let Declaration::Function { signature, body } = &document.declarations[1] else {
        panic!("expected a function declaration");
    };
    let checker = TypeChecker::default().check_document(&document).unwrap();

    assert_eq!(checker.check(body, &signature.result), Ok(()));
    assert_eq!(
        checker.synthesize(body),
        Err(CheckingError::FunctionNeedsExpectedType)
    );
}

#[test]
fn rejects_using_a_value_where_a_type_is_required() {
    let function_type = Term::FunctionType {
        parameter_type: Box::new(Term::Type),
        result: Box::new(Term::FunctionType {
            parameter_type: Box::new(Term::Local(Index(0))),
            result: Box::new(Term::Local(Index(0))),
        }),
    };
    assert_eq!(
        TypeChecker::default().synthesize(&function_type),
        Err(CheckingError::TypeMismatch)
    );
}

#[test]
fn rejects_mutual_recursion_without_descent() {
    let document = kernel_document(
        "FUNCTION first (element AS Type) value (value AS element) AS element
           IS (second (element) value (value)),
         FUNCTION second (element AS Type) value (value AS element) AS element
           IS (first (element) value (value)),",
    );
    assert!(matches!(
        TypeChecker::default().check_functions(&document),
        Err(DeclarationCheckingError::NonTerminatingFunctions(_))
    ));
}

#[test]
fn checks_forward_references_in_signatures() {
    let document = kernel_document(
        "FUNCTION identity (value AS element) AS element IS value,
         FUNCTION element AS Type IS Natural,",
    );
    assert!(TypeChecker::default().check_document(&document).is_ok());
}

#[test]
fn rejects_an_ill_formed_signature() {
    let document = kernel_document(
        "FUNCTION invalid (element AS Type) value (value AS element) AS value IS value,",
    );
    assert!(matches!(
        TypeChecker::default().check_functions(&document),
        Err(FunctionCheckingError::Signature {
            error: CheckingError::TypeMismatch,
            ..
        })
    ));
}

#[test]
fn rejects_a_body_that_disagrees_with_its_declared_type() {
    let document = kernel_document(
        "FUNCTION invalid (element AS Type) value (value AS element) AS element IS Type,",
    );
    assert!(matches!(
        TypeChecker::default().check_functions(&document),
        Err(FunctionCheckingError::Body {
            error: CheckingError::TypeMismatch,
            ..
        })
    ));
}

#[test]
fn checks_data_families_and_exposes_constructors_to_functions() {
    let document = kernel_document(&format!(
        "FUNCTION singleton (item AS Type) value (value AS item)
           AS (Vector of (item) length (successor of (zero)))
           IS (prepend (item) length (zero) value (value) tail (empty of (item))),
         {VECTOR_DATA}{MATCH_DATA}",
    ));
    TypeChecker::default().check_document(&document).unwrap();
}

#[test]
fn accepts_positive_mutual_recursion_and_nonrecursive_function_domains() {
    let document = kernel_document(
        "DATA First AS Type WITH [
           first from (callback AS ((input AS Unrelated) TO Second)) AS First],
         DATA Second AS Type WITH [second from (previous AS First) AS Second],
         DATA Unrelated AS Type WITH [],",
    );
    TypeChecker::default().check_document(&document).unwrap();
}

#[test]
fn rejects_invalid_data_and_constructor_results() {
    for (source, expected) in [
        (
            "DATA Wrong AS Wrong WITH [],",
            DeclarationCheckingError::DataMustReturnUniverse("Wrong".into()),
        ),
        (
            "DATA First AS Type WITH [wrong AS Second],
             DATA Second AS Type WITH [],",
            DeclarationCheckingError::ConstructorMustReturnData {
                constructor: "wrong".into(),
                data: "First".into(),
            },
        ),
    ] {
        assert_eq!(
            TypeChecker::default()
                .check_document(&kernel_document(source))
                .err(),
            Some(expected),
        );
    }
}

const ENDPOINT_DATA: &str = "
    DATA Access AS Type WITH [public AS Access, bearer AS Access],
    DATA Session AS Type WITH [session AS Session],
    DATA Credential for (access AS Access) AS Type WITH [
      anonymous AS Credential for (public),
      verified (current AS Session) AS Credential for (bearer),
    ],
    DATA Health AS Type WITH [ok AS Health],
    DATA Profile AS Type WITH [profile of (owner AS Session) AS Profile],
    FUNCTION Endpoint returning (response AS Type) AS Kind IS
      (Endpoint returning (response) access (bearer)),
    DATA Endpoint returning (response AS Type) access (access AS Access) AS Kind WITH [
      health check AS Endpoint returning (Health) access (public),
      get profile AS Endpoint returning (Profile),
    ],";

#[test]
fn unfolds_an_alias_in_a_constructor_result() {
    let document = kernel_document(&format!(
        "{ENDPOINT_DATA}
         FUNCTION serve (response AS Type) access (access AS Access)
           at (endpoint AS Endpoint returning (response) access (access))
           with (credential AS Credential for (access)) AS response
           IS (MATCH endpoint WITH [
             WHEN health check THEN ok,
             WHEN get profile THEN (MATCH credential WITH [
               WHEN verified (current) THEN profile of (current)]),
           ]),"
    ));
    TypeChecker::default().check_document(&document).unwrap();
}

#[test]
fn an_unfolded_constructor_result_keeps_its_indices() {
    let document = kernel_document(&format!(
        "{ENDPOINT_DATA}
         FUNCTION serve (response AS Type) access (access AS Access)
           at (endpoint AS Endpoint returning (response) access (access))
           with (credential AS Credential for (access)) AS response
           IS (MATCH endpoint WITH [
             WHEN health check THEN ok,
             WHEN get profile THEN (MATCH credential WITH [
               WHEN anonymous THEN profile of (session)]),
           ]),"
    ));
    assert_eq!(
        TypeChecker::default().check_document(&document).err(),
        Some(DeclarationCheckingError::Body {
            name: "serve _ access _ at _ with _".into(),
            error: CheckingError::ImpossiblePattern("anonymous".into()),
        }),
    );
}

#[test]
fn rejects_constructor_results_that_do_not_unfold_to_their_family() {
    for (source, constructor, data) in [
        (
            "DATA Flag AS Type WITH [on AS Flag, off AS Flag],
             DATA Other AS Type WITH [],
             FUNCTION pick (flag AS Flag) AS Type
               IS (MATCH flag WITH [WHEN on THEN Thing, WHEN off THEN Other]),
             DATA Thing AS Type WITH [bad (flag AS Flag) AS pick (flag)],",
            "bad _",
            "Thing",
        ),
        (
            "DATA Thing AS Type WITH [bad AS Loop],
             FUNCTION Loop AS Type IS Loop,",
            "bad",
            "Thing",
        ),
    ] {
        assert_eq!(
            TypeChecker::default()
                .check_document(&kernel_document(source))
                .err(),
            Some(DeclarationCheckingError::ConstructorMustReturnData {
                constructor: constructor.into(),
                data: data.into(),
            }),
        );
    }
}

#[test]
fn checks_positivity_after_unfolding_a_constructor_result() {
    let document = kernel_document(
        "DATA Box of (item AS Type) AS Kind WITH [bad AS Nested],
         FUNCTION Nested AS Kind IS (Box of (Box of (Type))),",
    );
    assert_eq!(
        TypeChecker::default().check_document(&document).err(),
        Some(DeclarationCheckingError::NonPositiveOccurrence {
            declaration: "bad".into(),
            data: "Box of _".into(),
        }),
    );
}

#[test]
fn a_parameter_does_not_count_towards_the_universe() {
    let document = kernel_document(
        "DATA Folder AS Type WITH [folder with (files AS List of (Text)) AS Folder],",
    );
    TypeChecker::default().check_document(&document).unwrap();
}

#[test]
fn a_large_field_that_is_not_a_uniform_parameter_is_rejected() {
    for source in [
        "DATA Any AS Type WITH [pack (code AS Type) AS Any],",
        // The recursive occurrence changes the argument, so it is an index.
        "DATA Weird of (item AS Type) AS Type WITH [
           stop of (item AS Type) AS Weird of (item),
           step of (item AS Type) inner (rest AS Weird of (Text)) AS Weird of (item),
         ],",
        // One constructor fixes the argument, so it is an index.
        "DATA Tagged (item AS Type) AS Type WITH [
           text tag AS Tagged (Text),
           any tag (item AS Type) AS Tagged (item),
         ],",
    ] {
        assert!(matches!(
            TypeChecker::default().check_document(&kernel_document(source)),
            Err(DeclarationCheckingError::Signature {
                error: CheckingError::ConstructorFieldMustBeInType,
                ..
            })
        ));
    }
}

#[test]
fn a_served_function_is_an_opaque_constant() {
    let document = kernel_document(
        "DATA Document AS Type WITH [document of (text AS Text) AS Document],
         SERVER FUNCTION read (path AS Text) AS Document,
         FUNCTION read twice (path AS Text) AS Document IS (read (path)),",
    );
    TypeChecker::default().check_document(&document).unwrap();
}

#[test]
fn a_served_function_cannot_return_a_type() {
    for source in [
        "SERVER FUNCTION make type AS Type,",
        "DATA Big AS Kind WITH [big (code AS Type) AS Big],
         SERVER FUNCTION make big AS Big,",
    ] {
        assert!(matches!(
            TypeChecker::default().check_document(&kernel_document(source)),
            Err(DeclarationCheckingError::ServedFunctionMustReturnAValue(_))
        ));
    }
}

#[test]
fn rejects_negative_and_nested_recursive_occurrences() {
    for (source, reference) in [
        (
            "DATA First AS Type WITH [
               bad (callback AS ((nested AS ((input AS First) TO Type)) TO Type))
                 AS First],",
            "First",
        ),
        (
            "DATA First AS Type WITH [
               bad (callback AS ((input AS Second) TO Type)) AS First],
             DATA Second AS Type WITH [second from (previous AS First) AS Second],",
            "Second",
        ),
        (
            "DATA Box of (item AS Type) AS Type WITH [],
             DATA First AS Type WITH [
               bad (nested AS Box of (First)) AS First],",
            "First",
        ),
    ] {
        assert_eq!(
            TypeChecker::default()
                .check_document(&kernel_document(source))
                .err(),
            Some(DeclarationCheckingError::NonPositiveOccurrence {
                declaration: "bad _".into(),
                data: reference.into(),
            }),
        );
    }
}

fn kernel_document(source: &str) -> Document {
    let parsed = parse_document(source);
    assert!(
        parsed.syntax_errors.is_empty(),
        "{:?}",
        parsed.syntax_errors
    );
    let lowered = lower_document(&parsed.document.unwrap()).unwrap();
    Document::try_from(&lowered).unwrap()
}

const MATCH_DATA: &str = "
    DATA Boolean AS Type WITH [false AS Boolean, true AS Boolean],
    DATA Empty AS Type WITH [],
    DATA Package AS Kind WITH [
        pack (element AS Type) value (value AS element) AS Package,
    ],
    DATA Indexed by (index AS Natural) AS Type WITH [],
";

#[test]
fn checks_nested_patterns_and_dependent_fields() {
    let document = kernel_document(&format!(
        "FUNCTION inspect (number AS Natural) AS Natural IS (MATCH number WITH [
            WHEN zero THEN zero,
            WHEN successor of (zero) THEN zero,
            WHEN successor of (successor of (previous)) THEN previous,
        ]),
        FUNCTION consume (package AS Package) AS Natural IS (MATCH package WITH [
            WHEN pack (element) value (value) THEN (use (element) value (value)),
        ]),
        FUNCTION use (element AS Type) value (value AS element) AS Natural IS zero,
        {MATCH_DATA}"
    ));
    TypeChecker::default().check_document(&document).unwrap();
}

#[test]
fn checks_an_empty_match_and_normalizes_it_under_a_binder() {
    let document = kernel_document(&format!(
        "FUNCTION eliminate (impossible AS Empty) AS Type IS (MATCH impossible WITH []),
         {MATCH_DATA}"
    ));
    TypeChecker::default().check_document(&document).unwrap();
    let Declaration::Function { body, .. } = &document.declarations[0] else {
        panic!("expected a function declaration");
    };
    let function = Term::Function {
        body: Box::new(body.clone()),
    };
    assert_eq!(
        anyx_core::kernel::normalize(&function, 0),
        Ok(function.clone())
    );
}

#[test]
fn rejects_invalid_plain_data_matches() {
    for (subject_type, cases, expected) in [
        (
            "Natural",
            "WHEN successor of (zero) THEN zero, WHEN zero THEN zero",
            CheckingError::NonExhaustiveMatch {
                pattern: "successor of (successor of (field1))".into(),
            },
        ),
        (
            "Natural",
            "WHEN zero THEN zero, WHEN successor of (previous) THEN previous, WHEN rest THEN rest",
            CheckingError::RedundantCase(3),
        ),
        (
            "Natural",
            "WHEN successor of (previous) THEN previous, WHEN successor of (zero) THEN zero",
            CheckingError::RedundantCase(2),
        ),
        (
            "Natural",
            "WHEN false THEN zero",
            CheckingError::WrongPatternConstructor("false".into()),
        ),
        (
            "Natural",
            "WHEN zero THEN Type, WHEN successor of (previous) THEN previous",
            CheckingError::TypeMismatch,
        ),
        (
            "Empty",
            "WHEN impossible THEN zero",
            CheckingError::RedundantCase(1),
        ),
        ("Type", "", CheckingError::MatchNeedsData),
    ] {
        let document = kernel_document(&format!(
            "{MATCH_DATA}
             FUNCTION inspect (subject AS {subject_type}) AS Natural
                 IS (MATCH subject WITH [{cases}]),"
        ));
        assert_eq!(
            TypeChecker::default().check_document(&document).err(),
            Some(DeclarationCheckingError::Body {
                name: "inspect _".into(),
                error: expected
            })
        );
    }
}

#[test]
fn reports_a_missing_nested_pattern_that_can_be_added_as_a_case() {
    for (nested_case, missing_pattern) in [
        (
            "successor of (zero)",
            "successor of (successor of (field2))",
        ),
        (
            "successor of (successor of (previous))",
            "successor of (zero)",
        ),
    ] {
        let source = |added_case: &str| {
            format!(
                "{MATCH_DATA}
                 DATA Other AS Type WITH [field1 AS Other],
                 FUNCTION inspect (number AS Natural) AS Natural IS (MATCH number WITH [
                     WHEN zero THEN zero,
                     WHEN {nested_case} THEN zero,
                     {added_case}
                 ]),"
            )
        };
        let error = TypeChecker::default()
            .check_document(&kernel_document(&source("")))
            .err()
            .expect("missing case");
        assert_eq!(
            error.to_string(),
            format!(
                "body of `inspect _`: MATCH is not exhaustive (missing case: {missing_pattern})"
            )
        );
        let DeclarationCheckingError::Body {
            error: CheckingError::NonExhaustiveMatch { pattern },
            ..
        } = error
        else {
            panic!("expected a missing pattern");
        };
        let completed = source(&format!("WHEN {pattern} THEN zero,"));
        TypeChecker::default()
            .check_document(&kernel_document(&completed))
            .unwrap();
    }
}

const VECTOR_DATA: &str = "
    DATA Vector of (item AS Type) length (length AS Natural) AS Kind WITH [
        empty of (item AS Type) AS (Vector of (item) length (zero)),
        prepend (item AS Type) length (length AS Natural) value (value AS item)
            tail (tail AS Vector of (item) length (length))
            AS (Vector of (item) length (successor of (length))),
    ],
";

#[test]
fn checks_indexed_matches_and_refines_the_branch_result_type() {
    let document = kernel_document(&format!(
        "{MATCH_DATA}{VECTOR_DATA}
         FUNCTION copy (element AS Type) length (size AS Natural)
             vector (vector AS Vector of (element) length (size))
             AS (Vector of (element) length (size))
             IS (MATCH vector WITH [
                 WHEN empty of (item) THEN (empty of (element)),
                 WHEN prepend (item) length (length) value (value) tail (tail)
                     THEN (prepend (element) length (length) value (value) tail (tail)),
             ]),
         FUNCTION tail of (element AS Type) length (size AS Natural)
             vector (vector AS Vector of (element) length (successor of (size)))
             AS (Vector of (element) length (size))
             IS (MATCH vector WITH [
                 WHEN prepend (item) length (length) value (value) tail (tail) THEN tail,
             ]),
         FUNCTION first of a pair (vector AS Vector of (Natural) length (successor of (zero)))
             AS Natural IS (MATCH vector WITH [
                 WHEN prepend (item) length (length) value (zero) tail (empty of (tail item))
                     THEN zero,
                 WHEN prepend (item) length (length) value (successor of (previous))
                     tail (empty of (tail item)) THEN previous,
             ]),
         FUNCTION inspect empty (vector AS Vector of (Natural) length (zero))
             AS (MATCH vector WITH [WHEN empty of (item) THEN Natural])
             IS (MATCH vector WITH [WHEN empty of (item) THEN zero]),
         FUNCTION eliminate indexed (impossible AS Indexed by (zero)) AS Type
             IS (MATCH impossible WITH []),"
    ));
    TypeChecker::default().check_document(&document).unwrap();
}

#[test]
fn rejects_impossible_indexed_patterns_and_reports_reachable_missing_patterns() {
    for (indices, cases, expected) in [
        (
            "successor of (zero)",
            "WHEN empty of (item) THEN zero",
            CheckingError::ImpossiblePattern("empty of _".into()),
        ),
        (
            "successor of (zero)",
            "",
            CheckingError::NonExhaustiveMatch {
                pattern: "prepend (field1) length (field2) value (field3) tail (field4)".into(),
            },
        ),
        (
            "zero",
            "WHEN empty of (item) THEN zero, WHEN other THEN zero",
            CheckingError::RedundantCase(2),
        ),
        (
            "opaque of (number)",
            "WHEN empty of (item) THEN zero",
            CheckingError::NonExhaustiveMatch {
                pattern: "prepend (field1) length (field2) value (field3) tail (field4)".into(),
            },
        ),
    ] {
        let document = kernel_document(&format!(
            "{MATCH_DATA}{VECTOR_DATA}
             FUNCTION opaque of (number AS Natural) AS Natural IS (MATCH number WITH [
                 WHEN zero THEN zero,
                 WHEN successor of (previous) THEN (opaque of (previous)),
             ]),
             FUNCTION inspect (number AS Natural) vector (vector AS Vector of (Natural) length ({indices}))
                 AS Natural IS (MATCH vector WITH [{cases}]),"
        ));
        assert_eq!(
            TypeChecker::default().check_document(&document).err(),
            Some(DeclarationCheckingError::Body {
                name: "inspect _ vector _".into(),
                error: expected,
            })
        );
    }
}

#[test]
fn rejects_conflicting_indices_for_a_repeated_constructor_field() {
    let document = kernel_document(&format!(
        "{MATCH_DATA}
         DATA Equal (left AS Natural) to (right AS Natural) AS Type WITH [
             equal at (number AS Natural) AS (Equal (number) to (number)),
         ],
         FUNCTION eliminate (impossible AS Equal (zero) to (successor of (zero)))
             AS Natural IS (MATCH impossible WITH []),"
    ));
    TypeChecker::default().check_document(&document).unwrap();
}

#[test]
fn excludes_constructors_with_an_impossible_indexed_field() {
    let document = kernel_document(&format!(
        "{MATCH_DATA}{VECTOR_DATA}
         DATA At zero (index AS Natural) AS Type WITH [
             at zero AS (At zero (zero)),
         ],
         DATA Wrapper AS Type WITH [
             wrap (field AS At zero (successor of (zero))) AS Wrapper,
         ],
         FUNCTION eliminate wrapper (value AS Wrapper) AS Natural
             IS (MATCH value WITH []),
         DATA Equal (left AS Natural) to (right AS Natural) AS Type WITH [
             equal at (number AS Natural) AS (Equal (number) to (number)),
         ],
         FUNCTION eliminate cycle (number AS Natural)
             proof (impossible AS Equal (number) to (successor of (number)))
             AS Natural IS (MATCH impossible WITH []),"
    ));
    TypeChecker::default().check_document(&document).unwrap();
}

#[test]
fn confines_index_refinements_to_the_matching_branch() {
    let document = kernel_document(&format!(
        "{MATCH_DATA}{VECTOR_DATA}
         FUNCTION invalid (size AS Natural) vector (vector AS Vector of (Natural) length (size))
             AS (Vector of (Natural) length (size))
             IS (MATCH vector WITH [
                 WHEN empty of (item) THEN (empty of (item)),
                 WHEN prepend (item) length (length) value (value) tail (tail)
                     THEN (empty of (item)),
             ]),"
    ));
    assert_eq!(
        TypeChecker::default().check_document(&document).err(),
        Some(DeclarationCheckingError::Body {
            name: "invalid _ vector _".into(),
            error: CheckingError::TypeMismatch,
        })
    );
}

#[test]
fn proves_adding_zero_on_the_right_by_induction() {
    let document = kernel_document(&format!(
        "{MATCH_DATA}
         DATA (left AS Natural) equals (right AS Natural) AS Type WITH [
             reflexivity of (number AS Natural) AS ((number) equals (number)),
         ],
         FUNCTION adding zero to (number AS Natural)
             AS (((number) plus (zero)) equals (number))
             IS (MATCH number WITH [
                 WHEN zero THEN (reflexivity of (zero)),
                 WHEN successor of (previous) THEN
                     (successor preserves equality from ((previous) plus (zero))
                         to (previous) by (adding zero to (previous))),
             ]),
         FUNCTION successor preserves equality from (left AS Natural) to (right AS Natural)
             by (proof AS (left) equals (right))
             AS ((successor of (left)) equals (successor of (right)))
             IS (MATCH proof WITH [
                 WHEN reflexivity of (number) THEN (reflexivity of (successor of (number))),
             ]),
         FUNCTION (left AS Natural) plus (right AS Natural) AS Natural
             IS (MATCH left WITH [
                 WHEN zero THEN right,
                 WHEN successor of (previous) THEN (successor of ((previous) plus (right))),
             ]),"
    ));
    TypeChecker::default().check_document(&document).unwrap();
}

#[test]
fn checks_mutual_structural_recursion() {
    let document = kernel_document(&format!(
        "{MATCH_DATA}
         FUNCTION even (number AS Natural) AS Boolean IS (MATCH number WITH [
             WHEN zero THEN true,
             WHEN successor of (previous) THEN (odd (previous)),
         ]),
         FUNCTION odd (number AS Natural) AS Boolean IS (MATCH number WITH [
             WHEN zero THEN false,
             WHEN successor of (previous) THEN (even (previous)),
         ]),"
    ));
    TypeChecker::default().check_document(&document).unwrap();
}

#[test]
fn rejects_recursion_on_an_unrelated_constructor_field() {
    let document = kernel_document(&format!(
        "{MATCH_DATA}
         FUNCTION recurse (first AS Natural) with (second AS Natural) AS Natural
             IS (MATCH second WITH [
                 WHEN zero THEN zero,
                 WHEN successor of (previous) THEN (recurse (previous) with (second)),
             ]),"
    ));
    assert!(matches!(
        TypeChecker::default().check_document(&document),
        Err(DeclarationCheckingError::NonTerminatingFunctions(_))
    ));
}

#[test]
fn rejects_negative_data_hidden_behind_a_transparent_function() {
    let document = kernel_document(
        "FUNCTION alias AS Type IS Recursive,
         DATA Recursive AS Type WITH [
             wrap (field AS ⁽(value AS alias) TO Type) AS Recursive,
         ],",
    );
    assert!(matches!(
        TypeChecker::default().check_document(&document),
        Err(DeclarationCheckingError::NonPositiveOccurrence { .. })
    ));
}

#[test]
fn rejects_expressions_without_the_required_types() {
    for (source, expected) in [
        (
            "FUNCTION example AS Type IS (successor of _)",
            CheckingError::ExpectedFunctionType,
        ),
        (
            "FUNCTION example AS Natural IS (successor of (Type))",
            CheckingError::TypeMismatch,
        ),
        (
            "FUNCTION example AS Natural IS (MATCH (MATCH zero WITH [WHEN value THEN value]) WITH [WHEN value THEN value])",
            CheckingError::MatchNeedsExpectedType,
        ),
        (
            "FUNCTION example AS Type IS []",
            CheckingError::TypeMismatch,
        ),
    ] {
        let source = format!("{}{source}", include_str!("fixtures/sample.anyx"));
        assert_eq!(
            TypeChecker::default()
                .check_document(&kernel_document(&source))
                .err(),
            Some(DeclarationCheckingError::Body {
                name: "example".into(),
                error: expected,
            }),
            "{source}",
        );
    }
}

#[test]
fn rejects_malformed_kernel_patterns() {
    let mut document = kernel_document(
        "FUNCTION example AS Natural IS (MATCH zero WITH [WHEN successor of (number) THEN zero]),",
    );
    let Declaration::Function {
        body: Term::Match { cases, .. },
        ..
    } = &mut document.declarations[0]
    else {
        panic!("expected a match in the sample function");
    };
    let anyx_core::kernel::Pattern::Constructor { arguments, .. } = &mut cases[0].pattern else {
        panic!("expected a constructor pattern");
    };
    // Source names include argument slots, so an arity mismatch requires a kernel term.
    arguments.clear();
    assert_eq!(
        TypeChecker::default().check_document(&document).err(),
        Some(DeclarationCheckingError::Body {
            name: "example".into(),
            error: CheckingError::WrongPatternArgumentCount {
                constructor: "successor of _".into(),
                expected: 1,
                actual: 0,
            },
        }),
    );
}

#[test]
fn rejects_duplicate_kernel_declarations_and_unbound_references() {
    let mut document = kernel_document("FUNCTION example AS Type IS Type");
    document.declarations.push(document.declarations[0].clone());
    let checker = TypeChecker::default();
    assert_eq!(
        checker.clone().check_document(&document).err(),
        Some(DeclarationCheckingError::DuplicateGlobal("example".into())),
    );
    assert_eq!(
        checker.synthesize(&Term::Local(Index(0))),
        Err(CheckingError::UnboundLocal(Index(0))),
    );
    let missing = anyx_core::kernel::Global {
        name: "missing".into(),
        kind: anyx_core::lowering::GlobalKind::Function,
    };
    assert_eq!(
        checker.synthesize(&Term::Global(missing.clone())),
        Err(CheckingError::UnknownGlobal(missing)),
    );
}

#[test]
fn locates_declaration_errors_in_signatures_bodies_and_recursive_heads() {
    for (declaration, highlighted, diagnostic) in [
        (
            "FUNCTION example AS zero IS zero",
            "example AS zero",
            "signature of `example`",
        ),
        (
            "FUNCTION example AS Natural IS Type",
            "Type",
            "body of `example`",
        ),
        (
            "FUNCTION example AS Natural IS example",
            "example",
            "cannot establish structural termination",
        ),
    ] {
        let source = declaration.to_owned();
        let parsed = parse_document(&source);
        assert!(parsed.syntax_errors.is_empty());
        let syntax = parsed.document.unwrap();
        let error = TypeChecker::default()
            .check_document(&kernel_document(&source))
            .err()
            .expect("expected the declaration to fail checking");
        let span = error.span(&syntax);
        assert_eq!(&source[span.start..span.end], highlighted);
        assert_eq!(
            span.start,
            source.find(declaration).unwrap() + declaration.find(highlighted).unwrap()
        );
        assert!(error.to_string().starts_with(diagnostic), "{error}");
    }
}

#[test]
fn separates_type_from_kind_and_checks_the_universe_of_both_function_type_parts() {
    let document = kernel_document(
        "FUNCTION universe (number AS Natural) AS Kind IS Type,
         FUNCTION small AS Kind IS Type,
         FUNCTION higher (item AS small) AS Kind IS small,",
    );
    let checker = TypeChecker::default().check_document(&document).unwrap();
    let natural = Term::Global(anyx_core::kernel::Global {
        name: "Natural".into(),
        kind: anyx_core::lowering::GlobalKind::Data,
    });

    assert_eq!(checker.synthesize(&Term::Type), Ok(Term::Kind));
    assert_eq!(
        checker.synthesize(&Term::Kind),
        Err(CheckingError::KindHasNoType)
    );
    assert_eq!(
        checker.check(&Term::Type, &Term::Type),
        Err(CheckingError::TypeMismatch)
    );
    for (parameter_type, result, universe) in [
        (natural.clone(), natural.clone(), Term::Type),
        (Term::Type, natural.clone(), Term::Kind),
        (natural, Term::Type, Term::Kind),
        (Term::Type, Term::Type, Term::Kind),
    ] {
        assert_eq!(
            checker.synthesize(&Term::FunctionType {
                parameter_type: Box::new(parameter_type),
                result: Box::new(result),
            }),
            Ok(universe),
        );
    }
}

#[test]
fn constructor_fields_must_fit_the_written_data_universe() {
    for (declarations, annotation) in [
        ("", "Type"),
        ("DATA Large AS Kind WITH [],", "Large"),
        ("", "((input AS Type) TO Type)"),
    ] {
        let rejected = kernel_document(&format!(
            "{declarations} DATA Package AS Type WITH [pack (item AS {annotation}) AS Package],"
        ));
        assert_eq!(
            TypeChecker::default().check_document(&rejected).err(),
            Some(DeclarationCheckingError::Signature {
                name: "pack _".into(),
                error: CheckingError::ConstructorFieldMustBeInType,
            }),
        );
        let accepted = kernel_document(&format!(
            "{declarations} DATA Package AS Kind WITH [pack (item AS {annotation}) AS Package],"
        ));
        TypeChecker::default().check_document(&accepted).unwrap();
    }
}

#[test]
fn takes_and_returns_a_kind_level_data_type() {
    let document = kernel_document(
        "DATA Package AS Kind WITH [pack (item AS Type) AS Package],
         FUNCTION keep (package AS Package) AS Package IS package,
         FUNCTION package type AS Kind IS Package,",
    );
    TypeChecker::default().check_document(&document).unwrap();
}
