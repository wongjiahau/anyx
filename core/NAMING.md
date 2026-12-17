# Naming in the anyx core

A name in anyx is written around its values, so a call can read as an
English phrase. Use that: a reader should understand a call without
translating it in their head. Code is read far more than it is written.

## 1. Read a call aloud

A call is an English phrase, never a list of keys and values.

```
## No: each slot is introduced by its own parameter's name.
Endpoint returning (File) failing with (Lookup error) access (public) effect (reads)
## Yes
(public) (read only) Endpoint returning (File) failing with (Lookup error)
```

A word before a slot that only repeats the slot's name, as `access (x)`,
`content (x)` or `effect (x)`, is the smell. Rephrase it.

## 2. Put a value where English puts it

Often that is first, followed by its unit.

```
30 seconds
duration { 1 hours, 30 minutes }
(milliseconds : Integer) milliseconds since the epoch   ## not: milliseconds since epoch (milliseconds)
(paths : List of (Text)) taken by other files
```

## 3. Describing values are adjectives before the noun

Values that say what kind of thing a type is go before its noun, in English
adjective order: who it is for, then what it does, closest to the noun.
Name those values as adjectives, so the phrase reads.

```
DATA Access WITH [public, authenticated],          ## not: [public, bearer]
DATA Effect WITH [read only, idempotent, writing],  ## not: [reads, idempotent, writes]
(authenticated) (writing) Endpoint returning (Nothing) failing with (Never)
(authenticated) Caller
```

## 4. Verbs for what happens, nouns for what is

A function or an endpoint is a verb phrase. A type is a noun phrase. A
constructor is whichever the value reads as.

```
write (content) to file (id) at revision (revision)   ## not: write file (id) ... content (content)
create file (id) at (path) containing (content)
Shared file : Type = ⁽RECORD {named (name), containing (content)}
DATA Shared WITH [ended, file (file : Shared file), folder (folder : Shared folder)]
```

## 5. Spell words out

`PARENTHESIS`, not `PARENS`. `milliseconds`, not `ms`, in a name. A short
binder, such as `(h : Natural) hours`, is fine when the word after it says
what it is.

## 6. Don't make a call repeat what a type already says

A value that follows from another argument's type is an implicit
parameter, `(| name : Type |)`, which a call never writes (step 43 of
`TODO.md`).

```
serve (endpoint) with (credential)
## not: serve (response) failing with (error) access (access) effect (effect) at (endpoint) with (credential)
```

## 7. Use the field's own words

Pick the term a reader from that field already knows: `authenticated`,
`idempotent` and `since the epoch`, not new words for the same idea. Match
the phrasing of the names around a new one: if `move file (id) to (path)`
exists, write `move folder (path) to (new path)`, not `relocate folder`.

## 8. Parentheses before cleverness

When a call needs grouping, write parentheses or `⁽` and `₎`, as
`AGENTS.md` says. Don't invent a keyword, or a shorter name, that hides the
call tree. Extra parentheses cost only writing.

## Before proposing a name

1. Write one call of it with real values.
2. Read it aloud. Is it a phrase someone would say?
3. Does any word only repeat a slot's name? Rephrase it.
4. Does it match the names beside it?
