# anyx config

Data and configuration files written in anyx. A schema is an anyx core
document: `DATA` and `RECORD` give the shapes, definitions the checks and
defaults, and `ROOT` names the type a config file holds. The core checks a
config file as one value of that type.

```
anyx-config SCHEMA [FILE]    # checks FILE against SCHEMA, or SCHEMA alone
```

## A schema

```
ROOT Server,

Server : Type = ⁽RECORD {
  listens on (port : Natural),
  (restarts : Restart policy = always restart),
},

DATA Restart policy WITH [always restart, never restart, restart unless stopped],
```

## A config file

```
listens on 8080,
(never restart),
```

When `ROOT` is a record, the file is its entries, one after another; the
braces around them, `{ listens on 8080, (never restart) }`, may be written
too. Otherwise the file is one value of the `ROOT` type.

It holds values only: literals (`"text"`, `8080`, `-1`), lists `[ ]`,
records `{ }`, and the schema's constructors. It calls no function, not even
one the schema declares, so a file means what it says, and reading it never
runs anything. A field left out takes its default, which the schema
computes.

A bare word is a constructor, never text: `master` is not `"master"`, so
nothing is guessed from content, unlike YAML's `NO` read as `false`. Use a
constructor for a closed set of values and text for an open one.

## Named or unnamed fields

A field is unnamed, written as its value alone in parentheses, only when the
value says by itself what it sets: its type is the record's only field of
that type, and each value reads as a whole phrase, as `(never restart)`,
`(bold)` or `(serif)` do.

Otherwise the field is named, and its words say what the value sets. A
generic value can't: `"Demo"` could be a title, a subtitle or an author,
`15 points` a row height or a margin, `hide` the resting parts or the
system dividers. The words may stand on either side of the value:

```
title (Text),
(Visibility) resting parts,
```

A field of one slot is bound by its words, `title` and `resting parts`;
name the binder, as in `(visibility : Visibility) resting parts`, only when
the words read poorly as one.

```
{ title "Demo", (hide) resting parts }
```

A `DATA` with one constructor that spells the setting's name, such as
`DATA Title WITH [title (text : Text)]` to be written `(title "Demo")`, is
a field name hidden in a type: name the field instead.

## Example

`examples/poentaro.schema.anyx` describes a Poentaro score, ported from
Poentaro's `crates/poentaro-grammar/poentaro.grammar.anyx`: its metadata,
parts, sequence and presets. Its notes stay in their own notation, in a raw
string. `examples/demo.poentaro.anyx` is a score checked against it.

What a `.poentaro` file changes to become this config:

| `.poentaro` | anyx config |
|---|---|
| `metadata { … }, parts [ … ], score """…"""` | the same entries, of one record: `metadata { … }, parts [ … ], score """…"""` |
| `metadata { title "X" }`, `lyrics style { … }` | records: `metadata { title "X" }`, `styles { lyrics { … } }` |
| `"Soprano 1" [S1]: notes { volume 80 % }` | `"Soprano 1" as "S1" (notes) with { volume (80 percent) }` |
| `follow [S1]`, `lyrics [S1, S2]` | `follow "S1"`, `lyrics ["S1", "S2"]` |
| `sound 41`, `sound chimera soprano` | `sound (violin)`, `sound (chimera soprano)` |
| `title = { font_size: 32, bold: yes, font_family: serif }` | `styles { title { font size (32 points), (bold), (serif) } }` |
| `row_height = 15`, `part_label_width_pt = 85` | `row height (15 points)`, `part label width (85 points)` |
| `range C3 to G4` | `range from "C3" to "G4"` |
| `directive row offset (0, -4)` | `directive row offset (0 by -4)` |
| `preset "P" { visible parts [A], hide resting parts no }` | `presets [preset "P" with { visible parts ["A"] } overriding { (show) resting parts }]` |
| `hide system dividers yes`, `merge duplicate measures across parts no` | `(hide) system dividers`, `(separate) duplicate measures across parts` |
| `Verse WITH [w] 2 ONLY [S]` | `play "Verse" { with lines ["w" line 2], (with only ["S"]) }` |

Abbreviations, labels and instruments become text, as open sets of values.
Metadata, each style, a part's options and a preset's settings are
records. Every setting has a default that leaves it unset (`unset`, `""`
or `[]`), so a preset's `overriding { … }` changes only the settings it
names. A record sets each setting once, so `title "A", title "B"` is
reported; the schema's constraints report a zero row height or font size.

## Constraints

A schema states a rule between values as a field the file never writes. The
rule lists what is wrong, each problem a constructor that reads as its
message:

```anyx
DATA Problem WITH [(name : Text) is not a part],
DATA (problems : List of (Problem)) are none WITH [obviously : ([]) are none],

Score : Type = ⁽RECORD {
  parts (parts : List of (Part) = []),
  sequence (sequence : List of (Sequence entry) = []),
  (checked : (wrong part names in (sequence) among (parts)) are none = obviously),
},
```

The field's type depends on the values before it, so its default is checked
against each file: `obviously` fits only when no problem is left. Otherwise
each one is reported as written:

```
score.anyx:1:1: "X" is not a part
```

The Poentaro schema checks that the sequence, the presets and the parts name
only declared parts, by display name or abbreviation, and that no volume is
over 100 percent.

## Reading a config in Rust

`anyx-core-generate SCHEMA --rust-config` prints a Rust module with the
types `ROOT` reaches and a `read` function:

```rust
let score: Score = poentaro::read(&source)?; // Err(Vec<anyx_config::Problem>)
```

`read` embeds the schema and checks the file with the anyx core, as
`anyx-config` does, so a constraint only a dependent type states still
holds, and the problems are the same. Then it turns the checked value into
the generated types, in which each field and each list's item is a
`Written<T>`: it reads as the value, and its `place` says where the file
writes it, or is `None` for a default. A field that is only checked, such as `checked`
above, is left out of them, and so are the schema's functions: the checker
runs them. The crate using the module depends on `anyx-config`, `serde`
and `serde_json`. `config/tests/generated/poentaro.rs` is Poentaro's.

## Not yet

- Optional fields with no default: `title` defaults to `""`.
