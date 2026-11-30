---
title: "SERVER and CALLABLE mark the client–server boundary, as an experiment"
author: Wongjiahau
date: 2026-11-29
id: l-b952d9d3
scope: repo
status: active
src: agent
---

## Decided

- The schema says who provides and who calls, instead of the generator
  guessing from shape. `SERVER DATA` is a postulated type, which the
  kernel holds as a constructorless primitive like `Text`, so no `MATCH`
  takes it apart. `SERVER FUNCTION` is the old bodiless function.
  `CALLABLE FUNCTION` is an entry point; its body runs on the server.
- Two rules keep the boundary sound. A `SERVER` function's type must be
  evidently inhabited, reading each `SERVER` type as having one value, as
  Lean's `opaque` asks. Otherwise `SERVER FUNCTION oops : Never` proves
  anything. And a `CALLABLE` type can't reach anything `SERVER` once
  aliases unfold, by name or through the fields of the data it names,
  however deep; its body may. Checking only names let `Account` leak
  inside a `Profile` record.
- Operation files, as GraphQL documents or sqlc queries: a file that `USE`s
  a schema and declares `CALLABLE` functions. An operation's type must be
  concrete once normalized, so the client knows it without the values it
  sends. A dependent type is fine if it normalizes, so `Shape of (pick)`
  for a fixed pick is allowed, but not one that depends on an argument.
- The user wanted it tried in PR #99, to revert if we don't like it.

- `SERVER` functions' types must be concrete too (step 39), so every type
  is computed in anyx. The generator splits a `SERVER` function on a
  fieldless enum its types depend on, one typed method per constructor,
  and refuses one whose type still depends on an argument. A GraphQL pick
  then stays in the schema: the server stores plain files, normalizing an
  operation evaluates the pick, and a recursive walk left over is compiled
  specialized to it.

## Tried and ruled out

- Shipping client-built queries at run time, as SQL does: that needs
  quotation, a server that checks every term it gets, and cost bounds.
  Fixing operations at build time gives the server only queries it was
  built with.
- A GraphQL selection as a `List`: the kernel leaves a `MATCH` on a `[ ]`
  literal stuck, since the literal doesn't say its item type. The
  experiment uses its own `Pick` data instead.

## Watch out

- A `SERVER` function whose result was computed from an argument returned
  JSON, read back by `erase`, which panics on a wrong shape. Step 39 rules
  it out; Poentaro's `serve` still uses `erase` (step 36).
- A `SERVER` function whose type depends on an argument no enum split
  fixes is split per use: each operation's call, with its arguments known
  at build time, gets a server method typed exactly, as
  `files_picking_name_then_size_then_done`. So the server sees the pick
  and reads only those columns. Optional fields were ruled out: the user
  wants the generated server and client both type-safe, and the server
  could leave out a field it was asked for.
- The inhabitation check is conservative: an indexed family counts only if
  a constructor's indices are binders or equal closed values, so
  `Caller for (access)` with `access` unknown isn't inhabited.

In the code: `crates/anyx-core/src/kernel/boundary.rs`, the generator's
`Operation` in `anyx-core-generate/src/model.rs`, the fixtures under
`anyx-core-generate/tests/fixtures/graphql` and `sql`, and `core/TODO.md`
step 38.
