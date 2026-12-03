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

RECORD Server WITH [
  listens on (port AS Natural),
  (restarts AS Restart policy) DEFAULT always restart,
],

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

`examples/poentaro.schema.anyx` describes a Poentaro score, after Poentaro's
`syntax.md`: its metadata, layout, styles, parts and sequence. Its notes stay
in their own notation, in a raw string. `examples/demo.poentaro.anyx` is a
score checked against it.

## Not yet

- Constraints between values, such as a sequence naming only declared parts
  or a volume up to 100. A `DEFAULT` is checked once, where it is declared,
  so a proof by evaluation that depends on an earlier field can't be its
  default; and the core has no equality of `Text`.
- Where in a file a type error is: the kernel reports the whole value.
- Optional fields with no default: `title` defaults to `""`.
