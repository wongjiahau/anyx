---
title: "anyx config: schemas declare fields as they are used, and a bare word is never text"
author: Wongjiahau
date: 2026-12-03
id: l-3a9e51c2
scope: repo
status: active
src: agent
---

## Decided

- anyx becomes a data and config format (against JSON, YAML, TOML), in
  `config/`. Its schema language is itself anyx config, as JSON Schema is
  JSON; `config/schema.anyx` is the meta-schema and checks itself.
- A schema declares a field as it is used, with types in the slots:
  `limited to (decimal) cores` declares what `limited to 0.5 cores` fills.
  Chosen so that a schema reads like the files it checks.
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
- Unlike core records, a config entry whose name no field has may fill a
  free field that is a value alone (`{ notes }` fills `(Part kind)`). The
  same rule as variant cases; it keeps `{ (notes) }` from being needed.

In the code: `config/src/lib.rs` (`written`, `check_record`,
`check_variant`), `crates/anyx/src/format.rs` (`same_nodes`,
`grouped_anyway`).
