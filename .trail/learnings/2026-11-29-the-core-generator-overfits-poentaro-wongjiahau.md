---
title: "The core's generator overfits Poentaro: empty data, time types and entry points"
author: Wongjiahau
date: 2026-11-29
id: l-8d41c7e3
scope: repo
status: active
src: agent
---

## Watch out
- An empty `DATA` means "no values" to the checker but "opaque, the server chooses" to the generator. Together that's unsound: `MATCH account WITH []` has any type, though the server makes real accounts. Don't add more meaning to empty `DATA`; a declared opaque type (`OPAQUE DATA`, to approve) is the planned fix.
- `Instant` and `Duration` are mapped to Rust time types by name, so a user's own `Duration` with constructors is generated wrongly. Map by the declaring file, not the name.
- Entry points are inferred from a shape, not declared, so a bodied helper taking an indexed family is exposed to the client. An explicit marker (`ENTRY FUNCTION`, to approve) is the planned fix.
- The Rust dispatch layer erases response types (`Reply<Erased, Erased>`, `erase`, `unreachable!`); rustc doesn't check it.
- Code that matches requests by endpoint name (Poentaro's e2e `AppMethod = string`) isn't tied to the schema.

In the code: core/TODO.md steps 33–37; crates/anyx-core-generate/src/model.rs (`primitive`, `is_prelude`, `split`).
