//! The generators read a schema of bearer and public endpoints.

const SCHEMA: &str = include_str!("fixtures/endpoints.anyx");

#[test]
fn splits_the_served_handler_by_endpoint() {
    let schema = anyx_core_generate::load(SCHEMA, "endpoints.anyx").unwrap();
    let rust = anyx_core_generate::rust(&schema).unwrap();
    // A public endpoint's handler gets no account; a bearer one gets one.
    assert!(rust.contains(
        "async fn sign_in_password(&self, email: String, password: String) -> Reply<Session, SignInError>;"
    ));
    assert!(rust.contains(
        "async fn list_files(&self, account: Self::Account) -> Reply<Vec<FileSummary>, Never>;"
    ));
    // The server refuses a credential that doesn't fit the endpoint.
    assert!(rust.contains("`credential` doesn't fit `list files`"));
    // `serve` compiles once per endpoint, with the endpoint's own types,
    // so nothing is erased and no case is left for `unreachable!`.
    assert!(
        rust.contains(
            "pub async fn serve_list_files<S: Server>(server: &S, token_0: String) -> Reply<Vec<FileSummary>, Never> {"
        ),
        "{rust}"
    );
    assert!(rust.contains(
        "pub async fn serve_sign_in_password<S: Server>(server: &S, email_0: String, password_1: String) -> Reply<Session, SignInError> {"
    ));
    assert!(rust.contains("None => { Reply::Unauthenticated },"));
    assert!(!rust.contains("erase"));
    assert!(!rust.contains("Erased"));
    assert!(!rust.contains("unreachable!"));
}

#[test]
fn a_type_no_split_makes_concrete_is_refused() {
    let error = anyx_core_generate::load(
        "FUNCTION Texts of (n : Natural) : Type = (MATCH n WITH [
           WHEN zero THEN Nothing,
           WHEN successor of (m) THEN List of (Texts of (m)),
         ]),
         CALLABLE FUNCTION names (n : Natural) : Texts of (n) = (MATCH n WITH [
           WHEN zero THEN nothing,
           WHEN successor of (m) THEN [names (m)],
         ]),",
        "names.anyx",
    )
    .and_then(|schema| anyx_core_generate::rust(&schema))
    .expect_err("refused");
    assert!(
        error
            .message
            .contains("`names _` is `CALLABLE`, so its type must be concrete"),
        "{}",
        error.message
    );
}

#[test]
fn a_client_method_takes_the_credential_its_endpoint_fits() {
    let schema = anyx_core_generate::load(SCHEMA, "endpoints.anyx").unwrap();
    let typescript = anyx_core_generate::typescript(&schema).unwrap();
    assert!(typescript.contains("listFiles(token: string): Promise<Reply<FileSummary[], never>>"));
    assert!(typescript.contains(
        "signInPassword(email: string, password: string): Promise<Reply<Session, SignInError>>"
    ));
}

#[test]
fn a_client_names_the_kinds_of_its_endpoints() {
    let schema = anyx_core_generate::load(SCHEMA, "endpoints.anyx").unwrap();
    let typescript = anyx_core_generate::typescript(&schema).unwrap();
    let kinds = typescript
        .lines()
        .find(|line| line.starts_with("export type EndpointKind = "))
        .unwrap();
    assert!(kinds.contains("\"list files\" | "), "{kinds}");
    assert!(kinds.contains("\"sign in password\""), "{kinds}");
}

#[test]
fn a_record_is_sent_as_its_fields_alone() {
    let schema = anyx_core_generate::load(SCHEMA, "endpoints.anyx").unwrap();
    let rust = anyx_core_generate::rust(&schema).unwrap();
    let typescript = anyx_core_generate::typescript(&schema).unwrap();
    assert!(rust.contains("pub struct Session {"));
    assert!(!rust.contains("rename = \"session"));
    assert!(typescript.contains("export type Session =\n  | { token: string; email: string }"));
}

#[test]
fn an_overloaded_constructor_is_named_as_written() {
    let schema = anyx_core_generate::load(
        "DATA Colour WITH [red, green],
         DATA Light WITH [red, amber],
         FUNCTION light of (colour : Colour) : Light
           = (MATCH colour WITH [WHEN red THEN red, WHEN green THEN amber]),
         SERVER FUNCTION parse (text : Text) : Colour,
         SERVER FUNCTION parse (text : Text) : Light,",
        "colours.anyx",
    )
    .unwrap();
    let rust = anyx_core_generate::rust(&schema).unwrap();
    assert!(rust.contains("Colour::Red => { Light::Red },"), "{rust}");
    assert!(rust.contains("async fn parse_text_colour(&self, text: String) -> Colour;"));
    assert!(rust.contains("async fn parse_text_light(&self, text: String) -> Light;"));
    let typescript = anyx_core_generate::typescript(&schema).unwrap();
    assert!(typescript.contains(
        "\"Light\": { params: [], record: false, constructors: { \"red\": [], \"amber\": [] } },"
    ));
}

#[test]
fn a_schema_spread_over_files_is_generated_whole() {
    let read = |path: &str| match path {
        "api.anyx" => Ok(
            r#"USE "colours.anyx", SERVER FUNCTION paint (colour : Colour) : Boolean,"#.to_owned(),
        ),
        "colours.anyx" => Ok("PUBLIC DATA Colour WITH [red, green],".to_owned()),
        _ => Err("no such file"),
    };
    let schema = anyx_core_generate::load_files("api.anyx", read).unwrap();
    let rust = anyx_core_generate::rust(&schema).unwrap();
    assert!(rust.contains("pub enum Colour {"), "{rust}");
    // The prelude's `Boolean` is Rust's.
    assert!(
        rust.contains("async fn paint(&self, colour: Colour) -> bool;"),
        "{rust}"
    );
}

#[test]
fn docs_are_written_into_the_code() {
    let schema = anyx_core_generate::load(
        "# A colour of paint.
         DATA Colour WITH [
           # The colour of fire.
           # And of roses.
           red,
           green,
         ],
         # How much to paint.
         RECORD Job WITH {
           # Coats, one at a time.
           coats (n : Natural),
         },
         # Paints the job.
         SERVER FUNCTION paint (job : Job) : Colour,",
        "colours.anyx",
    )
    .unwrap();
    let rust = anyx_core_generate::rust(&schema).unwrap();
    assert!(rust.contains("/// A colour of paint.\n#[derive"), "{rust}");
    assert!(
        rust.contains("    /// The colour of fire.\n    /// And of roses.\n"),
        "{rust}"
    );
    assert!(rust.contains("    /// Coats, one at a time.\n"), "{rust}");
    assert!(
        rust.contains("    /// Paints the job.\n    async fn paint("),
        "{rust}"
    );
    let typescript = anyx_core_generate::typescript(&schema).unwrap();
    assert!(
        typescript.contains("/** A colour of paint. */\nexport type Colour ="),
        "{typescript}"
    );
    assert!(
        typescript.contains(
            "  /**\n   * The colour of fire.\n   * And of roses.\n   */\n  | { kind: \"red\" }"
        ),
        "{typescript}"
    );
    assert!(
        typescript.contains("/** Coats, one at a time. */ n: number"),
        "{typescript}"
    );
}

#[test]
fn a_server_call_runs_once_where_it_is_evaluated() {
    let schema = anyx_core_generate::load(
        "DATA Pair WITH [(first : Text) and (second : Text)],
         SERVER FUNCTION write (text : Text) : Text,
         FUNCTION twice (text : Text) : Pair = (text) and (text),
         FUNCTION ignoring (text : Text) : Text = \"done\",
         CALLABLE FUNCTION copy : Pair = twice (write \"a\"),
         CALLABLE FUNCTION skip : Text = ignoring (write \"b\"),",
        "writes.anyx",
    )
    .unwrap();
    let rust = anyx_core_generate::rust(&schema).unwrap();
    let body = |name: &str| {
        let start = rust.find(&format!("pub async fn {name}<")).unwrap();
        let end = rust[start..].find("\n}\n").unwrap();
        rust[start..start + end].to_string()
    };
    // Used twice, called once.
    let copy = body("copy");
    assert_eq!(copy.matches("server.write(").count(), 1, "{copy}");
    // Never used, still called.
    let skip = body("skip");
    assert_eq!(skip.matches("server.write(").count(), 1, "{skip}");
}
