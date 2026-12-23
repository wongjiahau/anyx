# The core: what to build, in order

The first version is the smallest core: `Type`, dependent function types
(`(x: a) -> b`), holes as anonymous functions, calls, `FUNCTION`, `DATA`
and `MATCH`. Every argument is written out: no `GIVEN`, no type classes, no
inference. Macros and effects come later.

## Now: config first

The core aims at anyx config before anything else. It is finished when
Poentaro reads its real scores through an anyx schema, with errors good
enough to prefer it over the current grammar.

79. (done) Make PR #99 pass its checks: the Clippy error in
    `crates/anyx/src/format.rs`, and the tests that expect `(x)` where the
    formatter now writes `⁽x`. Review each difference before updating it.
80. (done) Try it in Poentaro on real scores: read them through the
    generated module beside the current grammar, and compare the results.
    Poentaro's `feat/config-trial` does so: 29 of its 30 tracked scores, and
    one with every setting, read the same. The other has a mistake, which
    led to step 84.
81. (done) Source positions in the values `read` returns. Each field and
    each list's item is `anyx_config::Written<T>`: the value, which it
    reads as, and its `place`, `None` for a default. Poentaro needs it: its
    score reader takes the notes' offset in the file, so a click on a note
    finds its text. A text's place also says what is inside its quotes.
82. (done) Measure checking a real score in WebAssembly, where the editor
    may check on every edit. Under Node: about 90 to 130 ms the first time,
    with the schema, then 7 ms, or 17 ms for a 10 KB score; 666 KB gzipped,
    against 88 KB for Poentaro's grammar. Measuring found that each read
    slowed the next without limit, now fixed.
83. (done) A converter from today's `.poentaro` files to the config form,
    and a plan for the scores users have saved. Both are in Poentaro's
    `crates/poentaro-config`.
84. Read what can be read of a file with a mistake. `read` gives a value or
    its problems, never both, so a typo would blank Poentaro's preview,
    where today's reader skips the part it can't read. Needed before
    Poentaro can adopt config.
85. Change one field of a config file and leave the rest as written, for an
    editor's forms. Only a reader is generated today.

Then, as the trial asks for them: variant names written in the schema
(step 55), completion and hover from a schema in the language server, and
TypeScript types for a config.

Beside it, an experiment, machine code (`machine/README.md`):

86. (done) Quantities, `ONCE` and `ERASED`, in the kernel.
    - Count uses while checking, in `kernel/usage.rs`, so the counts can't
      disagree with the types. What only a type says is checked without
      counting.
    - An implicit argument isn't checked where it is used, so each local it
      names counts as used any number of times.
    - `MATCH` on something `ERASED` is refused, even with one case.
    - The generators don't yet leave out what is `ERASED`.
87. (done) A typed assembly language for AArch64 as a library: registers and
    the stack in the machine's type, blocks, repeats and jumps, and `while`
    and `if` as ordinary functions.
    - A chain of calls was read and checked twice at each call, doubling the
      time with each; both are now once.
    - Hello, world: a register may hold a known number or the address of so
      many bytes, and writing them to a file needs both. `bytes in _` on a
      `Text` is built into the kernel for it.
    - Sum types: a state that is one of several, told by a tag, and `then
      match`, whose arms are the core's `MATCH`. It is trusted only to skip
      comparing with the last kind.
88. Memory behind a pointer that can be written: a `ONCE` permission to read and write an
    address, so freeing it uses the permission up.
89. What a calculated word is, not only one that is set: so an index is
    proved to be in bounds, and arithmetic on known numbers is known.
90. Calls between programs, with `x19` and up kept for the caller.

Parked until config is in real use:

- The protocol: `SERVER` and `CALLABLE` stay as they are, step 61 waits,
  and so does compatibility between versions of a schema.
- Compiling `LAMBDA` (step 56): a config's functions run in the checker.
- The parser generator in the core (step 50) and parser termination (64).
- Tables (70), `LET` keeping its definition (71), notes read
  by a schema's reader (73), records out of the kernel (75) and function
  parameters declared by their heads (76).

## Syntax

1. Remove `MACRO`, `QUOTE`, `UNQUOTE`, the macro-use catch-all and `GIVEN` (done)
   from `core.grammar.anyx`. That also removes both generator warnings.
2. Create a `crates/anyx-core` crate whose parser is generated from that (done)
   grammar, as the other crates do.
   - Check in the generated parser and expose it as `anyx_core::parser` so callers can use the typed tree directly and builds need no generator.

## Front end

3. Turn the generated tree into core terms, consuming the tree as it is. (done)
   - Resolve exact call names in one file-wide namespace and resolve locals
     lexically. This lets declarations refer to one another in any order.
   - Reject duplicate names in the same scope and allow nested bindings to
     shadow outer ones. Each scope has one meaning for each name.
   - Reserve `Type` so it always denotes the universe.
   - Give constructors their own explicit parameters so any arguments to the
     data type are written in the constructor's signature.
   - In patterns, resolve a bare constructor name to that constructor and
     bind other bare names within the case. This needs no type information.
   - Abstract a call's direct holes from left to right and reject holes outside
     calls. The generated tree retains call nesting and argument order.
   - Resolve parameter annotations in written order, with earlier parameters
     in scope. This makes dependencies visible and rules out cycles.
   - Keep resolved binding identities in the lowered tree so item 4 can
     choose the kernel's indexing and evaluation representation.

## Kernel

4. Term representation: de Bruijn indices for terms, separate values for (done)
   evaluation.
   - Convert resolved binding identities in a separate pass so syntax and name resolution keep their existing interface.
   - Count indices from the innermost binder and value levels from the outermost so local values stay stable when a scope grows.
   - Keep declaration parameters in written order and place pattern binders into scope left to right so each index has a predictable meaning.
   - Drop local binder names in kernel terms because indices carry their identity, and retain exact global names for lookup.
   - Give function values closures over ordered environments and represent blocked eliminations as neutral values so evaluation can retain their inputs.
   - Carry match and literal forms through to the kernel so conversion preserves the lowered tree.
5. Evaluation, read-back and conversion checking, by normalisation by evaluation. (done)
   - Keep global function bodies opaque until item 7 so normalization does
     not evaluate unchecked recursive declarations.
   - Reduce matches in case order and retain blocked matches with their
     environments so read-back can normalize branches under fresh binders.
   - Keep constructor names and arguments together in values so patterns can
     inspect them without unfolding global definitions.
   - Compare beta-normal forms structurally, using decoded text and a single
     application spine per head, so source spelling and call grouping do not
     affect conversion. Leave type-directed eta rules for the type checker.
6. Bidirectional checking of `Type`, function types, holes, calls and names. (done)
   `Type` is in `Type` for now: a known inconsistency.
   - Supply closed global types to the checker because declaration checking starts in item 7.
   - Check hole-created functions against an expected function type because their parameter types must come from written annotations.
   - Compare types by beta normalization because it reuses the kernel's existing conversion rule.
7. `FUNCTION` declarations, including recursion between them. (done)
   - Register all explicitly written function types, then check signatures before bodies so mutually recursive calls use their declared types in either order.
   - Check declaration bodies under their written parameters using the existing function checker so dependent binders keep their source order.
   - Keep function bodies opaque during conversion until termination checking is available so recursive calls cannot make type checking diverge.
   - Accept caller-supplied data and constructor types because checking `DATA` declarations belongs to item 8.
8. `DATA` declarations: constructors must return their own type, and strict (done)
   positivity holds.
   - Register all written signatures before checking them so data, constructors,
     and functions can refer to declarations in either order.
   - Require data signatures to end in `Type` and constructor results to
     name their fully applied data family so the target is explicit.
   - Allow recursive families as field types or in function results, and
     reject them in function domains, application arguments, and family
     parameter types because those positions have no established positivity.
   - Check cycles among data dependencies so mutually recursive declarations
     obey the same positivity rule as direct recursion.
9. `MATCH` on plain data, with exhaustiveness and redundancy checks. (done)
   - Match declared data types without parameters because indexed families need item 10.
   - Check each branch against the expected result type from the enclosing expression so no branch has to supply a result type.
   - Check constructor fields in written order so later field types can refer to earlier pattern values.
   - Check coverage over constructor trees because this detects overlap in nested patterns without trying to prove whether field types are inhabited.
   - Allow an empty case list for data without constructors because there are no constructor cases to write.
   - Report one missing pattern with fresh names for unconstrained fields so it can be pasted into a case.
10. `MATCH` on indexed families such as `Vector`, with index unification. (done)
    - Unify constructor result indices before checking nested fields, and keep refinements local to each case so dependent field and result types use the equations established by that pattern.
    - Unify local values and injective data and constructor heads, keeping blocked equations possible for coverage because opaque calls cannot establish impossibility.
    - Refine a local indexed subject to its matched constructor so a written return type can depend on the subject.
    - Inspect immediate constructors of untested indexed fields because index contradictions can prove those fields empty without an unbounded search for inhabitants.
11. Termination: structural recursion only, at first. (done)
    - Require every call in a recursive group to pass a constructor subfield at the same written parameter position because one strict descent suffices for direct and mutual recursion.
    - Check signatures first and publish each dependency group's bodies after type and termination checking because conversion must only run checked definitions.
    - Unfold recursive calls only when saturated with a constructor at the decreasing position because evaluation must stop on unknown inputs.
    - Refine local subjects in plain-data matches because inductive branches need the subject's constructor to compute their expected types.
    - Treat data occurrences hidden in transparent functions as nonpositive because a function can place them in a negative position.

## Usable

12. Literals: decide whether `NUMBER` and `STRING` stay, with built-in (done)
    `Natural` and `Text`, or wait for a prelude.
    - Defer `NUMBER` and `STRING` to a prelude so the core needs no built-in `Natural` or `Text` types.
13. Errors with source spans, and a CLI that checks a file and evaluates a (done)
    chosen expression.
    - Locate checking errors at the enclosing signature or body, and termination errors at the first implicated head, because the generated tree already records these spans.
    - Use `anyx-core FILE [--evaluate EXPRESSION --type TYPE]` because the expression and its expected type can be supplied explicitly and decoded with the existing grammar.
    - Print the normalized kernel term because the core has no surface syntax for every normal form.
14. Tests: the sample declarations as passing cases, and a failing case for (done)
    each check.
    - Run the sample through the CLI and exercise rejections in the existing test suites because each test can then assert the error at the layer that reports it.

## Universes

15. Two levels: `Type: Kind`, replacing `Type` in `Type`. (done)
    - `Kind` has no type: it may only be written as the result of a
      signature, never as a parameter's type or inside an expression.
    - A function type is in `Kind` when either side is, otherwise in `Type`:
      `(n: Natural) RETURNS Natural` is in `Type`, `(a: Type) RETURNS Type`
      is in `Kind`.
    - `DATA` keeps `RETURNS`, which must say `Type` or `Kind` (with any
      written parameters before it, as now). The checker verifies it and
      never infers it: a `DATA` that `RETURNS Type` may only have constructor
      fields in `Type`, so a value in `Type` never holds a type.
    - Tests: Girard's paradox is ruled out by rejecting a `Type` data type
      with a field `(item: Type)`, the same data accepted as `RETURNS Kind`,
      and a function that takes or returns a `Kind`-level type.

    - Allow a literal `Kind` as the final result of a `DATA` or
      `FUNCTION` declaration because `Kind` has no type of its own.
    - Keep inline `MATCH` annotations checked in `Type` because a match
      needs a fixed expected universe.

## Aliases

16. A constructor may name its family through an alias, a function that (done)
    returns a type: `get profile RETURNS Private endpoint returning (Profile)`.
    - Unfold the written result before the result and positivity checks so
      both see the family the alias stands for, with its indices.
    - Unfold only nonrecursive functions, because their bodies are not
      checked yet. A call can only name a global, so unfolding terminates.
    - Leave a result that does not reduce to the family, such as a `MATCH`
      blocked on a parameter, to be rejected as before.

17. A family's parameters don't count towards its universe, as in Coq (done)
    and Lean, so `List of (item: Type) RETURNS Type` and `List of (Text)`
    is a field of data in `Type`.
    - A constructor restates its family's arguments as binders. A binder of
      `Type` is exempt from "fields of data returning Type are in Type" only
      when it passes a parameter: a leading position where every
      constructor passes its own binder, in its result and in every
      recursive occurrence among its fields.
    - Anything else is an index or a stored field and stays checked, so
      `pack (code: Type) RETURNS Any` is still rejected (Girard's paradox).

18. A `FUNCTION` without `IS` is served: whatever serves the schema (done)
    implements it, and the checker treats it as an opaque constant.
    - Its result must be in `Type`, so a server never supplies a type.
    - It has no body, so it is outside termination checking and never
      unfolds.

19. `RECORD` is a `DATA` with one constructor, written as `{ }` with its (done)
    fields in any order. The kernel is unchanged: lowering builds the
    constructor call.
    - A field is a head whose every slot names its binder, as in `between
      (low: Natural) and (high: Natural)`, or a single slot marked `.`,
      `.(case: Case)`, whose entry is `.` and its value, `.any case`. An
      entry finds its field by the field's words, or, marked `.`, by the
      data type of its value. Two `.` fields can't share a type.
    - The constructor's parameters are the record's own, then every field's
      binders in order. So a field's type can name an earlier field, and a
      value is checked in declaration order.
    - Each slot of a `DEFAULT` is a function without parameters, so it is
      type-checked and can't name another field. A field whose type names
      another field has no `DEFAULT`.
    - Generated code sends a record as its fields alone, without `kind`.
    - Not yet: projections (`length of (list)`), `{ }` for a record with
      parameters, and defaults on the wire.

20. `Natural` is built in, and `3` is a literal of it. (done)
    - The kernel checks `DATA Natural RETURNS Type WITH [zero RETURNS
      Natural, successor of (number: Natural) RETURNS Natural]` before every
      document, so a schema can't declare its own.
    - A closed `Natural` is one number: `zero` evaluates to `0` and
      `successor of` a number to the next one. A match or an index equation
      peels one step: `0` is `zero`, `n + 1` is `successor of (n)`. That rule
      is the only trusted code; there is no built-in arithmetic, so `(2) plus
      (3)` peels its left side twice.
    - Two different numbers never unify, without peeling down to `zero`.
    - Generated code sends a `Natural` as a number.
    - Not yet: literals of `Decimal`; built-in `plus`.

21. `Text`, `Integer` and `List of _` are built in, with literals. (done)
    - `"src"` is a `Text`, `-3` an `Integer`, and `3` a `Natural` or, where
      one is expected, an `Integer`.
    - `Text` and `Integer` are primitives: no constructors, and no `MATCH`
      takes them apart. Were they empty `DATA`, `MATCH "x" WITH []` would
      prove anything. Two literals are equal only when they are the same,
      and nothing reduces them.
    - `[a, b]` is a `List of (item)` when each element is an `item`. It is
      its own value, not a chain of `list of _ starting _ then _`, since
      it doesn't say its item type: a `MATCH` on it waits, and it is not
      convertible with the chain. That costs completeness, not soundness.
    - A schema can't declare any of the four.

22. Optional parts: `[in (paths: List of (Text)) DEFAULT in []]` in the (done)
    head of a function or a constructor.
    - The kernel sees one function, `find _ in _ with _`. Lowering fills in
      a call that leaves out parts, `find "x"`, with a call of each left-out
      slot's `DEFAULT`, a function without parameters the kernel checks.
    - A default names no parameter, so it can't depend on one.
    - Every shorter form is a name of its own: it can't be another
      declaration's name. A part has a slot and holds no other part.
    - A `DATA`'s, a `RECORD`'s or a field's head has none: a field has
      `DEFAULT`.

23. fd is a core tool, and the shell calls core tools. (done)
    - `crates/anyx-fd/fd.anyx` replaces `fd.protocol.anyx`; `build.rs`
      generates its server, which reads JSON calls of `answer _ to _`.
    - `anyx-fd --anyx-schema` writes the schema. The shell's
      `USE … FROM COMMAND` reads it with `anyx_core_generate::client`, which
      checks a call such as `fd / find "x" with { .hidden }` with the kernel,
      normalizes it so every `DEFAULT` is a value, sends it as JSON, and
      writes the answer back as anyx: `answered ["src/lib.rs"]`.
    - A compiled body's result that spells a parameter as `Erased` takes
      each value it returns through `erase`.
    - Completion and hover don't reach core tools yet.

24. Overloading on types named without arguments. (done)
    - Functions, served or with a body, may share a name, such as
      `path of _`, when each pair takes different named types (`Details`,
      `Link`, `Text`) at some position. Each is its own kernel function,
      named with its types: `path of (Details)`.
    - A call is `Overloaded`: the checker synthesizes the argument at each
      position where candidates take different names, and picks the one
      candidate those types match: no backtracking, no unification. The
      pick is recorded by the call's id, and the call is checked as an
      application of it, so picking can't make anything unsound.
    - Types are compared normalized, so an alias and what it names clash
      where they are declared. A literal picks by its own type: `3` is a
      `Natural`. An argument with no type of its own, such as `[]`, can't
      pick.
    - An overloaded function has no optional parts, and a name without
      slots can't be overloaded.
25. `RETURNS` may be left out where it says the obvious. (done)
    - `DATA Shape WITH [circle, square]` and `RECORD Version WITH [...]`
      are `Type`s. `RETURNS Kind` is still written out.
    - A constructor without `RETURNS` returns the type it is a constructor
      of. A type with parameters says what each constructor returns, since
      the parameters' values would be unknown.
    - Lowering fills in what is left out, so the kernel is unchanged.
    - `WITH` stays: without it, the brackets after `RETURNS Type` would
      also read as `Type _` called on a list.
26. A field written as its value alone is marked `.`, in its declaration (done)
    and in each value: `RECORD Search WITH [.(case: Case), max depth (n:
    Natural)]` and `{ .any case, max depth 3 }`.
    - So an entry says which kind it is: `{ 2 hours }` would read as a
      field `_ hours`, while `{ .2 hours }` is a value of a `.` field.
    - A field's words may now be a constructor of a `.` field's type too.
27. `:` replaces `RETURNS` everywhere: `FUNCTION parse (t: Text) : (done)
    Natural IS ...`, `DATA Optional (item: Type) : Type WITH [...]`, and a
    constructor's `something of (item: Type) is (value: item) : Optional
    (item)`.
    - It reads as "`parse` has type `Natural`", the same `:` as a parameter
      and as an ascription (step 28).
    - `:` is reserved, so no function is named `_ : _`.
    - A function type is written with `->`: `(n: Natural) -> Vector of
      (n)`. With `:` there, `(n : Natural) : Type` would read as a
      function type and as two ascriptions alike.
    - `:` and `->` are symbol words, so `FUNCTION f (x: T) : R IS b` is
      `FUNCTION _ IS _` holding the call `_ : _`: the grammar nests a typed
      head inside the declaration, and no call or head name has the word
      `:` or `->`. A function type as a result is grouped: `FUNCTION f :
      ((n: Natural) -> Natural) IS ...`, since `_ : _ -> _` is one flat
      call.
28. Ascription: `(e : T)` is an expression, anywhere an expression is. (done)
    - Checking: `T` is a type, `e` is checked against it, and the whole has
      type `T`. Evaluation: it is `e`.
    - It never casts down: `T` must be the type `e` checks against, not a
      wider one.
    - It is what a writer adds where an overloaded call has no expected
      type (step 29): `paint (red : Colour)`.
    - The kernel has `Annotated { term, type }`; generated code drops it.
29. Overloading at every type position, the result included. (done)
    - Functions, served functions and constructors, records' included, share
      one overload set per name. Two of them may share a name when they are
      apart at some position, an argument or the result: both types there
      are ground in normal form (no free variable, value variables included,
      so no stuck type-family call either) and they differ.
      `DATA Colour WITH [red, green]` and `DATA Light WITH [red, amber]`
      may both declare `red`.
    - A call picks by its arguments' types at the positions where
      candidates are apart, then by the type it is checked against, else
      it is an error asking for an ascription. No backtracking, no
      unification.
    - The expected type comes from a function's result, an argument of a
      call already picked, a field's type, a `MATCH` arm, or an ascription.
      A `MATCH` pattern picks by the type matched.
    - `{ }` picks its record by its entries, then by the expected type, so
      two records may have the same fields.
    - A name without slots may be overloaded, by its result.
    - Each overload's own name writes every ground type, the result
      included, so adding an overload never renames another:
      `parse (Text) : Natural`, generated as `parse_text_natural`.
    - One type's constructors have different names, so a pattern finds
      its constructor in the type matched. The checker records which, by
      the pattern's id, for the generators.
    - A `{ }` value that fits several records lowers to `Alternatives`,
      one value per record; checking keeps the one of the expected type.
    - Generated code names an overloaded constructor as written: `Red` in
      both `Colour` and `Light`, sent as `"red"`.
    - Sound because picking only chooses a function, which the kernel
      checks as any application; apartness relies on normalizing
      terminating and on different ground types sharing no values (no
      subtyping between named types).
30. Files: `USE "relative/path"` and `PUBLIC`. (done)
    - `USE "errors.core.anyx"` names another file, by a path relative to
      the file that writes it. A cycle of `USE`s is an error naming its
      files.
    - Loading is transitive: the checker needs every definition a `USE`d
      file depends on, to compare types. Naming is not: a file writes only
      its own names and the `PUBLIC` names of the files it `USE`s itself.
      Removing a `USE` from one file then never breaks another.
    - A declaration is private to its file unless written `PUBLIC DATA …`,
      `PUBLIC FUNCTION …`. Writing a name that exists elsewhere but isn't
      `PUBLIC`, or isn't `USE`d directly, says which file declares it.
    - One flat namespace: overloads may come from different files, and a
      true clash is a duplicate declaration. Qualified imports
      (`USE … AS billing`) wait for a real clash.
    - The generators take the entry file and generate everything it loads.
    - Poentaro's `api.anyx` splits along its section headings: framework,
      records, errors, and `api` with the endpoints, served functions and
      entry point.
    - `files::load` reads the entry and what it uses; `lower_document`
      still lowers one file on its own, without the prelude.
31. A prelude, written in the core and loaded into every file implicitly, (done)
    like `Natural`: `Boolean`, `Nothing`, `Never` and `Optional (item)`.
    - It is `crates/anyx-core/prelude.anyx`, inside the crate so a git
      dependency builds, with its declarations `PUBLIC`. Redeclaring one of
      its names is a duplicate declaration, which says the prelude declares
      it.
    - Poentaro keeps `Instant` and `Duration`: empty placeholders whose
      meaning is the generator's mapping, not the core's.
    - Opting out, as Rust's `no_std`, comes later.
32. Docs, as in the protocol: a `#` line string before a declaration, a (done)
    constructor or a field. `##` stays a comment.
    - `# Every file this account owns.` before `DATA`, `RECORD` or
      `FUNCTION`, and before `PUBLIC`: `doc ⁽OPTIONAL ⁽LINE STRING` first in
      the declaration. Consecutive `#` lines are one doc.
    - A constructor's or a field's doc is the first slot of its head, as the
      protocol's fields have it: `# The trash included.` then `list files`
      is the call `_ list files`. A doc anywhere else in a head is an error.
    - Lowering keeps them by declared name, beside the declarations; the
      generators write them as `///` in Rust and `/** */` in TypeScript, on
      types, variants, fields, server methods and client methods. An entry
      point's method takes its constructor's doc.
    - Poentaro's `##` lines on endpoints, constructors and fields become docs.

## Generator problems found

The generator was shaped by Poentaro's schema. All are settled.

33. (replaced by step 38) An empty `DATA` is read two ways. The checker sees no values, as for
    `Never`; the generator makes it opaque, a type the server chooses, as
    for Poentaro's `DATA Account WITH []`. Together they're unsound: a body
    holding an `Account` can `MATCH account WITH []` and so have any type,
    though `account from` returns real accounts. Only a name check in the
    prelude keeps `Never` from being opaque.
    - Fix, to approve: a declared opaque type, `OPAQUE DATA Account` (or the
      protocol's word, `INTRINSIC`). The checker treats it as abstract:
      values exist, but there are no constructors to `MATCH` on.
34. (replaced by step 40) `Instant` and `Duration` are mapped to Rust's time types by name
    (`anyx-core-generate/src/model.rs`, `primitive`). Any type called
    `Duration` loses its constructors: the jobs config in `README.md`
    declares `DATA Duration WITH [(n: Natural) seconds, ...]`.
    - Fix: declare them `OPAQUE` in a library file that ships with anyx, and
      map a type by the file declaring it, not by its name. The prelude's
      `Boolean`, `Nothing`, `Never` and `Optional` likewise.
35. (replaced by step 38) Entry points are guessed by shape (`model.rs`, `split`): any bodied
    function whose first non-erased parameter is an indexed family, with
    indices naming earlier parameters, becomes client-callable, one method
    per constructor. A bodied helper of that shape would be exposed by
    accident.
    - Fix, to approve: mark them, `ENTRY FUNCTION serve ...`; a marked
      function without that shape is an error. Splitting stays, for how a
      marked function becomes methods and how a served one becomes server
      methods.
36. (done in step 41) The generated Rust erases what dispatch learns. `call_handle_...`
    returns `Reply<Erased, Erased>` through `erase`, a JSON round trip that
    `expect`s, and narrows with `unreachable!("the checker proved ...")`.
    Sound only if the checker and generator are right; `rustc` doesn't check
    it.
    - Fix (step 41): a split `CALLABLE` function compiles once per
      constructor, from its body normalized with that constructor, so
      every type is concrete and `rustc` checks it. Checking a credential
      from the network stays at run time.
37. (done) Nothing generated names the endpoints for code that matches requests by
    hand. Poentaro's e2e helpers (`web/e2e/appCalls.ts`) take an endpoint as
    `type AppMethod = string`, `'list files'`, and read arguments with
    `Object.values`, by the wire's key order; a renamed endpoint makes such
    a mock silently never match.
    - Fix: the TypeScript client exports `type EndpointKind = "list files" |
      ...`, which those helpers take.

## Experiment: a typed boundary between client and server

38. `SERVER` and `CALLABLE`, location annotations, replacing steps 33 and 35.
    An experiment, to revert if we don't like it.
    - `SERVER DATA Account`, without `WITH`: the server chooses its
      representation. The checker treats it as a postulated type, like a
      built-in `Text`: it has values, and no `MATCH` takes it apart. An
      empty `DATA` stays empty, as `Never`.
    - `SERVER FUNCTION account from (token: Text) : Optional (Account)`,
      without `IS`: the server implements it. A function without `IS` must
      say `SERVER`.
    - A `SERVER` function's type must be evidently inhabited, reading each
      `SERVER` type as a one-value type: `Optional (Account)` has `nothing`,
      `Never` has no value. Otherwise `SERVER FUNCTION oops : Never` proves
      anything, as `MATCH oops WITH []` does. Lean's `opaque` asks the same.
    - `CALLABLE FUNCTION serve ... IS ...`: a client may call it, and its
      body runs on the server. Its type can't mention a `SERVER` type or
      function, after aliases unfold: "`Account` is `SERVER`, so `serve`'s
      type can't mention it". Its body may.
    - The generator takes entry points from `CALLABLE`, not from their
      shape; a `CALLABLE` function split by an indexed parameter still
      becomes one method per constructor.
    - Operation files, as GraphQL's and sqlc's: a file that `USE`s a schema
      and declares `CALLABLE` functions, each becoming a server handler and
      a client method. An operation's type must be concrete once
      normalized: it can't depend on a value the client sends.
    - Two experiments, under `anyx-core-generate/tests/fixtures/`:
      GraphQL-like, where a selection fixes the reply's type, and SQL-like,
      where an operation builds a typed query over `SERVER` tables, and only
      the server runs queries.
    - Found, running both against fake servers:
      - The boundary holds: `handle_request` routes only `CALLABLE`
        operations, so a client can't send `rows of _ where _` itself, and
        a wrong column or value type fails at build time.
      - The server's side is untyped: a `SERVER` function whose result is
        computed from an argument, `List of (Row of (table))`, returns
        JSON in Rust, which `erase` reads, panicking on a wrong shape. As
        step 36; a typed server needs a Rust type per index.
      - The kernel doesn't take a `[ ]` literal apart in a `MATCH`, since it
        doesn't say its item type, so a pick is its own `DATA`, not a
        `List`. A literal could record its item type when checked.
      - A pick's reply is nested `Picked _ then _` values, not named
        fields: the core has no records computed from a type. Named fields
        need a record per operation, generated or written.

39. A `SERVER` function's types must be concrete too, so every type is
    computed in anyx and the Rust server is typed throughout, with no
    `Erased`. Part of the experiment.
    - The generator splits a `SERVER` function on a parameter of data
      whose constructors have no fields, when its types depend on it:
      `rows of (table: Table)` becomes `rows_of_files_where` returning
      `Vec<File>` and `rows_of_keys_where` returning `Vec<Key>`.
    - A type is concrete when no part of it, nor any field of data it
      names, is known only at run time. Otherwise the generator refuses
      it: "`files picking _` is `SERVER`, so its type must be concrete".
    - So a recursive pick can't reach the server: the server provides
      plain `stored files`, and the schema computes each pick, which the
      generator evaluates for each operation at build time.
    - Found, running both against fake servers:
      - The server is typed throughout: `stored_files() -> Vec<File>`,
        `rows_of_files_where(..) -> Vec<File>`. Neither experiment's code
        uses `erase`.
      - Normalizing an operation's body evaluates every pick, since the
        pick is known. What it leaves is a recursive call on what the
        server returns, `each of (stored files) picked by (pick)`, which the
        generator compiles as a function specialized to the pick.
      - A specialized function is synchronous, so it can't call the server
        yet: async recursion in Rust needs boxing.
      - The server can't see the pick, so it returns whole files and the
        pick is applied after: the reply is small, but a database still
        reads every column.
    - Fix, approved: a `SERVER` function's type must be concrete for every
      argument the operations give it. The generator splits it per use: an
      operation calling `files picking ⁽(name) then ⁽(size) then ⁽done`
      gets a server method `files_picking_name_then_size_then_done`
      returning exactly `Vec<Picked<String, Picked<u64, ()>>>`, so the
      server reads only those columns and `rustc` checks what it returns.
      A call whose argument the type depends on isn't fixed is refused.
      Optional fields were ruled out: the server could leave out a field
      it was asked for.
      - Done: the GraphQL fixture's server implements
        `files_picking_name_then_size_then_done` as `SELECT name, size`,
        and `rustc` rejects it returning a `Picked` without `size`. A pick
        the client sends at run time is refused when the client is built.
      - A `Condition` in Rust isn't per table, so Rust code could pass a
        key's condition to `rows_of_files_where`. Only the generated
        operations are checked.
      - Poentaro's `serve` still compiles the old way, through `erase`.

40. Time and arithmetic in the prelude, replacing step 34's mapping by
    name for any `Instant` or `Duration`.
    - `_ * _` and `_ + _` on `Natural` are kernel built-ins, computed when
      both arguments are literals, as `successor of` is; a call with an
      unknown argument stays stuck. Recursion on `successor of` would take
      600,000 steps for `10 minutes`. They compute what the recursive
      definitions would, so they add no equality and no value.
    - The prelude declares `RECORD Instant WITH [(milliseconds: Integer)
      milliseconds since the epoch]` and `RECORD Duration WITH [(milliseconds:
      Natural) milliseconds]`, real data, which the generators map to their
      time types. One representation, so `30 seconds` and `30000
      milliseconds` are the same value.
    - `30 seconds`, `1 hours 30 minutes` and `2 weeks` are one function of
      six optional parts, `[(w: Natural) weeks DEFAULT 0 weeks]` through
      milliseconds, whose body sums them with `₎`: `{ w * 604800000₎ +
      (d * 86400000)₎ + ... + ms₎ milliseconds }`.
    - The job config drops its own `Duration` and keeps `waiting (30
      seconds)`; Poentaro drops its `DATA Instant WITH []` and `DATA
      Duration WITH []`; fd drops its `Age` and `Moment`. (done)

41. No erasure in generated code. A `CALLABLE` function split on an
    indexed family, as `serve` on `endpoint`, compiles once per
    constructor: its body, normalized with the split parameter as that
    constructor of fresh fields and each parameter whose type fits one
    constructor likewise, calls the `SERVER` method for that constructor
    directly. So `serve_sign_in` returns `Reply<Session, SignInError>`,
    takes no credential, and has no `unreachable!`. The request handler
    decodes each call into those types and serializes the answer, so JSON
    only goes out.
    - A type the generator can't make concrete, as `Tuple of (n)` for an
      unknown `Natural`, is refused rather than generated through `erase`:
      the user wants every generated line checked by the host's compiler.
    - `Erased`, `erase` and the dispatch functions go. A `MATCH` that names
      every constructor needs no `_ => unreachable!` arm. A `SERVER DATA`
      is `type Account: Clone`, since a compiled body may use a value
      twice. (done)

42. A `SERVER` call runs once, where it is evaluated. The kernel is pure,
    so normalizing an entry for the generator could copy a `SERVER` call (a
    helper using its argument twice) or drop one (an argument never used),
    which is wrong for a call that writes.
    - Normalizing for the generator binds each `SERVER` call, when all its
      arguments are given, to a fresh local, in evaluation order: call by
      value, arguments left to right, a `MATCH`'s subject before its case.
      It reads back as `MATCH call WITH [WHEN x THEN rest]`, a `let`, so the
      kernel's terms don't change. A call in a case is bound inside that
      case. Type checking normalizes as before.
    - Rust: `let x = server.call(...).await;`, each exactly once. (done)

43. Implicit parameters, approved: `(| name: Type |)`, written only inside
    another parameter's type, binds a value the checker works out from that
    argument's type at each call.
    `serve (endpoint: (| access: Access |) (| effect: Effect |) Endpoint
    returning (| response: Type |) failing with (| error: Type |)) with
    (credential: (access) Credential)`, called `serve (sign in ...) with
    (anonymous)`.
    - `(| |)` because it is mirror-symmetric; `?` isn't. A custom bracket,
      so no new keyword.
    - No way to pass one explicitly: annotate the argument's type with `:`
      instead. So the declaration is refused unless each implicit appears
      as an argument of a data type, never inside a function call such as
      `Shape of _`, where no call could work it out.
    - Plan: grammar `implicit ⁽BRACKET "(|" parameter` in `expression`;
      lowering adds implicits as parameters before the one whose type holds
      them, and puts a placeholder at each call; the kernel solves the
      placeholders by matching the parameter's type against the argument's
      synthesized type, recorded by id as overloads are.
    - Built: the grammar, lowering, and the kernel's matching. (done)
    - Then the Poentaro rename: `(public) (writing) Endpoint returning ...`,
      `(authenticated) Caller`, `write (content) to file (id) at revision
      (revision)`, and the rest of the list in the conversation of
      2026-11-30.

44. The surface parser in the core, a first pass, to find what the core
    lacks: `core/self-hosted/parser.anyx` reads a list of characters into
    the tree `crates/anyx` builds, and a test compares the two.
    - In: words, numbers (decimal digits), symbol words, `,`, `⁽`, `₎`,
      `( )`, `[ ]`, `{ }` and custom brackets such as `(<| |>)`, stray
      and unclosed brackets. Out: trivia, comments, strings, negative and
      non-decimal numbers, error messages, spans.
    - No new core constructs. `Character` is a `DATA` the host reads text
      into, and `_ is _` on `Natural` is written by recursion; both are
      gaps to discuss once the code is read.
    - The parser recurses on what is left of its tokens, so it takes fuel.
    - Written and checked against `crates/anyx` on 21 inputs
      (`crates/anyx-core/tests/self_hosted_parser.rs`). (done) Found:
      - The positivity check doesn't see through `List of _`: `group
        holding (elements: List of (Expression))` is refused, so the tree
        declares `Items` and `Expressions` of its own.
      - A `[ ]` literal can't be taken apart by `MATCH`, as it doesn't say
        its item type, so the parser builds every list from constructors.
      - The checker and the evaluator recurse once per list cell, so the
        test runs on a 256 MB stack.
      - With no equality, the parser writes `_ is _` on `Natural`, which
        counts down both sides, and on each type it compares.
      - Fuel works, but every part of the parser carries it.

45. Macros, approved: `MACRO (IF (condition) THEN (yes) ELSE (no)) IS
    ⁽QUOTE (...)`, with `UNQUOTE (name)` in the template. A call whose name
    holds a keyword is a use, lowered as the template. (done)
    - The prelude declares `IF`; `core/self-hosted/parser.anyx` uses it.
    - Hygienic: lowering resolves the template in the scope of the file
      declaring the macro, and each `UNQUOTE` in the scope of the use.
    - A name error in a template points into the template; a type error
      in an expansion points at the function using it.
    - The grammar tells a use from `MATCH` and `UNQUOTE` with the
      generator's `NOT MATCHING REGEX`.

46. Prove the core's parser lossless: the tree, written out, then the
    tokens left, are the tokens read. (done)
    - Each `Parsed … from (input)` holds the proof, so the checker refuses
      any part that drops, repeats or invents a token; planting each of
      those bugs was refused.
    - Equality of token lists is data: `same (tokens)`. The lemmas are
      functions: `with _ in front`, `behind _`, `and so`, `regrouping`.
    - Writing the proof found a loss: `Expressions` dropped a trailing
      `,`, so `a` and `a,` built one tree. It now keeps each `,` as
      `crates/anyx` does, and only the last expression may lack one.
    - `⁽` became plain recursion, the same tree without a stack of waiting
      left sides, which was hard to prove things about.
    - Needed in the core: patterns leave implicit parameters out, and
      overloads may share implicits in the same places.
    - Not proved: that fuel never runs out, so nothing is left over. The
      test checks it on every input. Proving it needs recursion on
      something other than direct structure.
    - The lexer is proved in step 47.

47. Prove the core's lexer loses nothing but whitespace, and with step 46,
    that the tree written out reads as the input without it. (done)
    - `characters of _` writes tokens out; `characters waiting in _` is
      what a lexing state holds; `_ reads as _` is text equality.
    - The induction needs no case split: `tokens of _ in _` is written
      with a step's parts, `tokens emitted by _` and `state after _`, not
      a `MATCH` on the step. One step lemma, `stepping _ at _`, splits on
      state and character; most cases are worked out by evaluation.
    - `<` and `>` are `Symbol`s of their own, so `mirrored` compares no
      numbers and undoing it is a case split.
    - Needed in the core: overload resolution skips implicit arguments,
      and a solved implicit isn't checked again, as it can be stuck on a
      parameter, as `start at (character) after space (false)` is.
    - Planted bugs refused: a lexer dropping a letter or a comma, a
      custom closer not mirrored, a word not reversed.

48. (done) Structural records, `LET`, and keywords for the core's symbols.
    Records are a kernel primitive: the user chose that over elaborating
    each shape to a generated `DATA`, which can't type `{ }` without an
    expected type, since field types are only known to the checker.
    - (done) Symbol words belong to users; the core's constructs are keywords.
      `:` becomes `AS`, `->` becomes `TO`, and `_ : _`, `_ -> _` and
      `_ = _` are free for user functions. Brackets, `,`, `_`, `₎` and
      `⁽` are punctuation, not words, and stay.
      `FUNCTION retry of (job AS Job) AS Retry IS ...`,
      `(n AS Natural) TO Vector of (item) length (n)`.
      Keywords bind looser than symbol words, so `FUNCTION f (n AS
      Natural) AS Natural IS ...` is one call, `FUNCTION _ AS _ IS _`, and
      the grammar spells it out rather than nesting a `_ : _`. An
      overload is known as `parse (Text) AS Colour`; generators leave the
      keyword out of the names they make.
    - (done) `RECORD { ... }` is a record type, written anywhere a type is.
      Its fields form a telescope: order matters, and a field's type may
      name an earlier field, so `{ x, y }` and `{ y, x }` differ. It needs
      the keyword because types are values: `{ (n AS Natural) items }` as a
      value ascribes an outer `n`, as a type binds one, and lowering must
      know which before checking runs. `RECORD Job WITH [...]` is an alias,
      `FUNCTION Job AS Type IS RECORD { ... }`. Nominal types are `DATA`
      only. A keyword construct inside another is grouped:
      `IS ⁽LET ...`, `(f AS ⁽RECORD { ... })`.
    - (done) An unnamed field is an entry wholly in parentheses, alike in
      types, values and patterns: `RECORD { runs (schedule AS Schedule),
      (retry AS Retry) }`, `{ runs (...), (never retry) }`. It replaces
      `.`. The anyx tree marks a node written as a group of its own,
      `Node::grouped`, set alike for `(x)`, `x₎` and `⁽x` as they are one
      call tree; a `PARENTHESIS` around one element matches it, and every
      other rule looks past it. `₎` and `⁽` need a run on both sides, so
      only `( )` can make a whole entry a group, and `{ ⁽x }` is a syntax
      error rather than a second spelling.
    - (done) A field written as its value alone isn't a special case: it is
      the degenerate field name, `_`, with no name parts, and
      `(x AS Flag) (y AS Flag)` is a field `_ _` with two slots. Fields may
      share a name, as overloads do, when some slot's types are ground and
      different: `width (w AS Natural)` and `width (label AS Text)`. An
      entry fills the first field, in the type's order, of its name whose
      types its values fit. Two fields of one name and one type are
      refused.
    - (done) `{ }` checked against a record type fills its defaults; with no
      expected type it has exactly the fields written.
      `Term::Alternatives`, picking a declared record, is gone.
    - (done) `LET (pattern) BE (value) IN (body)` is a `MATCH` of one case:
      `⁽LET { for (customer), lines (lines), ETC } BE order IN ...`.
      Fields are written in the type's order, so fields sharing a name are
      told apart by position. Without `ETC`, a pattern missing a field is
      an error. `ETC` goes last only. A case that only binds takes any
      value, so `LET total BE (subtotal of (lines)) IN ...` binds one; the
      body sees `total` as opaque, not as its value.
    - Why it's sound, part by part. The kernel gains a record type, a
      record value and a record pattern, the rules of a dependent pair
      (Σ) type generalized to a telescope with names:
      - Formation: each slot's type is checked in a context of the slots
        before it. A record with a slot of type `Type` is a `Kind`; a slot
        of type `Kind` is refused, as `Type : Type` would prove anything
        (Girard).
      - Introduction: each slot's value is checked against its type with
        the values before it substituted. A `DEFAULT` is checked against
        its field when the type is formed, in scope of the slots before it
        only; naming anything else is refused, so its value is the same
        wherever it is filled in.
      - Elimination is by pattern only, through `MATCH`: the subject is
        unified with a record of fresh slots, so types refine as for a
        constructor. Coverage treats a record as one constructor with a
        column per slot, so a `LET` whose pattern can fail is refused.
      - Equality: two record types are equal when their normal forms are:
        names, order, slot types and defaults. Defaults count, or which
        default `{ }` fills in would hang on which form the checker held.
        Two records are equal slot by slot. No subtyping and no row
        polymorphism, so the subtyping of #60 is unchanged.
      - Positivity and termination see through records: a slot keeps the
        polarity of where the record is, and a slot taken apart is smaller
        than the record, as a constructor's field is.
      - A record can't mention itself: an alias is a function, and the
        termination checker refuses one that calls itself. A recursive type
        is a `DATA`.
    - No eta for records yet: a record doesn't equal its slots put back
      together. Eta is sound for a non-recursive record, as in Agda and
      Lean, but it's another conversion rule. Add it if proofs need it.
    - (done) Generators spell a record type by the first `RECORD` naming
      it, in file order, as a struct. A schema whose generated code needs a
      record type no `RECORD` names is refused, rather than named from its
      fields. A record alias with parameters has no spelling yet.
    - (done) When fields share a name, a rejected entry check restores
      the checker state. An overload picked in an earlier slot of that
      entry is free to resolve again against the next field.

49. (done) Named lambdas and explicit sequencing.
    - `LAMBDA parameter IS body` checks against an expected function type,
      like a hole-generated lambda. Call a local continuation as
      `next (value)`. An exact mixfix declaration still takes priority.
    - `USING (bind) IN body` supplies the bind function for each
      `GET (action)` in `body`. Each bind takes the action and a fresh
      continuation. The final expression supplies the result directly.
      The chosen bind controls how often the continuation runs.
    - Lifts run depth-first, left to right. A nested `USING` delimits its
      own lifts. A lambda body, a `MATCH` branch, and the body of a
      `LET` need their own scope for a `GET` written there.
    - A bind can be a function value or a section such as
      `continue _ on success with _`. The latter fills its two holes
      with the action and continuation and checks as an ordinary call,
      so each call can infer its own implicit arguments.
    - Both forms lower to the existing function and application terms.
      The kernel checks the resulting types and termination as usual.

50. Build a parser generator framework in Anyx core that takes grammar
    definitions and generates parsers. Use it to replace the current
    Rust-based Anyx parser generator.

## anyx config, found porting Poentaro

Porting Poentaro's scores, such as `choir/和聲緣.poentaro`, to
`config/examples/poentaro.schema.anyx` found these. Worst first in each
group.

### Performance

51. (done) `_ <= _` on `Natural` is the prelude's, defined by recursion
    on zero and successor, and the kernel computes it in one step on two
    literals, as Lean's kernel computes `Nat.ble` on big integers. The
    definition gives it meaning on an unknown number, as `(0) <= (n)`;
    the shortcut gives the same answer, and a file can't redeclare it.
52. (done) A long list checks on a test thread's 2 MB stack: 20,000 parts
    in 7 seconds, unoptimized. It was not the evaluator's recursion that
    overflowed first, but copying and freeing values:
    - Copying a value copied every list inside it, and each call copies
      its environment, so checking was quadratic and deep. A constructor's
      arguments, a list's items and a blocked call's parts are now shared
      (`Values`, `Items`), and the rest of a list is the same items, one
      further on.
    - Freeing a list of n items freed n nested values, one inside another.
      `Values` frees them in a loop.
    - Evaluating still recurses once per item a function walks; `evaluate`
      and `read_back` grow the stack on the heap when it runs low
      (`stacker`, as rustc does). It still builds for wasm.
    The 256 MB threads in `anyx-config` and its tests are gone.

### Typed Rust from a schema

53. (done) `anyx-core-generate SCHEMA --rust-config` generates the types
    `ROOT` reaches and `read (source) -> Result<Score, Vec<Problem>>`. It
    embeds the schema's files and checks with `anyx-config`, so
    constraints only a dependent type states still hold, with the same
    messages. `anyx_config::Schema::json` turns the checked value into the
    JSON the generated types read, with the encoder the shell's client
    used, now `Schema::json` in the generator. Compiling the constraints
    to Rust may come later, as a speed-up tested to agree with the checker.
54. (done) For a config, the generator leaves out the functions, the RPC
    parts, and a field only checked: one whose type names another field's
    value, such as `checked`. A field named `kind` is `kindField` in JSON
    everywhere, since `kind` names the constructor; Poentaro's `Part` has
    one, and serde refused it.
55. Variant names written in the schema: `"Tenor" as "T" (notes) with
    [...]` became `AsWith`. Name it in the schema, as Poentaro's grammar
    does with `abbreviated:`.
56. Compile `LAMBDA`. The generator skips functions whose body has one.

### Error messages

57. (done) A constraint's problem points at the mistake, such as
    `"Tenro"` in `visible parts ["Tenro"]`, not at the whole file. The
    problem carries the literals written in it; when the file writes just
    one of them, once, the problem points there, and otherwise at the
    whole value. This only chooses where to point. Values carrying spans
    through `MATCH` and calls would cover a problem whose literal is
    written twice, or a computed one; not needed yet.
58. (done) A value of the wrong type says what fits, where it is written:
    `score.anyx:7:16: `"15"` is `Text`, where `Natural` is expected`. A
    config value is lowered with `lower_value`, which wraps each part in
    `Term::Located`; evaluation looks through it, and a checking error
    inside it becomes `CheckingError::At`, the innermost part's span.
    Schemas are lowered without it, so nothing else sees it.
59. (done) An unknown name suggests the nearest one the file can use, with
    as many slots and a few letters off (Levenshtein distance up to a
    quarter of its length): "unknown name `subtitel _`; did you mean
    `subtitle _`?".

### The Poentaro schema

60. (done) `sound (chimera soprano)` and `sound (choir aahs)` replace
    `program (number)` and `voice (name)`: a sound is one of the four
    Chimera voices or a General MIDI program by name, numbers spelled
    out (`electric piano one`). A percussion part's General MIDI key is
    `drum (acoustic snare)`. Poentaro's converter maps its numbers to
    these names.
61. Update Poentaro PR #201 to the current core. It serves the web app's
    API, not scores, so it is protocol work, not config.

### The core

62. (done) A config file's top-level record without braces: when `ROOT`
    is a record, a file may be its entries alone, `title "Demo", parts [
    … ]`, or the braced record.
63. (done) `(names) each turned into (LAMBDA name IS (name) is not a
    part)` works out its result type. An implicit may be a function
    type's result in a parameter's type, `(change AS ((it AS item) TO (|
    result AS Type |)))`, and a `LAMBDA` argument's type is worked out
    from its body, synthesized with its parameter's type once that is
    known. A body that is a `MATCH` has no type of its own, so
    `_ each as _ by _`, which names the result, stays for it.
64. Termination for a parser, which recurses on what's left of its input,
    not a structural part of it: fuel, or well-founded recursion, a new
    core construct that needs approval.

65. (done, not reproduced) The TypeScript target seemed to take over 10
    minutes on the Poentaro schema. Run directly, it takes 0.07 seconds;
    the slow run went through `cargo run`, likely waiting on the build
    lock.
66. (done) The core writes `:`, `->` and `=` for `AS`, `TO` and `IS`:
    `FUNCTION (m : Natural) plus (n : Natural) : Natural = ⁽...`. `:` and
    `->` are the core's; `=` stays free, as a definition is `_ : _ = _`.
    A head or a body that is itself a symbol call is grouped. The steps
    above still write the old keywords.
67. (done) Poentaro's styles move into `metadata { …, styles { title { … },
    lyrics { … } } }`, so a style isn't named `… style` fifteen times. It
    stays under `metadata` so a preset's `overriding { … }` still
    overrides styles.
68. (done) Part options and preset settings become records with `unset` fields,
    as the metadata is: `"Tenor" as "T" (notes) with { octave -1 }` and
    `preset "P" with { visible parts ["S1"] }`. A list lets an option
    repeat, `[octave -1, octave 2]`; a record can't.
69. (done) A field's default goes on its holes, as `_ : _ = _`:
    `optional field (x : Integer = 2) and (y : Integer = 4)` and
    `(restarts : Restart policy = always restart)`, instead of
    `DEFAULT optional field 2 and 4`, which repeats the field's words.
    Every hole of a field has a default, or none does: a file writes the
    whole phrase or leaves it out. A default may still use earlier
    fields. Only a record has optional things: optional parts `[ … ]` of
    functions, constructors and `DATA` go. A call writes every part, and
    what may be left out is a field of a record argument, whose braces
    give the commas: `fd / find [file] { matching "\\.rs$", in ["src"],
    (including hidden ones) }`. The prelude's `Duration` function, now
    six optional parts, becomes `duration { 1 hours, 30 minutes }`: a
    record of the parts written, each defaulting to 0, turned into the
    one form, milliseconds.
    Poentaro's parts and presets split each into a constructor with the
    part and one without; `play` takes a record, `play "Verse" { with
    lines ["w" line 2], (with only ["S"]) }`, where `without` and `with
    only` are one field's choices.
70. Tables in base anyx, drawn with box-drawing characters:

    ```
    │ display     │ abbreviation │ kind    │
    ├─────────────┼──────────────┼─────────┤
    │ "Soprano 1" │ "S1"         │ (notes) │
    │ "Tenor"     │ "T"          │         │
    ```

    `│` divides cells and a `├─┼─┤` line ends the header, so both carry
    meaning; where the borders stand doesn't, and the formatter redraws
    them. The header is optional, each row is one line, and a row with
    a different number of cells is a parse error. The parser reads the
    grid alone, with no schema. The core reads it by its expected type:
    with a header, a list of records whose fields the header names, an
    empty cell leaving its field out; without one, a list of lists.
    Other shapes come from functions over those lists. Open: user macros
    or only these built-in readings, and tables as `MATCH` cases (the
    cells are patterns, and the match is checked to be exhaustive).
71. Proposed, not yet approved: `LET` keeps its definition, as in Agda,
    Lean and Coq. It lowers to a one-case `MATCH`, whose bound name gets
    a fresh value, so `LET n BE 3 IN ((n) needs (reflexivity of (n)))`
    fails where `(3) needs (reflexivity of (3))` checks. Bind the
    subject's value when the pattern only binds a name.
72. (done) `FUNCTION` is dropped. A definition is `name : Type = value`, a
    shape nothing else at the top has, and many aren't functions: `three :
    Natural = 3`. `RECORD … WITH` goes too, since a record type is
    structural and its name only an alias: `Range : Type = ⁽RECORD {
    between (low : Natural) and (high : Natural) }`. `RECORD { … }` stays
    as the record type: in it `(low : Natural)` binds `low`, while in a
    value it is an ascription, and lowering resolves names before
    checking, so the tree must say which. `DATA` keeps its keyword: it
    makes new constructors, which no shape says.
    `SERVER read (path : Path) : Document` and `CALLABLE` mark a definition
    without it as well. Steps before this one show the old syntax.
    `List of _` stays prefix, as it reads in English order when nested.
73. Idea: Poentaro's notes as a raw string that the schema names a
    reader for, `score (jianpu) """…"""`, so the schema can check the
    notes against the parts and report at a note. Base anyx still reads
    a string.
74. (done) A one-slot field may leave out its binder, which is then the field's
    words with the hole left out (field punning): `title (Text = "")`,
    `parts (List of (Part) = [])`, `(Visibility = unset) resting parts`
    binding `resting parts`, `at most (Measures = unset) per system`
    binding `at most per system`. One rule wherever the hole stands; a
    binder that reads poorly is written out, as now. A field of several
    slots, and an unnamed field, still name their binders.
75. Proposed, not yet approved: records out of the kernel. `RECORD` is a
    macro, built in for now; once macros can build declarations whose
    names come from a field's head, it can be defined in user space.
    `RECORD People WITH { prefix (y : Int), multi sloted (a : Int) (b :
    Int), (x : Int) postfix }` expands to, like Haskell's `makeLenses`:
    - one `DATA` of one constructor holding every slot in order, `DATA
      People WITH [People (y : Int) (a : Int) (b : Int) (x : Int)]`, so
      a field's type may still name an earlier one (a telescope);
    - a setter per field, the record first: `me₎ prefix 3`, `me₎ multi
      sloted 1 2`, `me₎ (5) postfix`. A field others depend on gets no
      setter of its own (a type-changing update);
    - a getter per slot, postfix and named by its binder: `me₎ y`,
      `me₎ a`, `score₎ metadata₎ title` reading as a path. A punned
      field (step 74) reads and sets with the same words: `layout₎
      resting parts`, `layout₎ (hide) resting parts`;
    - a pattern per field, its head: `LET multi sloted (a) (b) BE me
      IN a + b`, which needs patterns that aren't constructors.
    For config, `{ title "Demo", (hide) resting parts }` stays the way to
    write a value, lowered by the expected type to the constructor: a
    setter chain can't say a required field is missing or a field is
    set twice, and a file is mostly values. Errors name fields, never
    the expansion (`People _ _ _ _`, `_ prefix _`). Open: records become
    nominal, so a schema names every nested record (no anonymous
    `RECORD { }`); getters such as `_ title` are global postfix
    functions told apart by type, which makes completion noisy; an
    unnamed field's setter would be `_ _`; the code generators must see
    through the expansion to the fields.
    The other way considered: lower a record to nested dependent pairs
    of labelled parts, `(title : Labelled "title" (Text)) × …`, which
    keeps records structural. Either way lowering becomes type-directed,
    checking ahead of the kernel what `record_checking.rs` checks now,
    and the kernel may need eta, so a record rebuilt from its fields is
    the record.
76. Idea: a function parameter is declared by its head, as any function
    is, and called by it in the body: `FUNCTION (list : List of
    (Integer)) map (f (x : Integer) : Integer) : List of (Integer) = …`
    calls `f (item)`. A caller passes a function by writing a head and
    `= body`: `(numbers) map (f (x) = x + 1)`. Heads are anyfix, so
    `(numbers) folded from 0 by ((total) plus (item) = total + item)`.
    The caller's head needn't match the parameter's words; only the
    shape (its slots and their types) is checked. A caller may also write
    the underscore short form, `(numbers) map (_ + 1)`, each `_` a slot
    in order.
77. (done) A binder in a pattern that is spelled like a constructor, as `notes
    ⁽notes` in a record pattern where `notes` is a constructor of `Part
    kind`, matches that constructor, and the error reads "MATCH and
    constructor patterns need a fully applied declared data type". Say
    instead that `notes` is a constructor of `Part kind`, not of the
    field's type, and suggest another binder.
78. (done) The termination checker counts a call of an overloaded name as a call
    of every overload, so `problems in (styles : Styles)` calling
    `problems in ⁽title` (the `Style` overload) looked like recursion
    through `problems in (metadata : Metadata)`. Count only the overload
    the checker chose.
## Later

- Goal: model a Poentaro score in the core. The file's structure
  (metadata, parts, sequence) becomes typed anyx values; the score body
  stays `Text`; a sequence refers to parts by value, so a missing part is
  a name error. The editor runs `anyx-core` compiled to wasm inside
  `jianpu-wasm`, checks on each edit, normalizes, and decodes the value
  into the generated Rust types. To cut the ceremony of `FUNCTION soprano
  AS Part IS ...`: flatten the `Part` constructors, and pick one of
  an optional `AS` on a function without parameters (preferred), `LET`
  scoping, or declaration macros (these need a hygiene exception).
- Discuss: traits or type classes, or first-order ML modules with
  dictionary passing.

- Record projections: each field of a record without parameters gets
  `id of (summary)`, defined by a `MATCH`, as an overload (step 24).
- Effects: monads as library types, or effect rows.
- More universe levels, only if two prove too few, and whether `MATCH`
  stays in the core or becomes recursors.
