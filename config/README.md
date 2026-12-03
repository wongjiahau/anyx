# anyx config

Data and configuration files written in anyx, checked against a schema that
is itself an anyx config file, as JSON Schema is JSON. `schema.anyx` is the
schema of schemas, and it checks itself.

```
anyx-config SCHEMA [FILE]    # checks FILE against SCHEMA, or SCHEMA alone
```

## Values

| Written | Is |
|---|---|
| `"web"`, `"""…"""`, `# line` | text: quoted, raw or line strings |
| `8080`, `-1`, `0.5` | a number |
| `[a, b]` | a list |
| `{ title "Demo", (3) workers }` | a record: comma-separated entries |
| `unless stopped`, `follows "M"` | a constructor of a variant, maybe with arguments |

A bare run is always a constructor, never text: `master` is not `"master"`.
So nothing is guessed from content, unlike YAML's `NO` read as `false`. Use
a constructor for a closed set of values, and text for an open one.

An entry's name is its words, with `_` for each argument, as in anyx calls:
`publishes 8080 as 80` fills the field `publishes _ as _`. An entry alone in
parentheses, as `(C major)`, is a value with no name: the field `_`.

## Schemas

A schema declares each field as it is used, with types in place of values:

```
{
    root ⁽Server,
    definitions [
        record (Server) [
            listens on (natural),
            (named ⁽text) is optional,
            (restarts ⁽Restart policy) defaults to ⁽restarts always,
        ],
        variant (Restart policy) [always, never, unless stopped],
    ],
}
```

- Types: `text`, `natural`, `integer`, `decimal`, `list of (Type)`, and the
  names a schema defines. `name`, `shape` and `value` are for schemas: a
  name of words only, a field written with types, and any value.
- `record (Name) [...]`: each field required, `(field) is optional`, or
  `(field) defaults to (entry)`. A default is an entry of its field.
- `variant (Name) [...]`: each case a constructor, written as it is used. A
  case alone in parentheses, as `(text)`, takes any value of its type.
- Fields, and cases, may share a name when their types tell them apart, as
  overloads do: `width (natural)` next to `width (text)`.

## Checking

- Each field, in order, takes the entry of its name; where fields share a
  name, the first entry whose values fit. An entry whose name no field has
  fills the first free field that is a value alone, as `(Part kind)` takes
  `notes`.
- A variant value takes the case of its name; failing that, a case that is
  a value alone.
- A missing required field, an entry left over, and a value of the wrong
  type are each reported with where it is.

## Example

`examples/poentaro.schema.anyx` describes a Poentaro score, after Poentaro's
`syntax.md`: its metadata, parts and sequence are config, and its notes
stay in their own notation, in a raw string. `examples/demo.poentaro.anyx`
is a score checked against it.

## Not yet

- References between values, such as `follows "M"` naming a declared part.
- A grammar for a text field, so the notes in `score` are checked too.
- Records written inline in a type, and unions of records.
- A field that is a value alone can't yet be optional or defaulted.
