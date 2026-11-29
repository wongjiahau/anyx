//! Operation files: a client calls only the `CALLABLE` operations, each
//! with concrete types, built on a schema's `SERVER` functions. Two
//! experiments, GraphQL-like and SQL-like.

use anyx_core_generate::{Schema, load_files, rust, typescript};

const GRAPHQL: &str = include_str!("fixtures/graphql/schema.anyx");
const GRAPHQL_OPERATIONS: &str = include_str!("fixtures/graphql/operations.anyx");
const SQL: &str = include_str!("fixtures/sql/schema.anyx");
const SQL_OPERATIONS: &str = include_str!("fixtures/sql/operations.anyx");

fn load(schema: &'static str, operations: &str) -> Result<Schema, String> {
    let operations = operations.to_owned();
    load_files("operations.anyx", |path: &str| match path {
        "schema.anyx" => Ok(schema.to_owned()),
        "operations.anyx" => Ok(operations.clone()),
        _ => Err("no such file"),
    })
    .map_err(|error| error.message)
}

fn failure(schema: &'static str, operations: &str) -> String {
    match load(schema, operations) {
        Ok(_) => panic!("these operations should fail"),
        Err(error) => error,
    }
}

#[test]
fn a_pick_fixes_the_type_of_the_reply() {
    let schema = load(GRAPHQL, GRAPHQL_OPERATIONS).unwrap();
    let typescript = typescript(&schema).unwrap();
    assert!(
        typescript.contains("fileSizes(): Promise<Picked<string, Picked<number, null>>[]>"),
        "{typescript}"
    );
    assert!(typescript.contains("filePaths(): Promise<Picked<string, null>[]>"));
    // The server only stores files, typed; no client calls it.
    let rust = rust(&schema).unwrap();
    assert!(rust.contains("async fn stored_files(&self) -> Vec<File>;"));
    assert!(!rust.contains("\"stored files\" =>"), "{rust}");
    assert!(!typescript.contains("storedFiles"));
    // The pick is evaluated when the client is built: what's left walks the
    // files, specialized to the pick.
    assert!(
        rust.contains(
            "fn each_of_picked_by_specialized_1(files_0: Vec<File>) -> Vec<Picked<String, Picked<u64, ()>>>"
        ),
        "{rust}"
    );
    assert!(rust.contains("each_of_picked_by_specialized_1(server.stored_files().await)"));
}

#[test]
fn a_server_function_has_concrete_types() {
    let error = failure(
        GRAPHQL,
        r#"USE "schema.anyx",
           SERVER FUNCTION files picking (pick: Pick) : List of (Shape of (pick)),"#,
    );
    assert!(
        error.contains("`files picking _` is `SERVER`, so its type must be concrete"),
        "{error}"
    );
}

#[test]
fn a_query_is_typed_by_its_columns() {
    let schema = load(SQL, SQL_OPERATIONS).unwrap();
    let typescript = typescript(&schema).unwrap();
    assert!(
        typescript.contains("filesOwnedBy(owner: string): Promise<File[]>"),
        "{typescript}"
    );
    assert!(typescript.contains("keysWithPrefix(prefix: string): Promise<Key[]>"));
    let rust = rust(&schema).unwrap();
    // One typed method per table.
    assert!(
        rust.contains(
            "async fn rows_of_files_where(&self, conditions: Vec<Condition>) -> Vec<File>;"
        )
    );
    assert!(
        rust.contains(
            "async fn rows_of_keys_where(&self, conditions: Vec<Condition>) -> Vec<Key>;"
        )
    );
    assert!(rust.contains("\"files owned by _\" =>"));
    assert!(!rust.contains("\"rows of _ where _\" =>"));

    // `revision` holds a `Natural`, not a `Text`.
    let error = failure(
        SQL,
        r#"USE "schema.anyx",
           CALLABLE FUNCTION saved (count: Text) times : List of (File) IS
             rows of (files) where ([on (files) where (revision) is at least (count)]),"#,
    );
    assert!(error.contains("saved _ times"), "{error}");

    // A key's column doesn't fit a query of files.
    let error = failure(
        SQL,
        r#"USE "schema.anyx",
           CALLABLE FUNCTION mixed (prefix: Text) : List of (File) IS
             rows of (files) where ([on (files) where (key prefix) is (prefix)]),"#,
    );
    assert!(error.contains("mixed _"), "{error}");
}

#[test]
fn an_operations_type_cant_depend_on_what_the_client_sends() {
    let error = failure(
        SQL,
        r#"USE "schema.anyx",
           CALLABLE FUNCTION every row of (table: Table) : List of (Row of (table)) IS
             rows of (table) where ([]),"#,
    );
    assert!(
        error
            .contains("is `CALLABLE`, so its type must be concrete, but it depends on an argument"),
        "{error}"
    );
}
