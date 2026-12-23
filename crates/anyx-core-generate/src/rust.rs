//! The Rust module of a schema: its types, a `Server` trait of its served
//! functions, its bodied functions compiled as written, and `handle_request`,
//! which answers a JSON request of entry-point calls.

use crate::Error;
use crate::model::{Argument, Function, Primitive, Schema, Ty, mentions_erased, spine};
use crate::names::{camel_case, field_name, pascal_case, quoted, snake_case, type_name};
use anyx_core::kernel::{self, Term};
use anyx_core::lowering::{self, BindingIdentifier, GlobalKind};
use std::collections::HashMap;
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq)]
enum Context {
    /// Inside a type declaration: an opaque type is a generic parameter.
    Definition,
    /// Inside a config's type declaration: each part says where it is written.
    Config,
    /// In the `Server` trait: an opaque type is an associated type.
    Trait,
    /// In generated functions, generic over `S: Server`.
    Compiled,
}

pub fn rust(schema: &Schema) -> Result<String, Error> {
    let mut out = String::new();
    out.push_str(PRELUDE);
    out.push_str(SERVER_PRELUDE);
    for data in &schema.datas {
        if crate::model::is_prelude(&data.name) || data.opaque {
            continue;
        }
        declare_type(schema, &mut out, data, false)?;
    }
    // Operations first: their calls decide the server methods of a
    // `SERVER` function split per use.
    let mut operations = Operations {
        schema,
        out: String::new(),
        specialized: Vec::new(),
        uses: Vec::new(),
    };
    let mut compiled = String::new();
    let entries: Vec<&str> = schema
        .entries()
        .map(|function| function.name.as_str())
        .collect();
    for function in schema.bodied() {
        if function.operation.is_some() {
            operations.operation(function)?;
        } else if function.split.is_some() {
            // A split helper runs only specialized, inside an entry.
            if entries.contains(&function.name.as_str()) {
                operations.entry(function)?;
            }
        } else if plain(schema, function)? {
            declare_compiled(schema, &mut compiled, function)?;
        }
    }
    declare_server(schema, &mut out, &operations.uses)?;
    out.push_str(&compiled);
    out.push_str(&operations.out);
    declare_handle_request(schema, &mut out)?;
    Ok(out)
}

/// The Rust module for a config file of `schema`: the types its `ROOT`
/// reaches, and `read`, which checks a file against the schema, its
/// constraints included, and reads it as the `ROOT` type. `files` are the
/// schema's sources, path and text, embedded so the check needs no file;
/// `entry` is the one that uses the others.
///
/// A field only checked, such as a constraint, is left out of the types:
/// the checker has proved it. Functions are left out: the checker runs
/// them.
pub fn rust_config(
    schema: &Schema,
    entry: &str,
    files: &[(String, String)],
) -> Result<String, Error> {
    let root = schema
        .root
        .as_ref()
        .ok_or_else(|| Error::new("no `ROOT` says what a config file holds, as `ROOT Score`"))?;
    let root = schema
        .spell(root, 0)
        .map_err(|error| Error::new(format!("`ROOT`: {error}")))?;
    let mut reached = Vec::new();
    reach(schema, &root, &mut reached);
    let mut out = String::new();
    out.push_str(PRELUDE);
    out.push_str(CONFIG_PRELUDE);
    for data in &schema.datas {
        if reached.contains(&data.name.as_str())
            && !crate::model::is_prelude(&data.name)
            && !data.opaque
        {
            declare_type(schema, &mut out, data, true)?;
        }
    }
    let root = ty(schema, &root, Context::Config);
    out.push_str(
        "/// The schema's files, each its path and text.\nconst FILES: &[(&str, &str)] = &[\n",
    );
    for (path, text) in files {
        let fence = "#".repeat(
            (1..)
                .find(|count| !text.contains(&format!("\"{}", "#".repeat(*count))))
                .expect("some count of `#` closes the text"),
        );
        let _ = writeln!(out, "    ({}, r{fence}\"{text}\"{fence}),", quoted(path));
    }
    out.push_str("];\n\n");
    let _ = write!(
        out,
        r#"thread_local! {{
    static SCHEMA: anyx_config::Schema = anyx_config::Schema::load({entry}, |path: &str| {{
        FILES
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, text)| text.to_string())
            .ok_or("not one of the schema's files")
    }})
    .expect("the schema checked when this was generated");
}}

/// `source`, a config file, as a `{root}`: checked against the schema, its
/// constraints included, with every default filled in, and each part saying
/// where it is written. Each problem renders as `path:line:column: message`.
pub fn read(source: &str) -> Result<{root}, Vec<anyx_config::Problem>> {{
    SCHEMA.with(|schema| schema.read(source))
}}
"#,
        entry = quoted(entry),
    );
    Ok(out)
}

/// Each data type `ty` names, and those their kept fields name, into
/// `reached`.
fn reach<'schema>(schema: &'schema Schema, ty: &Ty, reached: &mut Vec<&'schema str>) {
    match ty {
        Ty::List(item) | Ty::Optional(item) => reach(schema, item, reached),
        Ty::Data { name, arguments } => {
            for argument in arguments {
                reach(schema, argument, reached);
            }
            let data = schema.data(name);
            if reached.contains(&data.name.as_str()) {
                return;
            }
            reached.push(&data.name);
            for constructor in &data.constructors {
                for (_, field_ty) in constructor.data_fields() {
                    reach(schema, field_ty, reached);
                }
            }
        }
        Ty::Primitive(_) | Ty::Variable(_) | Ty::Opaque(_) | Ty::Erased => {}
    }
}

/// What every generated module starts with, types and all.
const PRELUDE: &str = r#"use serde::{Deserialize, Serialize};

/// The type with no values.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Never {}

/// Instants and durations travel as whole milliseconds.
pub mod wire {
    use serde::{Deserialize, Deserializer, Serializer};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    pub fn millis(instant: &SystemTime) -> i64 {
        match instant.duration_since(UNIX_EPOCH) {
            Ok(after) => after.as_millis() as i64,
            Err(before) => -(before.duration().as_millis() as i64),
        }
    }

    pub fn from_millis(millis: i64) -> SystemTime {
        if millis >= 0 {
            UNIX_EPOCH + Duration::from_millis(millis as u64)
        } else {
            UNIX_EPOCH - Duration::from_millis(millis.unsigned_abs())
        }
    }

    pub mod instant {
        use super::*;
        pub fn serialize<S: Serializer>(instant: &SystemTime, serializer: S) -> Result<S::Ok, S::Error> {
            serializer.serialize_i64(millis(instant))
        }
        pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<SystemTime, D::Error> {
            Ok(from_millis(i64::deserialize(deserializer)?))
        }
    }

    pub mod optional_instant {
        use super::*;
        pub fn serialize<S: Serializer>(instant: &Option<SystemTime>, serializer: S) -> Result<S::Ok, S::Error> {
            match instant {
                Some(instant) => serializer.serialize_some(&millis(instant)),
                None => serializer.serialize_none(),
            }
        }
        pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<SystemTime>, D::Error> {
            Ok(Option::<i64>::deserialize(deserializer)?.map(from_millis))
        }
    }

    pub mod duration {
        use super::*;
        pub fn serialize<S: Serializer>(duration: &Duration, serializer: S) -> Result<S::Ok, S::Error> {
            serializer.serialize_u64(duration.as_millis() as u64)
        }
        pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Duration, D::Error> {
            Ok(Duration::from_millis(u64::deserialize(deserializer)?))
        }
    }
}

"#;

/// What a config's module needs besides the types.
const CONFIG_PRELUDE: &str = r#"use anyx_config::Written;

/// The `wire` modules for a time that says where it is written.
mod written_wire {
    use super::wire::{from_millis, millis};
    use anyx_config::Written;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::time::{Duration, SystemTime};

    pub mod instant {
        use super::*;
        pub fn serialize<S: Serializer>(instant: &Written<SystemTime>, serializer: S) -> Result<S::Ok, S::Error> {
            instant.as_ref().map(millis).serialize(serializer)
        }
        pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Written<SystemTime>, D::Error> {
            Ok(Written::<i64>::deserialize(deserializer)?.map(from_millis))
        }
    }

    pub mod optional_instant {
        use super::*;
        pub fn serialize<S: Serializer>(instant: &Written<Option<SystemTime>>, serializer: S) -> Result<S::Ok, S::Error> {
            instant.as_ref().map(|instant| instant.as_ref().map(millis)).serialize(serializer)
        }
        pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Written<Option<SystemTime>>, D::Error> {
            Ok(Written::<Option<i64>>::deserialize(deserializer)?.map(|instant| instant.map(from_millis)))
        }
    }

    pub mod duration {
        use super::*;
        pub fn serialize<S: Serializer>(duration: &Written<Duration>, serializer: S) -> Result<S::Ok, S::Error> {
            duration.as_ref().map(|duration| duration.as_millis() as u64).serialize(serializer)
        }
        pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Written<Duration>, D::Error> {
            Ok(Written::<u64>::deserialize(deserializer)?.map(Duration::from_millis))
        }
    }
}

"#;

/// What a server's module needs besides the types.
const SERVER_PRELUDE: &str = r#"use serde::de::DeserializeOwned;

fn decode<T: DeserializeOwned>(arguments: &serde_json::Value, name: &str) -> Result<T, String> {
    let value = arguments
        .get(name)
        .cloned()
        .ok_or_else(|| format!("missing argument `{name}`"))?;
    serde_json::from_value(value).map_err(|error| format!("argument `{name}`: {error}"))
}

"#;

fn ty(schema: &Schema, ty: &Ty, context: Context) -> String {
    match ty {
        Ty::Primitive(primitive) => match primitive {
            Primitive::Text => "String".into(),
            Primitive::Integer => "i64".into(),
            Primitive::Natural => "u64".into(),
            Primitive::Instant => "::std::time::SystemTime".into(),
            Primitive::Duration => "::std::time::Duration".into(),
            Primitive::Boolean => "bool".into(),
            Primitive::Nothing => "()".into(),
            Primitive::Never => "Never".into(),
        },
        Ty::List(item) if context == Context::Config => {
            format!("Vec<Written<{}>>", self::ty(schema, item, context))
        }
        Ty::List(item) => format!("Vec<{}>", self::ty(schema, item, context)),
        Ty::Optional(item) => format!("Option<{}>", self::ty(schema, item, context)),
        Ty::Data { name, arguments } => {
            let data = schema.data(name);
            let mut generics: Vec<String> = arguments
                .iter()
                .map(|argument| self::ty(schema, argument, context))
                .collect();
            generics.extend(
                data.opaque_fields
                    .iter()
                    .map(|opaque| opaque_ty(opaque, context)),
            );
            if generics.is_empty() {
                type_name(name)
            } else {
                format!("{}<{}>", type_name(name), generics.join(", "))
            }
        }
        Ty::Variable(name) => name.clone(),
        Ty::Opaque(name) => opaque_ty(name, context),
        Ty::Erased => "Erased".into(),
    }
}

fn opaque_ty(name: &str, context: Context) -> String {
    match context {
        Context::Definition | Context::Config => pascal_case(name),
        Context::Trait => format!("Self::{}", pascal_case(name)),
        Context::Compiled => format!("S::{}", pascal_case(name)),
    }
}

/// The `serde(with)` module a field of this type needs, if any.
fn wire(ty: &Ty) -> Option<&'static str> {
    match ty {
        Ty::Primitive(Primitive::Instant) => Some("wire::instant"),
        Ty::Primitive(Primitive::Duration) => Some("wire::duration"),
        Ty::Optional(item) if **item == Ty::Primitive(Primitive::Instant) => {
            Some("wire::optional_instant")
        }
        _ => None,
    }
}

/// Declares `data` as a Rust type. For a config, a field that is only
/// checked is left out; elsewhere it can't be spelled, so it is an error.
fn declare_type(
    schema: &Schema,
    out: &mut String,
    data: &crate::model::Data,
    config: bool,
) -> Result<(), Error> {
    for constructor in &data.constructors {
        for (field, field_ty) in constructor.fields() {
            if mentions_erased(field_ty) && !config {
                return Err(Error::new(format!(
                    "`{}`'s field `{field}` has a type that depends on another field's value, which Rust can't spell",
                    constructor.name
                )));
            }
        }
    }
    let mut generics = data.generics.clone();
    generics.extend(data.opaque_fields.iter().map(|opaque| pascal_case(opaque)));
    let generics = if generics.is_empty() {
        String::new()
    } else {
        format!("<{}>", generics.join(", "))
    };
    let serializable = data.opaque_fields.is_empty();
    let name = type_name(&data.name);
    let field = |out: &mut String, field: &str, field_ty: &Ty, public: bool| {
        if let Some(doc) = schema.field_doc(&data.name, field) {
            out.push_str(&doc_lines(doc, "    "));
        }
        if serializable {
            let _ = write!(out, "    #[serde(rename = {}", quoted(&field_name(field)));
            if let Some(module) = wire(field_ty) {
                let module = if config {
                    format!("written_{module}")
                } else {
                    module.to_owned()
                };
                let _ = write!(out, ", with = {}", quoted(&module));
            }
            out.push_str(")]\n");
        }
        let context = if config {
            Context::Config
        } else {
            Context::Definition
        };
        let mut spelled = ty(schema, field_ty, context);
        if recursive(&data.name, field_ty) {
            spelled = format!("Box<{spelled}>");
        }
        if config {
            spelled = format!("Written<{spelled}>");
        }
        let _ = writeln!(
            out,
            "    {}{}: {spelled},",
            if public { "pub " } else { "" },
            snake_case(field),
        );
    };
    match schema.doc(&data.name) {
        Some(doc) => out.push_str(&doc_lines(doc, "")),
        None => {
            let _ = writeln!(out, "/// `{}`.", data.name);
        }
    }
    if serializable {
        out.push_str("#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]\n");
    } else {
        out.push_str("#[derive(Clone, Debug, PartialEq)]\n");
    }
    if let [constructor] = data.constructors.as_slice() {
        if serializable && !data.record {
            let _ = writeln!(
                out,
                "#[serde(tag = \"kind\", rename = {})]",
                quoted(&constructor.kind())
            );
        }
        let _ = writeln!(out, "pub struct {name}{generics} {{");
        for (field_name, field_ty) in fields_of(constructor, config) {
            field(out, field_name, field_ty, true);
        }
        out.push_str("}\n\n");
        return Ok(());
    }
    if serializable {
        out.push_str("#[serde(tag = \"kind\")]\n");
    }
    let _ = writeln!(out, "pub enum {name}{generics} {{");
    for constructor in &data.constructors {
        if let Some(doc) = schema.doc(&constructor.name) {
            out.push_str(&doc_lines(doc, "    "));
        }
        if serializable {
            let _ = writeln!(
                out,
                "    #[serde(rename = {})]",
                quoted(&constructor.kind())
            );
        }
        let fields: Vec<_> = fields_of(constructor, config).collect();
        if fields.is_empty() {
            let _ = writeln!(out, "    {},", constructor.variant());
            continue;
        }
        let _ = writeln!(out, "    {} {{", constructor.variant());
        for (field_name, field_ty) in fields {
            let mut inner = String::new();
            field(&mut inner, field_name, field_ty, false);
            for line in inner.lines() {
                let _ = writeln!(out, "    {line}");
            }
        }
        out.push_str("    },\n");
    }
    out.push_str("}\n\n");
    Ok(())
}

/// A constructor's fields as Rust declares them: for a config, those its
/// value holds.
fn fields_of(
    constructor: &crate::model::Constructor,
    config: bool,
) -> Box<dyn Iterator<Item = (&str, &Ty)> + '_> {
    if config {
        Box::new(constructor.data_fields())
    } else {
        Box::new(constructor.fields())
    }
}

/// Whether a field of `data` holds a `data` without a `Vec` between, so
/// Rust needs a `Box` to give the type a size.
fn recursive(data: &str, field_ty: &Ty) -> bool {
    match field_ty {
        Ty::Data { name, arguments } => {
            name == data || arguments.iter().any(|argument| recursive(data, argument))
        }
        Ty::Optional(item) => recursive(data, item),
        _ => false,
    }
}

/// `doc` as Rust doc comments, one `///` line per line, each after `indent`.
fn doc_lines(doc: &str, indent: &str) -> String {
    doc.lines()
        .map(|line| {
            if line.is_empty() {
                format!("{indent}///\n")
            } else {
                format!("{indent}/// {line}\n")
            }
        })
        .collect()
}

/// One method per served function, or per constructor of a split one.
struct Method {
    name: String,
    parameters: Vec<(String, Ty)>,
    result: Ty,
    doc: String,
}

fn methods(schema: &Schema, function: &Function) -> Result<Vec<Method>, Error> {
    if let Some(served) = &function.served_cases {
        return Ok(served
            .cases
            .iter()
            .map(|case| Method {
                name: served_case_name(function, served.position, &case.constructor),
                parameters: case
                    .parameters
                    .iter()
                    .map(|(position, parameter_ty)| {
                        (
                            function.parameters[*position].name.clone(),
                            parameter_ty.clone(),
                        )
                    })
                    .collect(),
                result: case.result.clone(),
                doc: schema.doc(&function.name).map_or_else(
                    || format!("`{}` at `{}`.", function.name, case.constructor),
                    str::to_owned,
                ),
            })
            .collect());
    }
    let Some(split) = &function.split else {
        let mut parameters = Vec::new();
        for (position, parameter) in function.parameters.iter().enumerate() {
            if !parameter.erased {
                parameters.push((
                    parameter.name.clone(),
                    schema.erased_ty(function, Some(position))?,
                ));
            }
        }
        return Ok(vec![Method {
            name: snake_case(&function.name),
            parameters,
            result: schema.erased_ty(function, None)?,
            doc: schema
                .doc(&function.name)
                .map_or_else(|| format!("`{}`.", function.name), str::to_owned),
        }]);
    };
    let only_split = schema
        .served()
        .filter(|served| served.split.is_some())
        .count()
        == 1;
    let mut methods = Vec::new();
    for case in &split.cases {
        let mut parameters = Vec::new();
        for (position, argument) in case.parameters.iter().enumerate() {
            match argument {
                Argument::Split => {
                    for (name, field_ty) in schema.constructor(&case.constructor).fields() {
                        parameters.push((name.to_string(), field_ty.clone()));
                    }
                }
                Argument::Collapsed { fields, .. } => parameters.extend(fields.iter().cloned()),
                Argument::Plain { ty, .. } => {
                    parameters.push((function.parameters[position].name.clone(), ty.clone()));
                }
                Argument::Erased | Argument::Solved(_) => {}
            }
        }
        methods.push(Method {
            name: if only_split {
                snake_case(&case.constructor)
            } else {
                format!(
                    "{}_{}",
                    snake_case(&function.name),
                    snake_case(&case.constructor)
                )
            },
            parameters,
            result: case.result.clone(),
            doc: schema.doc(&case.constructor).map_or_else(
                || format!("`{}` at `{}`.", function.name, case.constructor),
                str::to_owned,
            ),
        });
    }
    Ok(methods)
}

fn declare_server(schema: &Schema, out: &mut String, uses: &[Use]) -> Result<(), Error> {
    out.push_str(
        "/// The `SERVER` functions and types, which the server implements.\n\
         #[allow(async_fn_in_trait)]\npub trait Server {\n",
    );
    for data in &schema.datas {
        if data.opaque {
            let _ = writeln!(
                out,
                "    /// `{}`: its values never leave the server, which chooses how to hold them.\n    type {}: Clone;",
                data.name,
                type_name(&data.name)
            );
        }
    }
    for function in schema.served() {
        let methods = if function.per_use {
            uses.iter()
                .filter(|used| used.function == function.name)
                .map(|used| Method {
                    name: used.method.clone(),
                    parameters: used.parameters.clone(),
                    result: used.result.clone(),
                    doc: used.doc.clone(),
                })
                .collect()
        } else {
            methods(schema, function)?
        };
        for method in methods {
            if mentions_erased(&method.result)
                || method
                    .parameters
                    .iter()
                    .any(|(_, parameter_ty)| mentions_erased(parameter_ty))
            {
                return Err(Error::new(format!(
                    "`{}` is `SERVER`, so its type must be concrete, but its `{}` method's type depends on an argument",
                    function.name, method.name
                )));
            }
            let parameters: Vec<String> = unique(&method.parameters)
                .iter()
                .map(|(name, parameter_ty)| {
                    format!("{name}: {}", ty(schema, parameter_ty, Context::Trait))
                })
                .collect();
            out.push_str(&doc_lines(&method.doc, "    "));
            let _ = writeln!(
                out,
                "    async fn {}(&self{}{}) -> {};",
                method.name,
                if parameters.is_empty() { "" } else { ", " },
                parameters.join(", "),
                ty(schema, &method.result, Context::Trait)
            );
        }
    }
    out.push_str("}\n\n");
    Ok(())
}

/// A served case's method: the function's name with the split slot filled
/// by the constructor, `rows_of_files_where` for `rows of _ where _`.
fn served_case_name(function: &Function, position: usize, constructor: &str) -> String {
    let mut slot = 0;
    let words: Vec<&str> = function
        .name
        .split_whitespace()
        .map(|word| {
            if word != "_" {
                return word;
            }
            slot += 1;
            if slot - 1 == position {
                constructor
            } else {
                word
            }
        })
        .collect();
    snake_case(
        &words
            .into_iter()
            .filter(|word| *word != "_")
            .collect::<Vec<_>>()
            .join(" "),
    )
}

/// The function an entry compiles to at one constructor of its split
/// parameter: its name with that slot written as the constructor.
/// The words before its first slot, then the constructor's:
/// `serve sign in`.
fn entry_name(function: &Function, constructor: &str) -> String {
    let head = function
        .name
        .split_whitespace()
        .take_while(|word| *word != "_");
    let constructor = constructor.split_whitespace().filter(|word| *word != "_");
    snake_case(&head.chain(constructor).collect::<Vec<_>>().join(" "))
}

/// Spell names as distinct identifiers.
fn unique(parameters: &[(String, Ty)]) -> Vec<(String, Ty)> {
    let mut seen: Vec<String> = Vec::new();
    parameters
        .iter()
        .map(|(name, parameter_ty)| {
            let mut identifier = snake_case(name);
            while seen.contains(&identifier) {
                identifier.push('_');
            }
            seen.push(identifier.clone());
            (identifier, parameter_ty.clone())
        })
        .collect()
}

/// A pattern binding a constructor's fields to `bindings`, or ignoring them.
fn constructor_pattern(schema: &Schema, constructor: &str, bindings: Option<&[String]>) -> String {
    let constructor = schema.constructor(constructor);
    let data = schema.data(&constructor.data);
    let path = if data.constructors.len() == 1 {
        type_name(&data.name)
    } else {
        format!("{}::{}", type_name(&data.name), constructor.variant())
    };
    let fields: Vec<_> = constructor.fields().collect();
    match bindings {
        None if fields.is_empty() && data.constructors.len() > 1 => path,
        None => format!("{path} {{ .. }}"),
        Some(bindings) => {
            if fields.is_empty() && data.constructors.len() > 1 {
                return path;
            }
            let parts: Vec<String> = fields
                .iter()
                .zip(bindings)
                .map(|((field, _), binding)| format!("{}: {binding}", snake_case(field)))
                .collect();
            format!("{path} {{ {} }}", parts.join(", "))
        }
    }
}

/// The parameters a generated function takes: those not of `Type`.
fn compiled_parameters(schema: &Schema, function: &Function) -> Result<Vec<String>, Error> {
    let mut parameters = Vec::new();
    for (position, parameter) in function.parameters.iter().enumerate() {
        if !parameter.erased {
            parameters.push(format!(
                "{}: {}",
                local_name(position, &parameter.name),
                ty(
                    schema,
                    &schema.erased_ty(function, Some(position))?,
                    Context::Compiled
                )
            ));
        }
    }
    Ok(parameters)
}

fn local_name(position: usize, name: &str) -> String {
    format!("{}_{position}", snake_case(name).trim_start_matches("r#"))
}

/// Whether a function's types are concrete, so it compiles as written. A
/// function whose types depend on its arguments only runs specialized,
/// within an operation.
fn plain(schema: &Schema, function: &Function) -> Result<bool, Error> {
    // A call of the prelude's `_ <= _` is Rust's `<=`, as the kernel
    // computes it; its definition by recursion is never called.
    if arithmetic(&function.name).is_some() {
        return Ok(false);
    }
    // A `LAMBDA` has no compiled form yet, as the prelude's `_ includes _`.
    if function.kernel_body.as_ref().is_some_and(has_lambda) {
        return Ok(false);
    }
    let mut tys = vec![schema.erased_ty(function, None)?];
    for (position, parameter) in function.parameters.iter().enumerate() {
        if parameter.erased {
            return Ok(false);
        }
        tys.push(schema.erased_ty(function, Some(position))?);
    }
    Ok(tys.iter().all(|ty| schema.concrete(ty)))
}

fn declare_compiled(schema: &Schema, out: &mut String, function: &Function) -> Result<(), Error> {
    let body = function
        .body
        .as_ref()
        .expect("compiled functions have bodies");
    let result = schema.erased_ty(function, None)?;
    let mut compiler = Compiler {
        schema,
        locals: Vec::new(),
        next: 0,
        tail: true,
    };
    for (position, (binding, parameter)) in function
        .bindings
        .iter()
        .zip(&function.parameters)
        .enumerate()
    {
        compiler
            .locals
            .push((*binding, local_name(position, &parameter.name)));
    }
    let body = compiler
        .term(body)
        .map_err(|error| Error::new(format!("`{}`: {error}", function.name)))?;
    let _ = writeln!(
        out,
        "/// `{}`, as written in the schema.\n\
         #[allow(unused_variables, unreachable_patterns, unreachable_code, unused_parens)]\n\
         pub async fn {}<S: Server>(server: &S, {}) -> {} {{\n    {body}\n}}\n",
        function.name,
        snake_case(&function.name),
        compiled_parameters(schema, function)?.join(", "),
        ty(schema, &result, Context::Compiled)
    );
    Ok(())
}

struct Compiler<'schema> {
    schema: &'schema Schema,
    locals: Vec<(BindingIdentifier, String)>,
    next: usize,
    /// Whether the term being compiled is a value the function returns.
    tail: bool,
}

impl Compiler<'_> {
    fn bind(&mut self, binding: &lowering::Binding) -> String {
        self.next += 1;
        let name = format!(
            "{}_{}",
            snake_case(binding.name.as_deref().unwrap_or("value")).trim_start_matches("r#"),
            self.next
        );
        self.locals.push((binding.identifier, name.clone()));
        name
    }

    fn term(&mut self, term: &lowering::Term) -> Result<String, String> {
        // An ascription only told the checker the type.
        if let lowering::Term::Annotated { term, .. } = term {
            return self.term(term);
        }
        self.term_as_written(term)
    }

    /// A term inside another, whose value the function doesn't return as is.
    fn inner_term(&mut self, term: &lowering::Term) -> Result<String, String> {
        let tail = std::mem::replace(&mut self.tail, false);
        let compiled = self.term(term);
        self.tail = tail;
        compiled
    }

    fn term_as_written(&mut self, term: &lowering::Term) -> Result<String, String> {
        match term {
            lowering::Term::Local(identifier) => self
                .locals
                .iter()
                .rev()
                .find(|(bound, _)| bound == identifier)
                .map(|(_, name)| name.clone())
                .ok_or_else(|| "a local is out of scope".to_string()),
            lowering::Term::Global { name, kind } => self.call(name, *kind, &[]),
            lowering::Term::Apply {
                function,
                arguments,
            } => {
                let lowering::Term::Global { name, kind } = function.as_ref() else {
                    return Err("only calls of named functions are compiled".into());
                };
                self.call(name, *kind, arguments)
            }
            lowering::Term::Overloaded {
                id,
                name,
                candidates,
                arguments,
            } => {
                let chosen = self
                    .schema
                    .checker
                    .overload_choice(*id)
                    .ok_or_else(|| format!("a call of `{name}` wasn't checked"))?;
                let kind = candidates
                    .iter()
                    .find(|(candidate, _)| *candidate == chosen)
                    .map_or(GlobalKind::Function, |(_, kind)| *kind);
                self.call(&chosen, kind, arguments)
            }
            lowering::Term::Match { subject, cases } => {
                let subject = self.inner_term(subject)?;
                let mut arms = Vec::new();
                for case in cases {
                    let scope = self.locals.len();
                    let pattern = self.pattern(&case.pattern, false)?;
                    let result = self.term(&case.result)?;
                    self.locals.truncate(scope);
                    arms.push(format!("{pattern} => {{ {result} }}"));
                }
                // Rust checks a match that names every constructor is exhaustive.
                if !covers_every_constructor(self.schema, cases) {
                    arms.push("_ => unreachable!(\"the checker ruled this case out\")".into());
                }
                Ok(format!(
                    "match {subject} {{\n        {}\n    }}",
                    arms.join(",\n        ")
                ))
            }
            lowering::Term::Natural(number) => Ok(format!("{number}u64")),
            lowering::Term::Integer(number) => Ok(format!("{number}i64")),
            lowering::Term::Text(text) => Ok(format!("{text:?}.to_string()")),
            lowering::Term::List(items) => {
                let items = items
                    .iter()
                    .map(|item| self.inner_term(item))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(format!("vec![{}]", items.join(", ")))
            }
            lowering::Term::Record { id, entries } => {
                let layout = self
                    .schema
                    .checker
                    .record_layout(*id)
                    .ok_or_else(|| "a `{ }` value wasn't checked".to_string())?;
                let mut written = Vec::new();
                for slot in &layout.slots {
                    written.push(match slot {
                        kernel::RecordSlot::Entry { entry, value } => {
                            Some(self.inner_term(&entries[*entry].values[*value])?)
                        }
                        kernel::RecordSlot::Default(_) => None,
                    });
                }
                self.next += 1;
                record_value(self.schema, &layout, written, self.next)
            }
            _ => Err("only names, lists, calls, records and MATCH are compiled".into()),
        }
    }

    fn call(
        &mut self,
        name: &str,
        kind: GlobalKind,
        arguments: &[lowering::Term],
    ) -> Result<String, String> {
        match kind {
            GlobalKind::Constructor => {
                let constructor = self.schema.constructor(name);
                let mut values = Vec::new();
                for (position, argument) in arguments.iter().enumerate() {
                    if !constructor.erased(position) {
                        values.push(self.inner_term(argument)?);
                    }
                }
                Ok(construct(self.schema, name, &values))
            }
            GlobalKind::Function => {
                if let Some(operator) = arithmetic(name) {
                    let left = self.inner_term(&arguments[0])?;
                    let right = self.inner_term(&arguments[1])?;
                    return Ok(format!("({left} {operator} {right})"));
                }
                let function = self
                    .schema
                    .function(name)
                    .ok_or_else(|| format!("`{name}` computes a type, not a value"))?;
                if function.per_use {
                    return Err(format!(
                        "`{name}` is `SERVER` and its type depends on its arguments, so only an operation calls it"
                    ));
                }
                let mut values = Vec::new();
                for (argument, parameter) in arguments.iter().zip(&function.parameters) {
                    if !parameter.erased {
                        values.push(self.inner_term(argument)?);
                    }
                }
                let values = values.join(", ");
                let separator = if values.is_empty() { "" } else { ", " };
                let depends = function.split.is_some()
                    || function.served_cases.is_some()
                    || !plain(self.schema, function).map_err(|error| error.to_string())?;
                if depends {
                    return Err(format!(
                        "`{name}`'s type depends on its arguments, so only a `CALLABLE` function calls it, compiled for the arguments it gives"
                    ));
                }
                Ok(match &function.body {
                    None => format!("server.{}({values}).await", snake_case(name)),
                    Some(_) => format!("{}(server{separator}{values}).await", snake_case(name)),
                })
            }
            GlobalKind::Data => Err(format!("the type `{name}` is not a value")),
        }
    }

    fn pattern(&mut self, pattern: &lowering::Pattern, erased: bool) -> Result<String, String> {
        match pattern {
            lowering::Pattern::Binding(binding) => {
                let name = self.bind(binding);
                Ok(if erased { "_".into() } else { name })
            }
            lowering::Pattern::Record { id, entries, .. } => {
                let layout = self
                    .schema
                    .checker
                    .record_pattern_layout(*id)
                    .ok_or_else(|| "a record pattern wasn't checked".to_string())?;
                let constructor = self.schema.record_constructor(&layout.record_type)?;
                let mut slots = vec![None; Schema::record_slot_types(&layout.record_type).len()];
                let patterns = entries.iter().flat_map(|entry| &entry.values);
                for (pattern, slot) in patterns.zip(&layout.taken) {
                    let erased = record_erased(self.schema, constructor, *slot);
                    slots[*slot] = Some(self.pattern(pattern, erased)?);
                }
                Ok(record_pattern(self.schema, constructor, slots))
            }
            lowering::Pattern::Constructor {
                name: written,
                candidates,
                id,
                arguments,
            } => {
                // The constructor the checker found, for a name two types
                // declare.
                let name = &match id {
                    Some(id) => self
                        .schema
                        .checker
                        .overload_choice(*id)
                        .ok_or_else(|| format!("a pattern `{written}` wasn't checked"))?,
                    None => candidates[0].clone(),
                };
                let constructor = self.schema.constructor(name);
                let mut fields = Vec::new();
                for (position, argument) in arguments.iter().enumerate() {
                    let field = self.pattern(argument, constructor.erased(position))?;
                    if !constructor.erased(position) {
                        fields.push(field);
                    }
                }
                Ok(match prelude_constructor(name) {
                    Some(spelling) => {
                        spelling.replace("{}", fields.first().map_or("", String::as_str))
                    }
                    None => constructor_pattern(self.schema, name, Some(&fields)),
                })
            }
        }
    }
}

/// The kernel's built-in arithmetic, as a Rust operator.
fn arithmetic(name: &str) -> Option<&'static str> {
    match name {
        kernel::PLUS => Some("+"),
        kernel::TIMES => Some("*"),
        kernel::AT_MOST => Some("<="),
        _ => None,
    }
}

/// How the prelude's constructors are spelled in Rust.
fn prelude_constructor(name: &str) -> Option<&'static str> {
    Some(match name {
        "nothing of _" => "None",
        "something of _ is _" => "Some({})",
        "true" => "true",
        "false" => "false",
        "nothing" => "()",
        // The prelude's time types are Rust's.
        "duration _" => "::std::time::Duration::from_millis({})",
        "instant _" => "wire::from_millis({})",
        _ => return None,
    })
}

fn construct(schema: &Schema, name: &str, values: &[String]) -> String {
    if let Some(spelling) = prelude_constructor(name) {
        return spelling.replace("{}", values.first().map_or("", String::as_str));
    }
    let constructor = schema.constructor(name);
    let data = schema.data(&constructor.data);
    let fields: Vec<String> = constructor
        .fields()
        .zip(values)
        .map(|((field, field_ty), value)| match field_ty {
            _ if recursive(&data.name, field_ty) => {
                format!("{}: Box::new({value})", snake_case(field))
            }
            _ => format!("{}: {value}", snake_case(field)),
        })
        .collect();
    if data.constructors.len() == 1 {
        format!("{} {{ {} }}", type_name(&data.name), fields.join(", "))
    } else if fields.is_empty() {
        format!("{}::{}", type_name(&data.name), constructor.variant())
    } else {
        format!(
            "{}::{} {{ {} }}",
            type_name(&data.name),
            constructor.variant(),
            fields.join(", ")
        )
    }
}

/// Whether a record's slot is of `Type`, which the generated code leaves out.
fn record_erased(schema: &Schema, constructor: &str, slot: usize) -> bool {
    prelude_constructor(constructor).is_none() && schema.constructor(constructor).erased(slot)
}

/// A record pattern: what each slot's pattern is, `_` for those not written.
fn record_pattern(schema: &Schema, constructor: &str, slots: Vec<Option<String>>) -> String {
    let fields: Vec<String> = slots
        .into_iter()
        .enumerate()
        .filter(|(slot, _)| !record_erased(schema, constructor, *slot))
        .map(|(_, pattern)| pattern.unwrap_or_else(|| "_".into()))
        .collect();
    match prelude_constructor(constructor) {
        Some(spelling) => spelling.replace("{}", fields.first().map_or("_", String::as_str)),
        None => constructor_pattern(schema, constructor, Some(&fields)),
    }
}

/// A checked `{ }` value: each slot's value as written, or `None` where the
/// field's default fills it. A default naming an earlier field reads it
/// from a binding, so then every slot is bound first; `unique` keeps those
/// bindings' names apart.
fn record_value(
    schema: &Schema,
    layout: &kernel::RecordLayout,
    written: Vec<Option<String>>,
    unique: usize,
) -> Result<String, String> {
    let constructor = schema.record_constructor(&layout.record_type)?;
    let types = Schema::record_slot_types(&layout.record_type);
    let bound = layout.slots.iter().any(
        |slot| matches!(slot, kernel::RecordSlot::Default(default) if mentions_local(default)),
    );
    let mut names = Vec::new();
    let mut lets = String::new();
    let mut values = Vec::new();
    for (position, (slot, written)) in layout.slots.iter().zip(written).enumerate() {
        let value = match (slot, written) {
            (_, Some(written)) => written,
            (kernel::RecordSlot::Default(default), None) => {
                default_value(schema, default, Some(types[position]), &names)?
            }
            (kernel::RecordSlot::Entry { .. }, None) => {
                return Err("a record's entry wasn't compiled".into());
            }
        };
        let value = if bound {
            let name = format!("field_{position}_{unique}");
            let _ = write!(lets, "let {name} = {value}; ");
            names.push(name.clone());
            format!("{name}.clone()")
        } else {
            value
        };
        if !record_erased(schema, constructor, position) {
            values.push(value);
        }
    }
    let made = construct(schema, constructor, &values);
    Ok(if bound {
        format!("{{ {lets}{made} }}")
    } else {
        made
    })
}

/// Whether a kernel term builds a function value, `LAMBDA _ = _`.
fn has_lambda(term: &Term) -> bool {
    match term {
        Term::Function { .. } => true,
        Term::Apply {
            function,
            arguments,
        } => has_lambda(function) || arguments.iter().any(has_lambda),
        Term::Overloaded { arguments, .. } => arguments.iter().any(has_lambda),
        Term::List(items) | Term::Fields(items) => items.iter().any(has_lambda),
        Term::Match { subject, cases } => {
            has_lambda(subject) || cases.iter().any(|case| has_lambda(&case.result))
        }
        Term::Annotated { term, .. } => has_lambda(term),
        _ => false,
    }
}

/// Whether a kernel term names a local.
fn mentions_local(term: &Term) -> bool {
    match term {
        Term::Local(_) => true,
        Term::Apply {
            function,
            arguments,
        } => mentions_local(function) || arguments.iter().any(mentions_local),
        Term::List(items) | Term::Fields(items) => items.iter().any(mentions_local),
        _ => false,
    }
}

/// A field's default, normalized: a value built from constructors and
/// literals, naming the slots before its field by `earlier`.
fn default_value(
    schema: &Schema,
    term: &Term,
    ty: Option<&Term>,
    earlier: &[String],
) -> Result<String, String> {
    let unsupported = || "this default has no compiled form yet".to_string();
    match term {
        Term::Local(kernel::Index(index)) => earlier
            .get(earlier.len().wrapping_sub(1 + index))
            .map(|name| format!("{name}.clone()"))
            .ok_or_else(unsupported),
        Term::Natural(number) => Ok(format!("{number}u64")),
        Term::Integer(number) => Ok(format!("{number}i64")),
        Term::Text(text) => Ok(format!("{text:?}.to_string()")),
        Term::List(items) => {
            let item = ty.and_then(|ty| spine(ty).1.first().cloned());
            let items = items
                .iter()
                .map(|value| default_value(schema, value, item.as_ref(), earlier))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(format!("vec![{}]", items.join(", ")))
        }
        Term::Fields(values) => {
            let record_type = ty.ok_or_else(unsupported)?;
            let constructor = schema.record_constructor(record_type)?;
            let types = Schema::record_slot_types(record_type);
            let mut compiled = Vec::new();
            for (position, value) in values.iter().enumerate() {
                if !record_erased(schema, constructor, position) {
                    compiled.push(default_value(
                        schema,
                        value,
                        types.get(position).copied(),
                        earlier,
                    )?);
                }
            }
            Ok(construct(schema, constructor, &compiled))
        }
        Term::Global(_) | Term::Apply { .. } => {
            let (head, arguments) = spine(term);
            let Term::Global(kernel::Global {
                name,
                kind: GlobalKind::Constructor,
            }) = head
            else {
                return Err(unsupported());
            };
            if name == kernel::EMPTY_LIST {
                return Ok("Vec::new()".into());
            }
            let mut values = Vec::new();
            for (position, argument) in arguments.iter().enumerate() {
                let erased = match prelude_constructor(name) {
                    Some(_) => {
                        matches!(name.as_str(), "nothing of _" | "something of _ is _")
                            && position == 0
                    }
                    None => schema.constructor(name).erased(position),
                };
                if !erased {
                    values.push(default_value(schema, argument, None, earlier)?);
                }
            }
            Ok(construct(schema, name, &values))
        }
        _ => Err(unsupported()),
    }
}

fn declare_handle_request(schema: &Schema, out: &mut String) -> Result<(), Error> {
    let mut arms = String::new();
    let mut names = String::new();
    for function in schema.entries() {
        if let Some(operation) = &function.operation {
            let _ = writeln!(
                names,
                "        {} => Some({}.to_string()),",
                quoted(&function.name),
                quoted(&function.name)
            );
            let _ = writeln!(arms, "        {} => {{", quoted(&function.name));
            let mut values = Vec::new();
            for (position, parameter_ty) in &operation.parameters {
                let parameter = &function.parameters[*position];
                let local = local_name(*position, &parameter.name);
                let _ = writeln!(
                    arms,
                    "            let {local}: {} = decode(&arguments, {})?;",
                    ty(schema, parameter_ty, Context::Compiled),
                    quoted(&camel_case(&parameter.name))
                );
                values.push(local);
            }
            let separator = if values.is_empty() { "" } else { ", " };
            let _ = writeln!(
                arms,
                "            Ok(serde_json::to_value({}(server{separator}{}).await).expect(\"generated types serialize\"))\n        }}",
                snake_case(&function.name),
                values.join(", ")
            );
            continue;
        }
        let split = function.split.as_ref().expect("entries are split");
        let split_name = &function.parameters[split.position].name;
        let split_local = local_name(split.position, split_name);
        let _ = writeln!(
            names,
            "        {} => call.get(\"arguments\").and_then(|arguments| arguments.get({})).and_then(|value| value.get(\"kind\")).and_then(|kind| kind.as_str()).map(str::to_string),",
            quoted(&function.name),
            quoted(&camel_case(split_name))
        );
        let _ = writeln!(
            arms,
            "        {} => {{\n            let {split_local}: {} = decode(&arguments, {})?;\n            match {split_local} {{",
            quoted(&function.name),
            ty(
                schema,
                &schema.erased_ty(function, Some(split.position))?,
                Context::Compiled
            ),
            quoted(&camel_case(split_name))
        );
        for case in &split.cases {
            let mut fresh = 0;
            let mut next = || {
                fresh += 1;
                format!("field_{fresh}")
            };
            let split_bindings: Vec<String> = schema
                .constructor(&case.constructor)
                .fields()
                .map(|_| next())
                .collect();
            let _ = writeln!(
                arms,
                "                {} => {{",
                constructor_pattern(schema, &case.constructor, Some(&split_bindings))
            );
            let mut values = Vec::new();
            for (position, argument) in case.parameters.iter().enumerate() {
                let parameter = &function.parameters[position];
                let local = local_name(position, &parameter.name);
                match argument {
                    Argument::Erased | Argument::Solved(_) => continue,
                    Argument::Split => {
                        values.extend(split_bindings.iter().cloned());
                        continue;
                    }
                    Argument::Collapsed {
                        constructor,
                        fields,
                    } => {
                        let bindings: Vec<String> = fields.iter().map(|_| next()).collect();
                        let _ = writeln!(
                            arms,
                            "                    let {local}: {} = decode(&arguments, {})?;\n                    let {} = {local} else {{ return Err({}.to_string()); }};",
                            ty(
                                schema,
                                &schema.erased_ty(function, Some(position))?,
                                Context::Compiled
                            ),
                            quoted(&camel_case(&parameter.name)),
                            constructor_pattern(schema, constructor, Some(&bindings)),
                            quoted(&format!(
                                "`{}` doesn't fit `{}`",
                                parameter.name, case.constructor
                            ))
                        );
                        values.extend(bindings);
                        continue;
                    }
                    Argument::Plain { fitting, .. } => {
                        let _ = writeln!(
                            arms,
                            "                    let {local}: {} = decode(&arguments, {})?;",
                            ty(
                                schema,
                                &schema.erased_ty(function, Some(position))?,
                                Context::Compiled
                            ),
                            quoted(&camel_case(&parameter.name))
                        );
                        if let Some(fitting) = fitting {
                            let patterns: Vec<String> = fitting
                                .iter()
                                .map(|constructor| constructor_pattern(schema, constructor, None))
                                .collect();
                            let patterns = if patterns.is_empty() {
                                "_ if false".to_string()
                            } else {
                                patterns.join(" | ")
                            };
                            let _ = writeln!(
                                arms,
                                "                    if !matches!({local}, {patterns}) {{ return Err({}.to_string()); }}",
                                quoted(&format!(
                                    "`{}` doesn't fit `{}`",
                                    parameter.name, case.constructor
                                ))
                            );
                        }
                    }
                }
                values.push(local);
            }
            let _ = writeln!(
                arms,
                "                    Ok(serde_json::to_value({}(server{}{}).await).expect(\"generated types serialize\"))\n                }}",
                entry_name(function, &case.constructor),
                if values.is_empty() { "" } else { ", " },
                values.join(", ")
            );
        }
        arms.push_str("            }\n        }\n");
    }
    let _ = write!(
        out,
        r#"/// Answers a request: a JSON list of calls, each
/// `{{"function": <entry point>, "arguments": {{<parameter>: <value>}}}}`.
/// The answer lists each call's result, or
/// `{{"kind": "invalid request", "message": ...}}` for a call that doesn't
/// fit its entry point's types.
pub async fn handle_request<S: Server>(server: &S, body: &str) -> String {{
    let answers = match serde_json::from_str::<Vec<serde_json::Value>>(body) {{
        Ok(calls) => {{
            let mut answers = Vec::new();
            for call in &calls {{
                answers.push(match answer(server, call).await {{
                    Ok(value) => value,
                    Err(message) => serde_json::json!({{"kind": "invalid request", "message": message}}),
                }});
            }}
            answers
        }}
        Err(error) => vec![serde_json::json!({{"kind": "invalid request", "message": error.to_string()}})],
    }};
    serde_json::to_string(&answers).expect("JSON values serialize")
}}

/// The constructor each call of a request names, for logs.
pub fn called(body: &str) -> Vec<String> {{
    let calls: Vec<serde_json::Value> = serde_json::from_str(body).unwrap_or_default();
    calls
        .iter()
        .filter_map(|call| match call.get("function").and_then(|function| function.as_str())? {{
{names}            _ => None,
        }})
        .collect()
}}

#[allow(unused_variables, unreachable_patterns)]
async fn answer<S: Server>(server: &S, call: &serde_json::Value) -> Result<serde_json::Value, String> {{
    let function = call
        .get("function")
        .and_then(|function| function.as_str())
        .ok_or("a call names its `function`")?;
    let arguments = call.get("arguments").cloned().unwrap_or(serde_json::Value::Null);
    match function {{
{arms}        _ => Err(format!("no entry point is called `{{function}}`")),
    }}
}}
"#
    );
    Ok(())
}

/// Operations, compiled from their normalized bodies. Normalizing fixes
/// every type a pick or a table decides, so what's left is concrete. A
/// recursive call that normalizing leaves, such as a walk over a list the
/// server returns, becomes a function specialized to the arguments known at
/// build time.
struct Operations<'schema> {
    schema: &'schema Schema,
    out: String,
    /// Each specialization: the function, its known arguments, and the
    /// generated name.
    specialized: Vec<(String, Vec<Option<Term>>, String)>,
    /// Each call of a `SERVER` function split per use.
    uses: Vec<Use>,
}

/// A server method for one use of a `SERVER` function: the arguments the
/// operation fixes, and the exact types they make.
struct Use {
    function: String,
    known: Vec<Option<Term>>,
    method: String,
    parameters: Vec<(String, Ty)>,
    result: Ty,
    doc: String,
}

/// The scope of a compiled kernel term: each local's Rust name, innermost
/// last, and whether the server may be called.
struct Locals {
    names: Vec<String>,
    asynchronous: bool,
    next: usize,
}

impl Locals {
    fn fresh(&mut self, name: &str) -> String {
        self.next += 1;
        format!("{name}_{}", self.next)
    }
}

impl Operations<'_> {
    fn operation(&mut self, function: &Function) -> Result<(), Error> {
        let failed = |error: String| Error::new(format!("`{}`: {error}", function.name));
        let operation = function.operation.as_ref().expect("an operation");
        let body = function
            .kernel_body
            .as_ref()
            .expect("an operation has a body");
        let depth = function.parameters.len();
        let parameters: Vec<Term> = (0..depth)
            .map(|level| Term::Local(kernel::Index(depth - 1 - level)))
            .collect();
        let normal = self
            .schema
            .checker
            .normalize_sequenced(body, &parameters, depth, self.served())
            .map_err(|error| failed(error.to_string()))?;
        let mut locals = Locals {
            names: Vec::new(),
            asynchronous: true,
            next: 0,
        };
        let mut parameters = Vec::new();
        for (position, parameter_ty) in &operation.parameters {
            let name = local_name(*position, &function.parameters[*position].name);
            parameters.push(format!(
                "{name}: {}",
                ty(self.schema, parameter_ty, Context::Compiled)
            ));
            locals.names.push(name);
        }
        let compiled = self.term(&normal, &mut locals).map_err(failed)?;
        let doc = self
            .schema
            .doc(&function.name)
            .map_or_else(|| format!("`{}`.", function.name), str::to_owned);
        let _ = writeln!(
            self.out,
            "{}#[allow(unused_variables, unreachable_patterns, unused_parens, clippy::redundant_clone)]\n\
             pub async fn {}<S: Server>(server: &S, {}) -> {} {{\n    {compiled}\n}}\n",
            doc_lines(&doc, ""),
            snake_case(&function.name),
            parameters.join(", "),
            ty(self.schema, &operation.result, Context::Compiled)
        );
        Ok(())
    }

    fn term(&mut self, term: &Term, locals: &mut Locals) -> Result<String, String> {
        match term {
            Term::Local(kernel::Index(index)) => locals
                .names
                .get(locals.names.len().wrapping_sub(1 + index))
                .map(|name| format!("{name}.clone()"))
                .ok_or_else(|| "a local is out of scope".to_string()),
            Term::Text(text) => Ok(format!("{text:?}.to_string()")),
            Term::Natural(number) => Ok(format!("{number}u64")),
            Term::Integer(number) => Ok(format!("{number}i64")),
            Term::List(items) => {
                let items = items
                    .iter()
                    .map(|item| self.term(item, locals))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(format!("vec![{}]", items.join(", ")))
            }
            Term::Annotated { term, .. } => self.term(term, locals),
            Term::Global(_) | Term::Apply { .. } => {
                let (head, arguments) = spine(term);
                let Term::Global(kernel::Global { name, kind }) = head else {
                    return Err("only calls of named functions are compiled".into());
                };
                match kind {
                    GlobalKind::Constructor => self.construct(name, &arguments, locals),
                    GlobalKind::Function => self.call(name, &arguments, locals),
                    GlobalKind::Data => Err(format!("the type `{name}` is not a value")),
                }
            }
            Term::Match { subject, cases } => self.matching(subject, cases, locals),
            Term::Record { id, entries } => {
                let layout = self
                    .schema
                    .checker
                    .record_layout(*id)
                    .ok_or_else(|| "a `{ }` value wasn't checked".to_string())?;
                let mut written = Vec::new();
                for slot in &layout.slots {
                    written.push(match slot {
                        kernel::RecordSlot::Entry { entry, value } => {
                            Some(self.term(&entries[*entry].values[*value], locals)?)
                        }
                        kernel::RecordSlot::Default(_) => None,
                    });
                }
                locals.next += 1;
                record_value(self.schema, &layout, written, locals.next)
            }
            _ => Err("this term has no compiled form".into()),
        }
    }

    fn construct(
        &mut self,
        name: &str,
        arguments: &[Term],
        locals: &mut Locals,
    ) -> Result<String, String> {
        if name == kernel::EMPTY_LIST {
            return Ok("Vec::new()".into());
        }
        if name == kernel::LIST_CELL {
            let first = self.term(&arguments[1], locals)?;
            let rest = self.term(&arguments[2], locals)?;
            return Ok(format!(
                "{{ let mut list = vec![{first}]; list.extend({rest}); list }}"
            ));
        }
        let mut values = Vec::new();
        let erased = |position: usize| match prelude_constructor(name) {
            // The prelude's constructors take their type first.
            Some(_) => matches!(name, "nothing of _" | "something of _ is _") && position == 0,
            None => self.schema.constructor(name).erased(position),
        };
        for (position, argument) in arguments.iter().enumerate() {
            if !erased(position) {
                values.push(self.term(argument, locals)?);
            }
        }
        Ok(construct(self.schema, name, &values))
    }

    fn call(
        &mut self,
        name: &str,
        arguments: &[Term],
        locals: &mut Locals,
    ) -> Result<String, String> {
        if let Some(operator) = arithmetic(name) {
            let left = self.term(&arguments[0], locals)?;
            let right = self.term(&arguments[1], locals)?;
            return Ok(format!("({left} {operator} {right})"));
        }
        let function = self
            .schema
            .function(name)
            .ok_or_else(|| format!("`{name}` computes a type, not a value"))?;
        if function.body.is_none() {
            if !locals.asynchronous {
                return Err(format!(
                    "`{name}` is `SERVER`, which a recursive function can't call yet"
                ));
            }
            if function.per_use {
                return self.use_served(function, arguments, locals);
            }
            if let Some(split) = &function.split {
                return self.call_split(function, split, arguments, locals);
            }
            let mut method = snake_case(name);
            let mut skip = None;
            if let Some(served) = &function.served_cases {
                let (head, _) = spine(&arguments[served.position]);
                let Term::Global(kernel::Global {
                    name: constructor, ..
                }) = head
                else {
                    return Err(format!(
                        "`{name}` needs its `{}` known when the client is built",
                        function.parameters[served.position].name
                    ));
                };
                method = served_case_name(function, served.position, constructor);
                skip = Some(served.position);
            }
            let mut values = Vec::new();
            for (position, (argument, parameter)) in
                arguments.iter().zip(&function.parameters).enumerate()
            {
                if !parameter.erased && Some(position) != skip {
                    values.push(self.term(argument, locals)?);
                }
            }
            return Ok(format!("server.{method}({}).await", values.join(", ")));
        }
        self.specialize(function, arguments, locals)
    }

    /// The `SERVER` functions, by parameter count, whose calls normalizing
    /// binds once each.
    fn served(&self) -> HashMap<String, usize> {
        self.schema
            .served()
            .map(|function| (function.name.clone(), function.parameters.len()))
            .collect()
    }

    /// A call of a split `SERVER` function at a known constructor: its
    /// method for that constructor, with the constructor's fields.
    fn call_split(
        &mut self,
        function: &Function,
        split: &crate::model::Split,
        arguments: &[Term],
        locals: &mut Locals,
    ) -> Result<String, String> {
        let known = |position: usize| -> Result<(String, Vec<Term>), String> {
            let (head, fields) = spine(&arguments[position]);
            match head {
                Term::Global(kernel::Global {
                    name,
                    kind: GlobalKind::Constructor,
                }) => Ok((name.clone(), fields)),
                _ => Err(format!(
                    "`{}` needs its `{}` known here, to pick its method",
                    function.name, function.parameters[position].name
                )),
            }
        };
        let (constructor, _) = known(split.position)?;
        let methods = methods(self.schema, function).map_err(|error| error.message)?;
        let (case, method) = split
            .cases
            .iter()
            .zip(&methods)
            .find(|(case, _)| case.constructor == constructor)
            .ok_or_else(|| format!("`{constructor}` has no method"))?;
        let mut values = Vec::new();
        for (position, argument) in case.parameters.iter().enumerate() {
            match argument {
                Argument::Split | Argument::Collapsed { .. } => {
                    let (given, fields) = known(position)?;
                    let schema_constructor = self.schema.constructor(&given);
                    for (index, field) in fields.iter().enumerate() {
                        if !schema_constructor.erased(index) {
                            values.push(self.term(field, locals)?);
                        }
                    }
                }
                Argument::Plain { .. } => values.push(self.term(&arguments[position], locals)?),
                Argument::Erased | Argument::Solved(_) => {}
            }
        }
        Ok(format!(
            "server.{}({}).await",
            method.name,
            values.join(", ")
        ))
    }

    /// A `CALLABLE` function split on an indexed family, as `serve` on
    /// `endpoint`: one function per constructor, compiled from the body
    /// normalized with it, so every type is concrete.
    fn entry(&mut self, function: &Function) -> Result<(), Error> {
        let split = function.split.as_ref().expect("a split entry");
        let body = function.kernel_body.as_ref().expect("an entry has a body");
        for case in &split.cases {
            let failed = |error: String| {
                Error::new(format!(
                    "`{}` at `{}`: {error}",
                    function.name, case.constructor
                ))
            };
            let refuse = |what: &str| {
                failed(format!(
                    "it is `CALLABLE`, so its types must be concrete once `{}` is fixed, but {what} isn't",
                    function.parameters[split.position].name
                ))
            };
            // Each parameter becomes a constructor of new locals, a new
            // local, or a value the constructor fixes.
            enum Slot {
                Constructor(String, usize, usize),
                Local(usize),
                Closed(Term),
            }
            let mut names = Vec::new();
            let mut parameters = Vec::new();
            let mut slots = Vec::new();
            for (position, argument) in case.parameters.iter().enumerate() {
                let parameter = &function.parameters[position];
                match argument {
                    Argument::Split | Argument::Collapsed { .. } => {
                        let constructor = match argument {
                            Argument::Collapsed { constructor, .. } => constructor,
                            _ => &case.constructor,
                        };
                        let mut tys: Vec<Ty> = match argument {
                            Argument::Collapsed { fields, .. } => {
                                fields.iter().map(|(_, ty)| ty.clone()).collect()
                            }
                            _ => self
                                .schema
                                .constructor(constructor)
                                .fields()
                                .map(|(_, ty)| ty.clone())
                                .collect(),
                        };
                        tys.reverse();
                        let first = names.len();
                        for binder in &self.schema.constructor(constructor).binders {
                            let name = local_name(names.len(), &binder.name);
                            if binder.ty.is_some() {
                                let field_ty = tys.pop().expect("a type per field");
                                if !self.schema.concrete(&field_ty) {
                                    return Err(refuse(&format!("`{}`", binder.name)));
                                }
                                parameters.push(format!(
                                    "{name}: {}",
                                    ty(self.schema, &field_ty, Context::Compiled)
                                ));
                            }
                            names.push(name);
                        }
                        slots.push(Slot::Constructor(
                            constructor.clone(),
                            first,
                            names.len() - first,
                        ));
                    }
                    Argument::Plain {
                        ty: parameter_ty, ..
                    } => {
                        if !self.schema.concrete(parameter_ty) {
                            return Err(refuse(&format!("`{}`", parameter.name)));
                        }
                        let name = local_name(names.len(), &parameter.name);
                        parameters.push(format!(
                            "{name}: {}",
                            ty(self.schema, parameter_ty, Context::Compiled)
                        ));
                        slots.push(Slot::Local(names.len()));
                        names.push(name);
                    }
                    Argument::Solved(value) => slots.push(Slot::Closed(value.clone())),
                    Argument::Erased => slots.push(Slot::Closed(
                        case.solved[position]
                            .clone()
                            .ok_or_else(|| refuse(&format!("`{}`", parameter.name)))?,
                    )),
                }
            }
            if !self.schema.concrete(&case.result) {
                return Err(refuse("its result"));
            }
            let depth = names.len();
            let local = |level: usize| Term::Local(kernel::Index(depth - 1 - level));
            let environment: Vec<Term> = slots
                .into_iter()
                .map(|slot| match slot {
                    Slot::Constructor(name, first, count) => {
                        let constructor = Term::Global(kernel::Global {
                            name,
                            kind: GlobalKind::Constructor,
                        });
                        if count == 0 {
                            constructor
                        } else {
                            Term::Apply {
                                function: Box::new(constructor),
                                arguments: (first..first + count).map(local).collect(),
                            }
                        }
                    }
                    Slot::Local(level) => local(level),
                    Slot::Closed(term) => term,
                })
                .collect();
            let normal = self
                .schema
                .checker
                .normalize_sequenced(body, &environment, depth, self.served())
                .map_err(|error| failed(error.to_string()))?;
            let mut locals = Locals {
                names,
                asynchronous: true,
                next: 0,
            };
            let compiled = self.term(&normal, &mut locals).map_err(failed)?;
            let doc = self.schema.doc(&case.constructor).map_or_else(
                || format!("`{}` at `{}`.", function.name, case.constructor),
                str::to_owned,
            );
            let _ = writeln!(
                self.out,
                "{}#[allow(unused_variables, unreachable_patterns, unused_parens, clippy::redundant_clone)]\n\
                 pub async fn {}<S: Server>(server: &S{}{}) -> {} {{\n    {compiled}\n}}\n",
                doc_lines(&doc, ""),
                entry_name(function, &case.constructor),
                if parameters.is_empty() { "" } else { ", " },
                parameters.join(", "),
                ty(self.schema, &case.result, Context::Compiled)
            );
        }
        Ok(())
    }

    /// A call of a `SERVER` function split per use: the arguments known
    /// when the client is built name the method and fix its types.
    fn use_served(
        &mut self,
        function: &Function,
        arguments: &[Term],
        locals: &mut Locals,
    ) -> Result<String, String> {
        let known: Vec<Option<Term>> = arguments
            .iter()
            .map(|argument| (closed(argument) && !self.serves(argument)).then(|| argument.clone()))
            .collect();
        let mut values = Vec::new();
        for (argument, given) in arguments.iter().zip(&known) {
            if given.is_none() {
                values.push(self.term(argument, locals)?);
            }
        }
        let call = |method: &str| format!("server.{method}({}).await", values.join(", "));
        if let Some(used) = self
            .uses
            .iter()
            .find(|used| used.function == function.name && used.known == known)
        {
            return Ok(call(&used.method));
        }
        let refuse = |name: &str| {
            format!(
                "`{}` is `SERVER`, so its type must be concrete, but this call doesn't fix its `{name}`",
                function.name
            )
        };
        let checker = &self.schema.checker;
        let mut parameters = Vec::new();
        for (position, parameter) in function.parameters.iter().enumerate() {
            if known[position].is_some() {
                continue;
            }
            if parameter.erased {
                return Err(refuse(&parameter.name));
            }
            let normal = checker
                .normalize_in(&parameter.kernel_type, &known[..position])
                .map_err(|error| error.to_string())?;
            let ty = self
                .schema
                .spell(&normal, position)
                .ok()
                .filter(|ty| self.schema.concrete(ty))
                .ok_or_else(|| refuse(&parameter.name))?;
            parameters.push((parameter.name.clone(), ty));
        }
        let result = checker
            .normalize_in(&function.result, &known)
            .map_err(|error| error.to_string())?;
        let result = self
            .schema
            .spell(&result, known.len())
            .ok()
            .filter(|ty| self.schema.concrete(ty))
            .ok_or_else(|| {
                let unknown = function
                    .parameters
                    .iter()
                    .zip(&known)
                    .find(|(_, given)| given.is_none())
                    .map_or("arguments", |(parameter, _)| parameter.name.as_str());
                refuse(unknown)
            })?;
        // The function's name, each fixed slot written as its argument:
        // `files picking (name then size then done)`.
        let mut slot = 0;
        let mut words = Vec::new();
        for word in function.name.split_whitespace() {
            if word != "_" {
                words.push(word.to_owned());
                continue;
            }
            if let Some(given) = &known[slot] {
                words.push(self.written(given));
            }
            slot += 1;
        }
        let method = snake_case(&words.join(" "));
        let doc = format!(
            "`{}` as an operation calls it: `{}`.",
            function.name,
            words.join(" ")
        );
        self.uses.push(Use {
            function: function.name.clone(),
            known,
            method: method.clone(),
            parameters,
            result,
            doc,
        });
        Ok(call(&method))
    }

    /// A closed value as written: `name then size then done`.
    fn written(&self, term: &Term) -> String {
        match term {
            Term::Text(text) => text.clone(),
            Term::Natural(number) => number.to_string(),
            Term::Integer(number) => number.to_string(),
            _ => {
                let (head, arguments) = spine(term);
                let Term::Global(kernel::Global {
                    name,
                    kind: GlobalKind::Constructor,
                }) = head
                else {
                    return String::new();
                };
                let constructor = self.schema.constructor(name);
                let mut slot = 0;
                let mut words = Vec::new();
                for word in constructor.written.split_whitespace() {
                    if word != "_" {
                        words.push(word.to_owned());
                        continue;
                    }
                    if !constructor.erased(slot) {
                        words.push(self.written(&arguments[slot]));
                    }
                    slot += 1;
                }
                words.join(" ")
            }
        }
    }

    /// A recursive call left by normalizing: a function of its unknown
    /// arguments, with the known ones fixed.
    fn specialize(
        &mut self,
        function: &Function,
        arguments: &[Term],
        locals: &mut Locals,
    ) -> Result<String, String> {
        let known: Vec<Option<Term>> = arguments
            .iter()
            .map(|argument| (closed(argument) && !self.serves(argument)).then(|| argument.clone()))
            .collect();
        let mut values = Vec::new();
        for (argument, given) in arguments.iter().zip(&known) {
            if given.is_none() {
                values.push(self.term(argument, locals)?);
            }
        }
        let call = |name: &str| format!("{name}({})", values.join(", "));
        if let Some((_, _, name)) = self
            .specialized
            .iter()
            .find(|(specialized, given, _)| *specialized == function.name && *given == known)
        {
            return Ok(call(name));
        }
        let name = format!(
            "{}_specialized_{}",
            snake_case(&function.name),
            self.specialized.len() + 1
        );
        self.specialized
            .push((function.name.clone(), known.clone(), name.clone()));
        let failed = |error: String| format!("`{}`, specialized: {error}", function.name);
        let checker = &self.schema.checker;
        let mut parameters = Vec::new();
        let mut scope = Locals {
            names: Vec::new(),
            asynchronous: false,
            next: 0,
        };
        for (position, parameter) in function.parameters.iter().enumerate() {
            let local = local_name(position, &parameter.name);
            if known[position].is_none() {
                if parameter.erased {
                    return Err(failed(format!("its type `{}` isn't known", parameter.name)));
                }
                let normal = checker
                    .normalize_in(&parameter.kernel_type, &known[..position])
                    .map_err(|error| failed(error.to_string()))?;
                let parameter_ty = self.schema.spell(&normal, position).map_err(failed)?;
                parameters.push(format!(
                    "{local}: {}",
                    ty(self.schema, &parameter_ty, Context::Compiled)
                ));
            }
            scope.names.push(local);
        }
        let result = checker
            .normalize_in(&function.result, &known)
            .map_err(|error| failed(error.to_string()))?;
        let result = self.schema.spell(&result, known.len()).map_err(failed)?;
        let body = checker
            .normalize_in(
                function.kernel_body.as_ref().expect("a bodied function"),
                &known,
            )
            .map_err(|error| failed(error.to_string()))?;
        let body = self.term(&body, &mut scope).map_err(failed)?;
        let _ = writeln!(
            self.out,
            "/// `{}`, specialized to what an operation fixes.\n\
             #[allow(unused_variables, unreachable_patterns, unused_parens, clippy::redundant_clone)]\n\
             fn {name}({}) -> {} {{\n    {body}\n}}\n",
            function.name,
            parameters.join(", "),
            ty(self.schema, &result, Context::Compiled)
        );
        Ok(call(&name))
    }

    /// Whether a term calls the server, and so isn't known at build time.
    fn serves(&self, term: &Term) -> bool {
        let (head, arguments) = spine(term);
        let served = matches!(head, Term::Global(kernel::Global { name, kind: GlobalKind::Function })
            if self.schema.function(name).is_some_and(|function| function.body.is_none()));
        served
            || arguments.iter().any(|argument| self.serves(argument))
            || matches!(term, Term::List(items) if items.iter().any(|item| self.serves(item)))
    }

    fn matching(
        &mut self,
        subject: &Term,
        cases: &[kernel::Case],
        locals: &mut Locals,
    ) -> Result<String, String> {
        let compiled = self.term(subject, locals)?;
        // `MATCH call WITH [WHEN x THEN ...]` binds a `SERVER` call's result.
        if let [
            kernel::Case {
                pattern: kernel::Pattern::Binding,
                result,
            },
        ] = cases
        {
            // The call is the result itself: no name needed.
            if matches!(result, Term::Local(kernel::Index(0))) {
                return Ok(compiled);
            }
            // Named after the server method it calls.
            let method = compiled
                .strip_prefix("server.")
                .and_then(|call| call.split('(').next())
                .unwrap_or("value");
            let name = locals.fresh(method);
            locals.names.push(name.clone());
            let result = self.term(result, locals);
            locals.names.pop();
            return Ok(format!(
                "{{
    let {name} = {compiled};
    {}
    }}",
                result?
            ));
        }
        let lists = cases.iter().any(|case| {
            matches!(&case.pattern, kernel::Pattern::Constructor { candidates, .. }
                if candidates.iter().any(|candidate| candidate == kernel::EMPTY_LIST || candidate == kernel::LIST_CELL))
        });
        let scope = locals.names.len();
        let mut arms = Vec::new();
        for case in cases {
            let pattern = if lists {
                self.list_pattern(&case.pattern, locals)?
            } else {
                self.pattern(&case.pattern, false, locals)?
            };
            let (pattern, setup) = pattern;
            let result = self.term(&case.result, locals)?;
            locals.names.truncate(scope);
            arms.push(format!("{pattern} => {{ {setup}{result} }}"));
        }
        // Rust checks a match that names every constructor is exhaustive.
        if lists || !self.covers(cases) {
            arms.push("_ => unreachable!(\"the checker ruled this case out\")".into());
        }
        let subject = if lists {
            format!("{compiled}.split_first()")
        } else {
            compiled
        };
        Ok(format!(
            "match {subject} {{\n        {}\n    }}",
            arms.join(",\n        ")
        ))
    }

    /// Whether the cases name every constructor of one data type, each with
    /// bindings for its fields, or one is a binding.
    fn covers(&self, cases: &[kernel::Case]) -> bool {
        let mut named = Vec::new();
        for case in cases {
            match &case.pattern {
                kernel::Pattern::Binding => return true,
                // A record has one constructor.
                kernel::Pattern::Record { entries, .. } => {
                    return kernel::Pattern::record_patterns(entries)
                        .all(|pattern| matches!(pattern, kernel::Pattern::Binding));
                }
                kernel::Pattern::Constructor {
                    candidates,
                    arguments,
                    ..
                } => {
                    if !arguments
                        .iter()
                        .all(|argument| matches!(argument, kernel::Pattern::Binding))
                    {
                        return false;
                    }
                    named.extend(candidates.iter().map(String::as_str));
                }
            }
        }
        self.schema.datas.iter().any(|data| {
            !data.constructors.is_empty()
                && data
                    .constructors
                    .iter()
                    .all(|constructor| named.contains(&constructor.name.as_str()))
        })
    }

    /// A list's case, matched on `split_first`: the pattern, and the
    /// bindings it needs owned.
    fn list_pattern(
        &mut self,
        pattern: &kernel::Pattern,
        locals: &mut Locals,
    ) -> Result<(String, String), String> {
        let kernel::Pattern::Constructor {
            candidates,
            arguments,
            ..
        } = pattern
        else {
            locals.names.push("_".into());
            return Ok(("_".into(), String::new()));
        };
        // The item type is the first binder of both constructors.
        locals.names.push("_".into());
        if candidates
            .iter()
            .any(|candidate| candidate == kernel::EMPTY_LIST)
        {
            return Ok(("None".into(), String::new()));
        }
        let mut names = Vec::new();
        for argument in &arguments[1..] {
            if !matches!(argument, kernel::Pattern::Binding) {
                return Err("a list's case binds its first item and the rest".into());
            }
            let name = locals.fresh("item");
            locals.names.push(name.clone());
            names.push(name);
        }
        let (first, rest) = (&names[0], &names[1]);
        Ok((
            format!("Some(({first}, {rest}))"),
            format!("let {first} = {first}.clone(); let {rest} = {rest}.to_vec(); "),
        ))
    }

    fn pattern(
        &mut self,
        pattern: &kernel::Pattern,
        erased: bool,
        locals: &mut Locals,
    ) -> Result<(String, String), String> {
        match pattern {
            kernel::Pattern::Binding => {
                let name = locals.fresh("value");
                locals.names.push(name.clone());
                Ok((if erased { "_".into() } else { name }, String::new()))
            }
            kernel::Pattern::Record { id, entries, .. } => {
                let layout = self
                    .schema
                    .checker
                    .record_pattern_layout(*id)
                    .ok_or_else(|| "a record pattern wasn't checked".to_string())?;
                let constructor = self.schema.record_constructor(&layout.record_type)?;
                let mut slots = vec![None; Schema::record_slot_types(&layout.record_type).len()];
                let mut setup = String::new();
                // In the order written, which is the order they bind.
                for (pattern, slot) in kernel::Pattern::record_patterns(entries).zip(&layout.taken)
                {
                    let erased = record_erased(self.schema, constructor, *slot);
                    let (field, inner) = self.pattern(pattern, erased, locals)?;
                    setup.push_str(&inner);
                    slots[*slot] = Some(field);
                }
                Ok((record_pattern(self.schema, constructor, slots), setup))
            }
            kernel::Pattern::Constructor {
                name: written,
                candidates,
                id,
                arguments,
            } => {
                let name = &match id {
                    Some(id) => self
                        .schema
                        .checker
                        .overload_choice(*id)
                        .ok_or_else(|| format!("a pattern `{written}` wasn't checked"))?,
                    None => candidates[0].clone(),
                };
                let mut fields = Vec::new();
                let mut setup = String::new();
                for (position, argument) in arguments.iter().enumerate() {
                    let erased = match prelude_constructor(name) {
                        Some(_) => {
                            matches!(name.as_str(), "nothing of _" | "something of _ is _")
                                && position == 0
                        }
                        None => self.schema.constructor(name).erased(position),
                    };
                    let (field, inner) = self.pattern(argument, erased, locals)?;
                    setup.push_str(&inner);
                    if !erased {
                        fields.push(field);
                    }
                }
                Ok((
                    match prelude_constructor(name) {
                        Some(spelling) => {
                            spelling.replace("{}", fields.first().map_or("", String::as_str))
                        }
                        None => constructor_pattern(self.schema, name, Some(&fields)),
                    },
                    setup,
                ))
            }
        }
    }
}

fn closed(term: &Term) -> bool {
    match term {
        Term::Local(_) => false,
        Term::Apply {
            function,
            arguments,
        } => closed(function) && arguments.iter().all(closed),
        Term::List(items) => items.iter().all(closed),
        Term::FunctionType {
            parameter_type,
            result,
            ..
        } => closed(parameter_type) && closed(result),
        Term::Annotated { term, r#type } => closed(term) && closed(r#type),
        Term::Function { .. } | Term::Match { .. } => false,
        _ => true,
    }
}

/// Whether `cases` take every value apart with no nested pattern: one binds
/// any value, or together they name each constructor of a data type.
fn covers_every_constructor(schema: &Schema, cases: &[lowering::Case]) -> bool {
    let mut named = Vec::new();
    for case in cases {
        match &case.pattern {
            lowering::Pattern::Binding(_) => return true,
            // A record has one constructor.
            lowering::Pattern::Record { entries, .. } => {
                return entries
                    .iter()
                    .flat_map(|entry| &entry.values)
                    .all(|pattern| matches!(pattern, lowering::Pattern::Binding(_)));
            }
            lowering::Pattern::Constructor {
                candidates,
                arguments,
                ..
            } => {
                if !arguments
                    .iter()
                    .all(|argument| matches!(argument, lowering::Pattern::Binding(_)))
                {
                    return false;
                }
                named.extend(candidates.iter().map(String::as_str));
            }
        }
    }
    schema.datas.iter().any(|data| {
        !data.constructors.is_empty()
            && data
                .constructors
                .iter()
                .all(|constructor| named.contains(&constructor.name.as_str()))
    })
}
