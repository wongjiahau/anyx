# anyx-generator

A parser generator for [anyx expressions](../../README.md). You describe
your language in a grammar, itself written in anyx, and the generator
writes Rust: a typed AST, plus a decoder that turns the tree from
`anyx::SyntaxTree::nodes()` into that AST.

anyx has already grouped the source before the decoder runs, so a grammar
never describes characters or precedence. It describes shapes of the tree:
which calls, words, strings, numbers and brackets may stand where.

```text
## JSON values written in anyx.

ENTRY ⁽value,

value ⁽ONE OF [
  object,
  array,
  string ⁽STRING,
  number ⁽NUMBER,
  WORD "null",
  WORD "true",
  WORD "false",
],

object ⁽CURLY BRACE ⁽ZERO OR MORE ⁽member,

## `"key" ⁽value` is the call `_ _` of the key and the value.
member ⁽ANYFIX CALL [key ⁽STRING, value],

array ⁽SQUARE BRACKET ⁽ZERO OR MORE ⁽value,
```

## The grammar language

The grammar language describes itself in [`grammar.grammar.anyx`](grammar.grammar.anyx).

Two rules of thumb cover most of it:

- **ALL-CAPS words are instructions** of the grammar language: `ONE OF`,
  `STRING`, `WORD`. Words of your own language are always strings:
  `WORD "IF"`, `WORD "-"`, `WORD "null"`.
- **Lowercase words are names**: of a rule, a field or a choice.

A pattern matches one node of the tree, unless it is a repetition, which
matches several nodes in a row.

### `ENTRY` and rules

A grammar is `ENTRY` first, then its rules, separated by commas.

```text
ENTRY ⁽value,                       ## the document is one value
ENTRY [header, ZERO OR MORE ⁽rule], ## the document is a header, then rules
```

`ENTRY` describes the document's top-level sequence: the elements between
its commas. `ENTRY ⁽x` is short for `ENTRY [x]`.

`name ⁽pattern` at the top level defines a rule. A rule's name is one or more
lowercase words (letters and digits, starting with a letter): `value`,
`key value`, `utf8 text`.

### Documentation and comments

A `#` line string just above a rule, a field or a choice documents it. A
`##` comment is for whoever reads the grammar, and is dropped:

```text
## Sizes are checked in Rust as well.
# The size of the text, in points.
size ⁽NUMBER [AT LEAST 1],
```

The documentation becomes the `///` of the generated type, variant or field,
and goes into `DOCUMENTATION`, which pairs it with what an error calls the
thing documented (``the call `size _` ``, ``the word `yes` ``). anyx-lsp shows
it beside each completion.

### Rule references

A bare lowercase name is a reference to the rule of that name: `value`,
`key value`.

### `ONE OF [...]`

```text
value ⁽ONE OF [object, array, string ⁽STRING, WORD "null"],
```

The choices are tried in the order written, and the first one that matches
wins. The generator warns whenever two choices can match the same input,
since the later one then never sees it, unless the later one matches
everything the earlier one does: a fallback after the cases it catches,
such as `[minus ⁽ANYFIX CALL [WORD "-", n ⁽NUMBER], other ⁽ANYFIX CALL]`.

### `ZERO OR MORE:`, `ONE OR MORE:`, `OPTIONAL:`, `EACH:`

```text
ZERO OR MORE ⁽member
ONE OR MORE ⁽digit
OPTIONAL ⁽label
EACH ⁽setting
```

A repetition is written as a prefix, and stands where a sequence of nodes is
described: in `ENTRY`, in a bracket, among the parts of an
`ANYFIX CALL [...]`, or after `ARGUMENTS:`. It takes as many nodes as
match, and never gives one back: in `[ZERO OR MORE ⁽STRING, STRING]` the
repetition takes every string, so the last `STRING` never matches.

`EACH:` is for lists where one mistake should not hide the rest, such as
the settings of a config file or the statements of a program. It takes
every element that is left and decodes each one on its own. An element that
does not fit is kept as its `DecodeError`, in its place, and the elements
after it still decode. So `EACH` comes last in its list, and the list it is
in matches whatever its elements are.

```text
section ⁽ANYFIX CALL [WORD "server", settings ⁽CURLY BRACE ⁽EACH ⁽setting],
```

### `ANY ORDER [...]`

```text
ENTRY ⁽ANY ORDER [
  package ⁽package section,
  dependency ⁽ZERO OR MORE ⁽dependency section,
  license ⁽OPTIONAL ⁽license section,
],
```

`ANY ORDER [...]` stands in place of the list of `ENTRY` or of a bracket,
for sections or settings that may be written in any order. Each node goes
to the first element it fits, wherever it stands. An element with no
repetition must be there once; `OPTIONAL` may be there once; `ZERO OR MORE`
and `ONE OR MORE` collect every node that fits them, in order.

A node that fits no element, and a second node for an element that is not
repeated, is kept in the struct's `errors: Vec<DecodeError>` and the rest
still decode: ``found a second `license`; expected one `license` at most``.
Only a missing required element fails the whole match. So every element is
named, none is an unnamed `WORD`, none is `EACH`, and none is called
`errors`.

### `CURLY BRACE`, `SQUARE BRACKET`, `PARENTHESIS`, `BRACKET`

```text
CURLY BRACE ⁽ZERO OR MORE ⁽member    ## { ... }: any number of members
SQUARE BRACKET [x ⁽NUMBER, y ⁽NUMBER] ## [1, 2]: exactly these, in order
PARENTHESIS []                        ## (): nothing inside
BRACKET "[|>" [item ⁽NUMBER]           ## [|> 1 <|]: one number
```

After the bracket's name comes what it holds: `[elements]` in order,
`⁽ANY ORDER [elements]` in any order, or `⁽element` as a short form of a
list of one. In a grammar, `[...]` is
always a list of the grammar language, never a bracket of your language.

`PARENTHESIS` matches what anyx keeps as parentheses: `()`, `(a, b)` and
`(a,)`. Parentheses around one element with no comma only group, so `(x)`
is the node `x`, marked as written as a group of its own; `x₎` and `⁽x`
mark it alike, as they make the same call tree. A `PARENTHESIS` around one
element matches such a node, and anything else looks past the mark. So
`entry ⁽ONE OF [unnamed ⁽PARENTHESIS ⁽value, named ⁽value]` reads
`{ (x) }` as unnamed and `{ x }` as named.

`BRACKET` takes the custom opener as a string, including its bracket
and symbol run. The pattern matches only that delimiter and decodes its
contents using the same rules as other brackets. Write the contents
in square brackets, as in the example above.

### `ANYFIX CALL`

`ANYFIX CALL` alone matches any call, which is how a language lets its users
define their own. The square brackets after it restrict which calls match,
in one of two ways.

The parts of one call, in order:

```text
ANYFIX CALL [WORD "IF", condition ⁽expression, WORD "THEN", then ⁽expression]
ANYFIX CALL [key ⁽STRING, value]      ## the call `_ _`
ANYFIX CALL [WORD "print", ZERO OR MORE ⁽expression]
```

A `WORD` part is one of the call's name words. Every other part fills the
call's next slot. A repetition makes the call variadic: the last example
matches `print`, `print _`, `print _ _` and so on.

`WORDS "max measures per system"` matches those words in a row, as
`WORD "max", WORD "measures", WORD "per", WORD "system"` would, but as one
part: a mismatch expects the whole ``the word `max measures per system` ``,
and a name gives one span, from the first word to the last. It is written
wherever `WORD` can be, and, alone in a `ONE OF`, is the choice named after
its words (`WORDS "sans serif"` is `sans serif`):

```text
setting ⁽ONE OF [
  max size ⁽ANYFIX CALL [key ⁽WORDS "max size", size ⁽NUMBER],
  WORDS "sans serif",
]
```

A `WORDS` part takes the call's name words that stand in a row there, one
or more of them, and decodes to their text joined by spaces. It lets a
language's users name things with words of their own:

```text
## `max size ⁽10`, or `"The limit." max size ⁽10`
setting ⁽ANYFIX CALL [doc ⁽OPTIONAL ⁽STRING, name ⁽WORDS [NO KEYWORD], value ⁽NUMBER],
```

Its conditions apply to that text, as with `NAME`. A `WORDS` must have a
name, appear once, and have a slot, not a `WORD`, on each side, since it
takes every name word in a row.

#### Groups of parts

In anyx, words side by side join into one call name, so `METHOD _ RETURNS
NOTHING` and `METHOD _ RETURNS _` are two calls. Rather than write one
`ANYFIX CALL` for each, a call's parts may hold groups:

```text
method ⁽ANYFIX CALL [
  doc ⁽OPTIONAL ⁽STRING,
  WORD "METHOD", shape,
  WORD "RETURNS", returns ⁽ONE OF [value ⁽type, nothing ⁽WORD "NOTHING"],
  errors ⁽OPTIONAL [WORD "ERRORS", error list],
  effect ⁽OPTIONAL ⁽ONE OF [read only ⁽WORDS "READ ONLY", idempotent ⁽WORD "IDEMPOTENT"],
  public ⁽OPTIONAL ⁽WORD "PUBLIC",
]
```

- `name ⁽OPTIONAL [parts]` is parts that are there together or not at all.
  It starts with a `WORD`, which tells whether it is there. `OPTIONAL [x]`
  of one slot is `OPTIONAL ⁽x`.
- `name ⁽OPTIONAL ⁽WORD "PUBLIC"` (or `WORDS "READ ONLY"`) is a word that
  may be missing.
- `name ⁽ONE OF [...]` with a `WORD` or `WORDS "..."` among its choices is
  a choice between name words, and at most one slot. Each choice is one
  part. `OPTIONAL ⁽ONE OF [...]` may also be none of them.

The decoder reads a call with groups from left to right, and takes a group
whenever its first word is next. So the groups of a call, and the choices
of a `ONE OF` between them, each start with a word of their own, and that
word can't also come right after the group. `WORDS` can't be in a group or
next to one. An error names what was expected where the call went wrong:
``expected the word `ERRORS`, `AT`, `READ ONLY`, `IDEMPOTENT` or the end of
the call``. Where the node is not the call at all, it names the shortest
ways of writing it, with every optional group left out: ``expected the call
`METHOD _ RETURNS _` or `METHOD _ RETURNS NOTHING` ``. A call may have at
most 256 ways.

`FORMAT` may break before a word in a group, and does so in each way of
writing the call where the word is not first.

Or conditions on any call:

```text
ANYFIX CALL [NAME [STARTS WITH "get "]]                 ## by its name
ANYFIX CALL [ARGUMENTS ⁽ZERO OR MORE ⁽expression]       ## with typed arguments
ANYFIX CALL [NAME [ENDS WITH " _"], ARGUMENTS ⁽expression]
ANYFIX CALL [NO ARGUMENTS]                              ## words alone: `sans serif`
```

Without parts, the AST keeps the call's name text, with `_` for each slot:
`list file in _`.

- `NAME [conditions]` puts conditions on that name text: the string
  conditions, and `NO KEYWORD`, which holds when no word of the name is all
  caps.
- `ARGUMENTS ⁽pattern` describes the arguments. Without it, they stay raw
  `anyx::Node`s.
- `NO ARGUMENTS` takes only a call with none, which is one or more words
  with no `_` in its name. Unlike a regex on the name, it needs no `regex`
  crate in the output.

A word is a call with no arguments, so `ANYFIX CALL` matches words too.

#### `FORMAT [...]`

After the parts of one call, `FORMAT` says how the generated `format`
function lays the call out:

```text
ANYFIX CALL [
  WORD "IF", condition ⁽expression,
  WORD "THEN", then ⁽expression,
  WORD "ELSE", else ⁽expression,
] FORMAT [BREAK BEFORE WORD "THEN", BREAK BEFORE WORD "ELSE"]
```

- `BREAK BEFORE WORD "THEN"`: when the call doesn't fit on its line, `THEN`
  starts a new one, indented. The word must be one of the call's `WORD`
  parts, and not its first part.

A call too long for its line then reads

```text
IF total < limit
    THEN print "the total is still well below the limit, so carry on"
    ELSE { RETURN total }
```

### `WORD "x"` and `ANY WORD`

```text
WORD "null"                        ## exactly this word
ANY WORD                           ## any word
ANY WORD [NAME]                    ## any word that is not all-caps or a symbol
ANY WORD [SYMBOL, STARTS WITH "<"] ## `<`, `<=`, `<-`
```

`WORD "x"` matches the word `x` standing alone: a keyword, a name or a
symbol. `ANY WORD` matches any single word, and takes conditions, which
must all hold:

- `KEYWORD`: an all-caps name, such as `IF`.
- `NAME`: a name that is not all-caps, such as `width`.
- `SYMBOL`: a word of symbol characters, such as `<=`.
- any string condition (see below), on the word's text.

### `STRING`

```text
STRING                                  ## any string
STRING "version"                        ## exactly this string
STRING [STARTS WITH "v", ENDS WITH "x", CONTAINS "-", MATCHING REGEX "^[a-z]+$"]
```

The conditions are on the string's value, after escapes, and must all hold.
`MATCHING REGEX` takes a [regex](https://docs.rs/regex) and finds it
anywhere in the value, so anchor it with `^` and `$` to match the whole
value. `NOT MATCHING REGEX` holds when the regex finds nothing, as in
`NOT MATCHING REGEX "^(?:MATCH|UNQUOTE)(?: |$)"` for a name that doesn't
start with either word. Use an inline raw string to write backslashes directly, for example
`"""^\d+$"""`, or escape them in a quoted string: `"^\\d+$"`.

### `LINE STRING`

```text
LINE STRING                             ## any `#` line string
LINE STRING "Moves a file."             ## exactly this `#` line string
LINE STRING [STARTS WITH "v", ENDS WITH "x", CONTAINS "-", MATCHING REGEX "^[a-z]+$"]
```

`STRING` matches every kind of string: a `#` line string, a quoted `"…"`
string and a raw `"""…"""` string. `LINE STRING` matches only a `#` line
string, so a grammar can ask for documentation the way it is written:

```anyx
method ⁽ANYFIX CALL [doc ⁽OPTIONAL ⁽LINE STRING, WORD "METHOD", name ⁽WORDS],
```

It takes the same conditions as `STRING`, and decodes to the same value.
Another kind of string is an error that names its kind:
``found the quoted string "Moves a file."; expected a `#` line string``.
Among the parts of a call, such a string in the slot of an `OPTIONAL ⁽LINE
STRING` gets this error too, and not one saying the call has another shape:
its shape fits, and only the string is wrong.

`LINE STRING` is one keyword, `LINE STRING`, since all-caps words side by
side join into one name; it is not `STRING` after a word. So `LINE` stays
free as a word of your own language: `WORD "LINE"`. A `LINE STRING` and a
`STRING` overlap, unless their conditions can't both hold, since every
`#` line string is a string.

### `NUMBER`

```text
NUMBER                                    ## any number
NUMBER 2                                  ## exactly this number
NUMBER [INTEGER, AT LEAST 0, AT MOST 255] ## an integer from 0 to 255
NUMBER [INTEGER, SIGNED]                  ## also `+ 4` and `- 4`
NUMBER [WRITTEN INTEGER]                  ## `3`, `-1`, `0xFE`; preserves text
NUMBER [WRITTEN FLOAT]                    ## `3.0`, `1e3`; preserves text
```

`WRITTEN INTEGER` and `WRITTEN FLOAT` classify a number's spelling and
return `Spanned<String>`, preserving its text without floating point rounding.
A float spelling contains a point or an exponent; a based literal such as
`0xdead` is an integer. These conditions describe one number token.

The other conditions are on the number's value, not its text: `0xFF`, `255`,
`2.55e2` and `25_5` are all the integer 255. A number that breaks a
condition is a decode error at that number.

`-4` is one number, but `+4`, `+ 4` and `- 4` are the calls `+ _` and
`- _`. `SIGNED` takes those too, as the number with its sign, so a
grammar needs no `ONE OF` of its own to read a signed value.

### `UNDERSCORE`

```text
term ⁽ONE OF [subject ⁽UNDERSCORE, integer ⁽NUMBER, call ⁽ANYFIX CALL [ARGUMENTS ⁽ZERO OR MORE ⁽term]],
```

`UNDERSCORE` matches the node `_`, which isn't a word: anyx reads a `_`
standing alone as a placeholder, as the value a predicate tests in
`[10 <= _ < 30]`.

### `ANY NODE`

```text
ANYFIX CALL [WORD "range", value ⁽ANY NODE]
```

`ANY NODE` matches any one node and keeps it as an `anyx::Node`,
for you to decode. Use it for a value whose shape the grammar can't say
well, as you would an `ANYFIX CALL`'s raw arguments. Since it matches
everything, it belongs last in a `ONE OF`, as the fallback.

### Names

`name ⁽pattern` at the top level defines a rule. Inside a list it names a
field of the surrounding call or bracket, or a choice of the surrounding
`ONE OF`:

```text
member ⁽ANYFIX CALL [key ⁽STRING, value],
value ⁽ONE OF [object, text ⁽STRING, WORD "null"],
```

The name can be left out when it is obvious:

- A rule reference is named after its rule: `value` above is the field
  `value`, and `object` is the choice `object`. So is a repetition of one:
  `ZERO OR MORE ⁽member` is the field `member`.
- `WORD "null"` in a `ONE OF` is the choice `null`. Among the parts of an
  `ANYFIX CALL [...]` or the elements of a bracket, a `WORD` is only
  matched and makes no field.

Anything else must be named: `STRING`, `NUMBER`, a symbol word such as
`WORD "-"`, a nested bracket or call, and the same rule used twice. The
generator reports a missing name, and two fields or choices with the same
name.

## Running the generator

```sh
anyx-generate grammar.grammar.anyx > src/parser.rs
```

The input filename must end in `.grammar.anyx` (case-sensitive).
`--tree` accepts any source filename.

The output is one Rust file, which builds on Rust edition 2021 and later. It
needs `anyx` as a dependency, and `regex` when the grammar uses
`MATCHING REGEX`. Commit it: the same grammar
always gives the same text, so it only changes when the grammar does.

The file is laid out with `rustfmt`, so `cargo fmt` leaves it alone.
`--unformatted` prints it as generated, where `rustfmt` is not installed.

Errors and warnings about the grammar go to the terminal, with the line
they are about. An error stops the output; a warning does not:

```text
grammar.grammar.anyx:2:30: error: found a reference to `lsit`, which is not a rule; expected the name of a rule of this grammar; write `list`, or define `lsit ⁽...`
  value ⁽ONE OF [text ⁽STRING, lsit],
                               ^^^^
```

To see what a grammar has to describe, print the tree of a sample source:

```text
$ anyx-generate --tree sample.conf
the call `server _`
  `{...}`
    the call `port _`
      the number `8080`
    the call `verbose logging`
```

## Using the generated parser

```rust
mod parser;

let parsed = parser::parse_document(source);
// Report `parsed.syntax_errors` first: they are about the anyx syntax itself.
match parsed.document {
    Ok(document) => { /* a `parser::Document` */ }
    Err(error) => eprintln!("{}", error.render(source, "input.json")),
}
```

`parse_document` parses the source with anyx and decodes what `ENTRY`
describes. To decode nodes you already have, `decode_document` takes them.
Each rule also has a decoder of its own, `decode_<rule>`, from one node.

`format(source)` is `anyx::format` laid out by the grammar's `FORMAT`s, which
`LAYOUT` lists. A call takes the layout of the `ANYFIX CALL` whose words it
has, in order; when several fit, the one with the most words. A call that only
looks like one of the grammar's gets its layout too, which changes nothing
but whitespace.

### The types

For the JSON grammar at the top, the generator writes:

```rust
pub struct Document { pub value: Value, pub span: Span }

pub enum Value {
    Object(Object),
    Array(Array),
    String(Spanned<StringLiteral>),
    Number(Spanned<f64>),
    Null(Span),
    True(Span),
    False(Span),
}

pub struct Object { pub member: Vec<Member>, pub span: Span }
pub struct Member { pub key: Spanned<StringLiteral>, pub value: Value, pub span: Span }
pub struct Array { pub value: Vec<Value>, pub span: Span }
```

| In the grammar | In Rust |
|---|---|
| `ENTRY` | `struct Document` |
| a rule that is a call or a bracket | a `struct`, with a field for each named part |
| a rule that is a `ONE OF` | an `enum`, with a variant for each choice |
| a rule that is another rule or a built-in | a type alias |
| a choice that is a call | a variant with fields: `If { condition, then, r#else, span }` |
| a choice that is a `WORD` | a variant holding the word's `Span` |
| `ZERO OR MORE:`, `ONE OR MORE:` | `Vec<T>` |
| `EACH:` | `Vec<Result<T, DecodeError>>` |
| `ANY ORDER [...]` | a field per element, and `errors: Vec<DecodeError>` |
| `OPTIONAL:` | `Option<T>` |
| `STRING`, `LINE STRING` | `Spanned<StringLiteral>`: the value, its kind, and its pieces as written |
| `NUMBER` | `Spanned<f64>`, or an integer type (see below) |
| `ANY WORD` | `Spanned<String>` |
| `WORDS` | `Spanned<String>`: the words joined by spaces |
| a named `WORD` | `Span` |
| `ANYFIX CALL [parts]` | a struct of its fields |
| `OPTIONAL [WORD "ERRORS", error list]`, a group with one unnamed value | `Option<T>` of that value |
| `OPTIONAL [WORD "AT", most ⁽NUMBER, …]`, a group with named values | `Option` of a struct of them, with its `span` |
| `OPTIONAL ⁽WORD "PUBLIC"`, a group of words alone | `Option<Span>` |
| `ONE OF [...]` between groups of parts | an `enum`: a `Span` for a word, the value for the slot |
| `ANYFIX CALL`, alone or with conditions | a struct of `name: CallName` and `arguments` |
| a bracket that is a field or a choice, around one unnamed value | `Spanned<T>`: the value, and the bracket's span |

A rule `key value` is the type `KeyValue`, decoded by `decode_key_value`.
A call or `ONE OF` written inside a rule gets a type named after the way to
it: the choices of the field `kind` of the rule `entry` are `EntryKind`.

**Spans are everywhere.** Every struct has a `span` field, every enum a
`span()` method, and every built-in value is `Spanned`. A span is a range
of bytes of the source, as in `anyx`.

**Numbers** get the type their conditions allow. `NUMBER [INTEGER, AT LEAST
0, AT MOST 255]` is a `u8`: with both bounds, an integer gets the smallest
type that holds them. `INTEGER` alone is an `i64`, with only `AT LEAST 0` a
`u64`. Without `INTEGER` a number is an `f64`.

**`ANYFIX CALL`** keeps the name as a `CallName`: its `text` with `_` for
each argument, such as `move _ to _`, its `parts` (words with their spans,
and slots), and the `span` of its words. `name.words()` gives the words
without the slots. With `ARGUMENTS ⁽pattern` its `arguments` are decoded:
one value, or a `Vec` or `Option` for a repetition. Without it they stay
`Vec<anyx::Node>`, for you to decode, and `name.flat_words(&arguments)`
reads the whole call back as the words, numbers and strings written, in
order (see `Node::flat_words` in `anyx`).

**`ANY NODE`** is the `anyx::Node` itself, which has its own `span`.

**`UNDERSCORE`** is the `Span` of the `_`.

**Recursion** is boxed where a type would otherwise contain itself.

A rule may be named like a type the output uses itself, such as `string`
or `node`. The rule gets the short name, and the output writes the other
by its full path (`std::string::String`, `anyx::Node`).

### How a node is matched

- The choices of a `ONE OF` are tried in order, and the first that matches
  wins. The generator warns when two choices can match the same input,
  since the later one then never gets it, except when the later one
  matches everything the earlier one does, which makes it a fallback.
- The elements of a list are matched from left to right. A repetition takes
  every node that fits and gives none back, so in `[ZERO OR MORE ⁽value,
  last ⁽value]` nothing is left for `last`. `EACH` takes every node left,
  whether it fits or not.
- A call matches `ANYFIX CALL [parts]` only with exactly its words and
  arguments, and a bracket only when no element is left over.

### Decode errors

A `DecodeError` says what was found and what the grammar allows there:

```text
input.json:1:5: found the word `yes`; expected the word `null`, `true`, `false`, `{...}`, `[...]`, a string, a number or the closing `]`
  [1, yes]
      ^^^
```

It has the `span`, `found` and `expected` as fields, `message()` for the
one line, and `render(source, file)` for the line with its source. When
several choices fail, the error is the one that got furthest into the
source, with every expectation that was possible there.

## What the generator checks

Errors, which stop the generation:

- a reference to a rule that does not exist, and a rule defined twice
- a field or choice with no name, or two with the same name
- a name that cannot be a Rust identifier (`self`, `super`, `crate`), a
  field named `span`, a rule named `document`
- a repetition where exactly one node is matched, such as a whole rule or
  a choice
- anything after `EACH` in its list, which `EACH` would have taken
- in `ANY ORDER`, an unnamed `WORD`, an `EACH`, or a field named `errors`
- conditions nothing can meet, and a regex that does not compile
- a rule that refers to itself with no call or bracket in between
- a group of parts outside a call, without a name, or not starting with a
  `WORD`; a group whose first word may also come right after it; two
  choices between groups starting with the same word, or two that are
  slots; `WORDS` in or next to a group; a call with more than 256 ways

Warnings:

- two choices of a `ONE OF`, or two elements of an `ANY ORDER`, that can
  match the same input, unless the later one is a fallback that matches
  everything the earlier one does
- a rule that nothing reachable from `ENTRY` refers to
- two ways of writing a call with groups that can match the same input
