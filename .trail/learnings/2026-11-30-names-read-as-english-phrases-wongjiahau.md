---
title: "Names read as English phrases: values where English puts them, describing values as adjectives before the noun"
author: Wongjiahau
date: 2026-11-30
id: l-e02a8e70
scope: repo
status: active
src: agent
---

## Decided

- An anyx name reads aloud as an English phrase, never as key-value pairs.
  The point of anyx is names that need no mental translation between what
  a reader thinks and what the code says.
- A value goes where English puts it, often first, as a number with its
  unit: `(milliseconds: Integer) milliseconds since the epoch`,
  `30 seconds`, `1 hours 30 minutes`, not `milliseconds since epoch
  (milliseconds: Integer)`.
- Values that describe a type are attributive adjectives before its head
  noun, in English adjective order, who it is for first and what it does
  closest to the noun: `(public) (read only) Endpoint returning (File)
  failing with (Lookup error)`, not `Endpoint returning (File) failing
  with (Lookup error) access (public) effect (reads)`.
- So such values are named as adjectives: `authenticated`, not
  `bearer`; `read only`, `idempotent`, `writing`, not `reads`,
  `writes`.

## Watch out

- A slot introduced by its own parameter's name, as `access (x)` or
  `effect (x)`, is the key-value smell: rephrase it.
- Read a call of a new name aloud before proposing it, and match the
  phrasing of the names around it.

In the code: `crates/anyx-core/prelude.anyx` (`Instant`, `Duration`).
The parser accepts leading slots side by side, so `DATA (access: Access)
(effect: Effect) Endpoint returning (response: Type) failing with (error:
Type) : Kind WITH [...]` parses and checks.
