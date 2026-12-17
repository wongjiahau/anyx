---
title: A value read from a config file says where it is written, and a default says it isn't
author: Wongjiahau
date: 2026-12-17
branch: feat/dependent-core-grammar
scope: repo
status: active
src: agent
---

## Decided
Each field and list item of a generated config type is wrapped with its place in the file, and a default has none. The places come from which entry the checker matched to each field, so the kernel's values carry no positions. A text's place also says what is inside its quotes, because a raw string's value drops its indentation and offsets into the value would be wrong.

What checking one file records is dropped once the file is read, and undoing a failed try costs only what that try recorded.

## Tried and ruled out
Copying everything the checker had recorded before each try that might fail. It made the first read of a 10 KB score six times slower, and each later read slower than the last, without limit. It only showed up when the same file was read many times, as an editor does.

## Watch out
A reader may need "left out" to differ from writing the default's value: in Poentaro, a part that follows another takes its octave unless it writes `octave 0`. Ask whether the value has a place.

A file with one mistake gives no value at all. Poentaro's trial showed this is what stops it from adopting config: a typo would blank the preview.

In the code: `config/src/written.rs`, `json_with_places` in `crates/anyx-core-generate/src/json.rs`, `Recorded` in `crates/anyx-core/src/kernel/evaluation.rs`, the test `reading_again_is_no_slower`.
