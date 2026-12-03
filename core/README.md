# The anyx core

A small dependently typed language written in anyx syntax, in which a schema
and its values are written the same way. `core.grammar.anyx` is its grammar.
`TODO.md` lists what's built, in order, and what comes later.

```
DATA Colour WITH [red, green],
FUNCTION (m AS Natural) plus (n AS Natural) AS Natural IS ...,
FUNCTION favourite AS Colour IS red,
```

## Files

A file uses another with `USE`, by a path relative to itself, and names
what that file declares `PUBLIC`:

```
## colours.anyx
PUBLIC DATA Colour WITH [red, green],

## main.anyx
USE "colours.anyx",
FUNCTION favourite AS Colour IS red,
```

A file names only what it declares and what the files it uses themselves
declare `PUBLIC`, so removing a `USE` from one file never breaks another.
Every file loads, however deep, since checking needs them all. All names
share one namespace, so `red` may come from two files and still be told
apart by type. Every file also uses the prelude, `crates/anyx-core/prelude.anyx`:
`Boolean`, `Nothing`, `Never`, `Optional _`, `Instant` and `Duration`, with
`30 seconds` and `1 hours 30 minutes` for durations. `_ + _` and `_ * _` on
`Natural` are built into the kernel.

## Docs

A `#` line documents what follows it, and the generators write it into the
code, as `///` in Rust and `/** */` in TypeScript. It goes before a
declaration, or first in a constructor's or a field's head. `##` is a
comment, which they leave out.

```
# A colour of paint.
PUBLIC DATA Colour WITH [
  # The colour of fire.
  red,
  green,
],
```

## Implicit parameters

`(| name AS Type |)`, in a slot of a data type in a parameter's type, declares
a parameter that a call doesn't write. The checker works it out from that
argument's type.

```
FUNCTION serve (endpoint AS (| access AS Access |) Endpoint returning (| response AS Type |))
  with (credential AS (access) Credential) AS Optional (response) IS ...,
FUNCTION a AS Optional (Text) IS serve (sign in) with (anonymous),
```

An argument with no type of its own, such as `[]`, says it with an
ascription: `count ([] AS List of (Text))`.

## Macros

A call whose name holds a keyword is a macro use. It is lowered as the
macro's template, with each `UNQUOTE (name)` standing for what the use wrote
in that slot, so the checker never sees it. The prelude's `IF` is one:

```
PUBLIC MACRO (IF (condition) THEN (yes) ELSE (no)) IS ⁽QUOTE (
  MATCH (UNQUOTE (condition)) WITH [
    WHEN true THEN ⁽UNQUOTE (yes),
    WHEN false THEN ⁽UNQUOTE (no),
  ]
),
PUBLIC FUNCTION (a AS Boolean) and (b AS Boolean) AS Boolean IS ⁽IF a THEN b ELSE false,
```

As a function, `IF` would evaluate both branches; as a macro, only the one
its `MATCH` picks runs. A macro is named across files as a function is.

Macros are hygienic: a template means what it would mean in the file that
declares the macro, and an argument what it would mean at the use. A name
the template binds, such as `first` in `WHEN successor of (first)`, can't
capture an argument's `first`, and a local at the use can't capture a name
in the template. A template may name what its file doesn't make `PUBLIC`.

## Client and server

A schema says what the server provides and what a client may call. This
is an experiment, step 38 of `TODO.md`.

```
SERVER DATA Account,
SERVER FUNCTION account from (token AS Text) AS Optional (Account),
CALLABLE FUNCTION signed in (token AS Text) AS Boolean IS ...,
```

- `SERVER DATA` has values but no constructors: the server chooses how to
  hold them, and no `MATCH` takes one apart.
- `SERVER FUNCTION` has no body: the server implements it. Its type must
  evidently have a value, so `SERVER FUNCTION oops AS Never` is an error.
- `CALLABLE FUNCTION` is one a client may call. Its body runs on the
  server, so it may use what is `SERVER`, but its type can't.

## As a config language

The core makes a good config language. It's typed, so a config is checked
against its schema before anything reads it. Its functions must terminate
and can't do I/O, so loading a config can never hang. And anyfix names let a
value say what its parts mean.

Here's a job scheduler's config. It is `crates/anyx-core/tests/fixtures/jobs.anyx`,
which the tests type-check.

```
DATA Weekday WITH [monday, tuesday, wednesday, thursday, friday, saturday, sunday],
DATA Time WITH [(hour AS Natural) am, (hour AS Natural) pm],
DATA Schedule WITH [
  every (interval AS Duration),
  every (day AS Weekday) at (time AS Time),
  weekdays at (time AS Time),
],
DATA Retry WITH [
  never retry,
  retry (times AS Natural) times waiting (first AS Duration) then doubling up to (longest AS Duration),
],
DATA Team WITH [ops, platform],
DATA Metric WITH [error rate, latency, queue depth],
DATA Alert WITH [
  page (team AS Team) when (metric AS Metric) stays above (limit AS Natural) for (duration AS Duration),
],
RECORD Job WITH {
  runs (schedule AS Schedule),
  (retry AS Retry) DEFAULT never retry,
  alerts (alerts AS List of (Alert)) DEFAULT alerts [],
},

FUNCTION nightly backup AS Job IS {
  runs ⁽every (sunday) at (2 am),
  (retry 3 times waiting (30 seconds) then doubling up to (10 minutes)),
  alerts [page (ops) when (error rate) stays above 5 for (10 minutes)],
},
FUNCTION report AS Job IS { runs ⁽weekdays at (9 am) },
```

The same `nightly backup` in YAML:

```yaml
nightly_backup:
  schedule: { kind: weekly, day: sunday, time: "02:00" }
  retry: { max_attempts: 3, initial_delay: 30s, multiplier: 2, max_delay: 10m }
  alerts:
    - { team: ops, metric: error_rate, threshold: 5, duration: 10m }
```

What the anyx version makes clear:

- **A value says what its numbers mean.** `retry 3 times waiting (30
  seconds) then doubling up to (10 minutes)` reads as one sentence. In YAML,
  a reader has to know that `multiplier: 2` doubles the delay and that
  `max_delay` caps it.
- **A threshold reads as a rule.** `page (ops) when (error rate) stays above
  5 for (10 minutes)` says "above", not "at least", and that the condition
  must hold for the whole 10 minutes. A `threshold` field says neither.
- **Units are typed.** `30 seconds` and `2 am` are typed values, not
  strings like `"30s"` that a program must parse and a writer can mistype.
  `Duration` is the prelude's: `30 seconds` is `30000 milliseconds`.
- **Each kind of schedule has its own shape.** `every (sunday) at (2 am)`
  and `weekdays at (9 am)` are different constructors, so a weekly schedule
  can't be missing its day. YAML needs a `kind` tag and a convention for
  which fields go with it.
- **Defaults stay out of the way.** `report` writes only its schedule, and
  its type still guarantees a retry policy and a list of alerts.

A field whose value is itself an anyfix call groups it with `⁽`:
`runs ⁽every (sunday) at (2 am)`. Without it, the entry is one call,
`runs every _ at _`, which is no field of `Job`.
