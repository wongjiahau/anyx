---
title: What a call may leave out is a record field; optional parts are gone
author: wongjiahau
date: 2026-12-10
---

## Decided

The core has no optional parts `[part DEFAULT entry]` any more: a call
writes every part of a name, and what may be left out is a field of a
record argument. `Duration` became `duration { 1 hours, 30 minutes }`,
fd's requests `find { matching "x", in ["src"] }`. For Poentaro, a
constructor with one optional piece splits into two constructors (a part
with and without `with [...]`, a preset with and without `overriding`),
and one with several takes a record: `play "Verse" { with lines ["w" line
2], (with only ["S"]) }`, where `without` and `with only` are one
unnamed field's choices, so they can't both be given. The protocol's
`DEFAULT` is a separate language and stays.

## Tried and ruled out

- Splitting `play` too: two optional parts plus `with only` would make
  six constructors.

## Watch out

- A field's `⁽` reaches the right edge, so `(lines : List of ⁽Line choice
  = [])` swallows the default: write `List of (Line choice) = []`.
- A constructor of slots only, `(display) (kind)`, has no words, so the
  code generator names it by its fields' binders, `display kind`.

In the code: `config/examples/poentaro.schema.anyx` (`Part`, `Preset`,
`Playing`, `Parts played`); `crates/anyx-core-generate/src/model.rs`
(`Constructor::kind`); `crates/anyx-core/src/lowering.rs` lost
`optional_parts`, `optional_forms` and `Declaration::Default`.
