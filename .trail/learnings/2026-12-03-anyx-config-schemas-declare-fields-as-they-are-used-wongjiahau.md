---
title: "anyx config: a schema is anyx core with a ROOT, and a config file holds values only"
author: Wongjiahau
date: 2026-12-03
id: l-3a9e51c2
scope: repo
status: active
src: agent
---

## Decided

- anyx becomes a data and config format (against JSON, YAML, TOML), in
  `config/`.
- A schema is an anyx core document. `ROOT Score` names the type a config
  file holds, and the kernel checks the file as one value of it. This
  replaced a first schema language written in anyx config itself (fields
  declared as used, types in the slots, a self-checking meta-schema),
  because constraints such as "a sequence names only declared parts" need
  dependent types and functions, which the core already has.
- A config file holds values only: literals, lists, records and
  constructors. It calls no function, not even the schema's; only the
  schema's `DEFAULT`s compute.
- A bare run is always a constructor, a string always quoted: no guessing
  from content (YAML's Norway problem). Closed sets are constructors, open
  sets (branch names, runner labels) are text.
- Poentaro is grounded as an embedded language: its structure is a config
  schema, its notes stay a raw string in their own notation.
- Names should end with their word arguments: `are ⁽errors` reads well,
  `error₎ on ...` doesn't.

## Watch out

- The formatter used to drop the parentheses of an element alone in them,
  turning the core record `{ (any case) }`, a value, into `{ any case }`, a
  field's name. It now compares an element's grouping, except where the
  element sits alone in grouping parentheses, as in `f ((1))`.
- Constraints don't work yet as a field with a default proof,
  `(capped AS ((level) is at most 100) holds) DEFAULT obviously`: the
  kernel checks a `DEFAULT` once at the declaration, where `level` is a
  parameter, so `obviously` doesn't fit. Checking it at each use, as Lean's
  auto-bound `by decide` does, is a kernel change awaiting approval.
- An optional part of a constructor lowers to a call of a generated
  default function; `values_only` lets those through by
  `Declaration::Default`.

In the code: `config/src/lib.rs` (`Schema::value`, `values_only`),
`ROOT` in `core/core.grammar.anyx` and `lowering::Document::root`, `crates/anyx/src/format.rs` (`same_nodes`,
`grouped_anyway`).
