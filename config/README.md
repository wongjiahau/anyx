# anyx config

Data and configuration files written in anyx. A schema is an anyx core
document: `DATA` and `RECORD` give the shapes, `FUNCTION` the checks and
defaults, and `ROOT` names the type a config file holds. The core checks a
config file as one value of that type.

```
anyx-config SCHEMA [FILE]    # checks FILE against SCHEMA, or SCHEMA alone
```

## A schema

```
ROOT Server,

RECORD Server WITH {
  listens on (port AS Natural),
  (restarts AS Restart policy) DEFAULT always restart,
},

DATA Restart policy WITH [always restart, never restart, restart unless stopped],
```

## A config file

```
{ listens on 8080, (never restart) }
```

It holds values only: literals (`"text"`, `8080`, `-1`), lists `[ ]`,
records `{ }`, and the schema's constructors. It calls no function, not even
one the schema declares, so a file means what it says, and reading it never
runs anything. A field left out takes its `DEFAULT`, which the schema
computes.

A bare word is a constructor, never text: `master` is not `"master"`, so
nothing is guessed from content, unlike YAML's `NO` read as `false`. Use a
constructor for a closed set of values and text for an open one.

## Example

`examples/poentaro.schema.anyx` describes a Poentaro score, ported from
Poentaro's `crates/poentaro-grammar/poentaro.grammar.anyx`: its metadata,
parts, sequence and presets. Its notes stay in their own notation, in a raw
string. `examples/demo.poentaro.anyx` is a score checked against it.

What a `.poentaro` file changes to become this config:

| `.poentaro` | anyx config |
|---|---|
| `metadata { … }, parts [ … ], score """…"""` | one record: `{ metadata [ … ], parts [ … ], score """…""" }` |
| `metadata { title "X" }`, `lyrics style { … }` | lists: `metadata [title "X"]`, `lyrics style [ … ]` |
| `"Soprano 1" [S1]: notes { volume 80 % }` | `"Soprano 1" as "S1" (notes) with [volume 80 percent]` |
| `follow [S1]`, `lyrics [S1, S2]` | `follow "S1"`, `lyrics ["S1", "S2"]` |
| `sound 41`, `sound chimera soprano` | `program 41`, `voice "chimera soprano"` |
| `range C3 to G4` | `range from "C3" to "G4"` |
| `directive row offset (0, -4)` | `directive row offset 0 -4` |
| `preset "P" { visible parts [A], hide resting parts no }` | `presets [preset "P" with [visible parts ["A"]] overriding [hide resting parts no]]` |
| `Verse WITH [w] 2 ONLY [S]` | `play "Verse" with lines ["w" line 2] with only ["S"]` |

Abbreviations, labels and instruments become text, as open sets of values.
Settings that may be left out are lists, so a preset overrides metadata with
the same settings.

## Not yet

- Constraints between values, such as a sequence naming only declared parts
  or a volume up to 100. A `DEFAULT` is checked once, where it is declared,
  so a proof by evaluation that depends on an earlier field can't be its
  default; and the core has no equality of `Text`.
- Where in a file a type error is: the kernel reports the whole value.
- Optional fields with no default: `title` defaults to `""`.
