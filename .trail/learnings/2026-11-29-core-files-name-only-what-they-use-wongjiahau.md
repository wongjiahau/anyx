---
title: "Core files load transitively but name only what they use, and a prelude is implicit"
author: Wongjiahau
date: 2026-11-29
id: l-3f9a1d62
scope: repo
status: active
src: agent
---

## Decided
- Files are joined by `USE "relative path"`. Declarations are private unless written `PUBLIC`. There is one flat namespace, and cycles are an error. The user approved both as new core constructs.
- Loading is transitive, because a dependent checker needs every definition to compare types (Lean is the same). Naming is not: a file can write only its own names and the `PUBLIC` names of files it `USE`s directly, so removing a `USE` in one file never breaks another.
  - Lean names transitively too, because its environment is global (instances, notation, simp lemmas). The core has none of that.
- No scoping or qualified imports yet: overloading already separates same-name declarations of different types. `USE … AS billing` waits for a real clash.
- A prelude written in the core (`Boolean`, `Nothing`, `Never`, `Optional (item)`) is loaded into every file implicitly, like the built-in `Natural`. Opting out, as with Rust's `no_std`, comes later.
- `Instant` and `Duration` stay in Poentaro. They are empty placeholders, and what they mean is the generator's mapping, not the core's.

## Watch out
- The file suffix (`.core.anyx` or `.idl.anyx`) was still undecided when this was written.

- `lower_document` stays one file without the prelude, for tests; `files::load` is what the CLI and generators use, so a schema that declared its own `Boolean` now gets a duplicate declaration.

In the code: core/TODO.md steps 30 and 31; crates/anyx-core/src/files.rs (loader), lowering.rs `hidden` (visibility), crates/anyx-core/prelude.anyx.
