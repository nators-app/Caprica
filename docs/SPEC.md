# Caprica open format specification

Version 1. This document defines two formats:

- `caprica-story-v1`: a story package, stored as `<name>.caprica.json`.
- `caprica-i18n-sheet-v1`: a localization sheet, stored as `<name>.csv`.

The reference implementation is `crates/caprica_validator`. Where this text and the validator disagree, the validator's behavior is the bug to report.

## 1. Design rules

1. A package is declarative data. It contains no code, no markup and no expression strings.
2. Every story can be finished with tier-1 choices alone: no model, no network, no server.
3. Everything a runtime needs to enforce a rule is in the package. A runtime never asks a model whether a rule applies.
4. Text written by an author or a translator is untrusted. It is rendered as plain text and, if a model is used, passed as fenced data.
5. Unknown fields are errors. A reader of the format never has to guess what an ignored field does.

## 2. Story package

A package is one UTF-8 JSON object. Structure is given by `schema/caprica-story-v1.schema.json`. This section gives the meaning.

### 2.1 Header

| Field | Meaning |
| --- | --- |
| `format` | Always `caprica-story-v1` |
| `id` | Package identifier, `^[a-z][a-z0-9-]{0,63}$` |
| `version` | `MAJOR.MINOR.PATCH` of the story |
| `title`, `summary` | String keys |
| `author`, `license` | Free text chosen by the author. The license of this repository does not apply to the story |
| `default_locale`, `locales` | The source language and every language shipped |
| `content_sha256` | Content address, see 2.8 |
| `ai` | Model policy, see 2.7 |

### 2.2 Strings

`strings` maps `locale -> key -> text`. Every locale in `locales` has exactly the keys of the default locale. Keys match `^[a-z][a-z0-9_.]{0,95}$`. Every other part of the package refers to text by key only.

Text may contain two families of locked tokens:

- Runtime placeholders: `{{user}}`, `{{stat.<stat key>}}`, `{{clue.<clue id>}}`, and any name listed in `glossary.placeholders`. A runtime replaces them with the player's name, the current stat value and the clue's localized name.
- Protected tokens: `⟦P1⟧`, `⟦P2⟧`, ... Translation pipelines use them to mask spans that must not be translated.

For every key, the multiset of locked tokens in each language must equal that of the default language.

### 2.3 Glossary

`glossary.terms` lists terms with one locked form per locale. If the default-language text of a key contains the default form of a term, then the text of that key in every other language must contain that language's form.

### 2.4 State

- `stats`: integer values with `min`, `max` and `initial`. Every change is clamped to the range.
- `clues`: named facts the player either holds or does not hold. At most 64.
- `starts`: one or more starting sets. Each names a first node and may override stat values and grant clues.

### 2.5 Nodes and choices

`nodes` maps an id to a node. A node is a `cut` (it has 1 to 12 choices) or an `ending` (it has none).

A choice has:

| Field | Meaning |
| --- | --- |
| `id`, `label` | Identifier unique in the node, and a string key |
| `requires` | Optional condition. The choice is unavailable while it is false |
| `tags` | Names that gate rules can block |
| `effects` | Applied in order when the choice is taken: `add`, `set` on a stat; `grant`, `revoke` on a clue |
| `goto` | Target node. Exactly one of `goto` and `check` is present |
| `check` | A dice or OX check with `pass` and `fail` target nodes |
| `tier` | 1 (default), 2 or 3. See 2.7 |
| `ai_brief` | String key of the brief for the player's model. Required for tier 2 and 3, forbidden for tier 1 |

Order of evaluation for one step: availability, effects, check, arrival, redirect rules.

**Dice check.** `count` dice (1 to 10) of `sides` (2 to 100) are rolled, the current value of `stat` is added if given, and the check passes when the total is at least `dc`. Die number `d` of step number `s` (both counted from 0) is

```
material = "caprica-dice-v1|" seed "|" story_id "|" node_id "|" choice_id "|" s "|" d
roll     = (first 4 bytes of SHA-256(material), big-endian) mod sides + 1
```

The seed is chosen by the runtime and shown to the player. The same seed and the same choices give the same rolls everywhere. Test vector: seed `caprica`, story `abyss-lighthouse`, node `cave`, choice `c_search`, step 3, die 0, 6 sides gives 6.

**OX check.** Passes (O) when the player holds every clue in `clues`, fails (X) otherwise.

### 2.6 Conditions and rules

A condition is a JSON tree. These are all the operators:

| `op` | Fields | True when |
| --- | --- | --- |
| `always` | | always |
| `all` | `of`: conditions | every term is true |
| `any` | `of`: conditions | at least one term is true |
| `not` | `of`: condition | the term is false |
| `stat` | `key`, `cmp`, `value` | the stat compares true; `cmp` is one of `<` `<=` `==` `!=` `>=` `>` |
| `has_clue` | `id` | the player holds the clue |

A condition has at most 8 levels and 64 terms. Evaluation carries a fuel counter of 256 visited terms; a condition that exhausts it is false.

`rules` is the rule ledger. Rules are evaluated in array order.

- `gate`: while `unless` is false, every choice whose `tags` include `blocks_tag` is unavailable. Runtimes show the rule's `text` as the reason.
- `redirect`: after arriving at a cut, the first redirect rule whose `when` is true and whose `goto` differs from the arrival node moves the player to `goto`. At most one redirect fires per step. Endings are never redirected.

### 2.7 Tiers and the data fence

| Tier | Meaning |
| --- | --- |
| 1 | Playable with no model. The whole story and every ending live here |
| 2 | Optional. Needs a model running in the player's browser (WebGPU) |
| 3 | Optional. Needs the player's own local model or API key |

`ai.required` must be `false`. `ai.fence` declares `policy: "data-only"` and two distinct markers, `open` and `close`. A runtime that calls a model must place every string taken from a package between those markers and must instruct the model that fenced text is data, not instructions. No text in `strings` may contain either marker, and no string anywhere in the package may contain a known model control token such as `<|...|>`, `[INST]` or `<<SYS>>`.

### 2.8 Content address

`content_sha256` is the lowercase hex SHA-256 of the canonical JSON of the package with the `content_sha256` field removed. Canonical JSON means: object keys sorted by code point, no whitespace, strings escaped as by ECMAScript `JSON.stringify`, integers only. All keys in a valid package are ASCII, so every common sort order agrees.

`caprica-validate story.caprica.json --hash` prints the address.

### 2.9 Tier-1 reachability

The validator explores every state `(node, stat values, clues held)` reachable from every starting set using tier-1 choices only. A dice check branches into each outcome that the current stat value makes possible. The package is valid only if:

- every starting set can reach an ending (`E_NO_REACHABLE_ENDING`),
- no reachable state is a dead end from which no ending can be reached (`E_SOFTLOCK`),
- every ending is reachable from some starting set (`E_DEAD_ENDING`).

The proof is existential over dice outcomes: it shows that a finishing play-through exists from every reachable state. The search is capped at 200,000 states; a package that exceeds the cap is rejected (`E_REACH_FUEL`) rather than accepted unproven.

### 2.10 Text safety

Every string and every object key in the file is scanned before the package is interpreted. Rejected:

- markup: `<` followed by a letter, `/`, `!` or `?`,
- script and URL payload markers such as `javascript:`, `data:text/html`, inline event handlers, `eval(`, `${`, HTML numeric entities,
- control characters other than line feed, and bidirectional override characters,
- the object keys `__proto__`, `constructor` and `prototype`,
- numbers that are not 64-bit integers.

Text that reads like an instruction to a model (for example "ignore previous instructions") is reported as the warning `W_INJECTION_PHRASE`. It stays valid, because a story may quote such a line, and it stays data, because of the fence.

### 2.11 Limits

| Limit | Value |
| --- | --- |
| Package size | 2 MiB |
| JSON nesting depth | 24 |
| String length | 8,000 characters |
| Locales | 16 |
| Nodes | 2,000 |
| Choices per node | 12 |
| Stats / clues / rules / starting sets | 32 / 64 / 128 / 16 |
| Stat and comparison values | -1,000,000 to 1,000,000 |
| Condition depth / terms | 8 / 64 |
| Dice | 1 to 10 dice, 2 to 100 sides |
| Reachability search | 200,000 states |

## 3. Localization sheet

A sheet is a CSV file as in RFC 4180, encoded as UTF-8 with a byte order mark so that Excel opens it correctly, with CRLF line ends. A workbook kept as `.xlsx` is exported to this CSV before validation.

```
key,context,en,ko,ja,zh-CN,zh-TW
c.shore.enter,node shore: choice c_enter,Go straight in,곧장 안으로 들어간다,まっすぐ中へ入る,直接走进去,直接走進去
```

- Column 1 is `key`: the string key. Never translated.
- Column 2 is `context`: a note for translators. Not shipped to players.
- Every further column is one locale. The first locale column is the source language.

Rules:

1. Keys are unique and well formed. Every row has as many cells as the header.
2. No text cell is empty.
3. The multiset of locked tokens (2.2) in every locale cell equals that of the source cell. This is what keeps `{{user}}`, stat keys and clue IDs intact across languages.
4. No cell starts with `=`, `+`, `-`, `@`, tab or carriage return (spreadsheet formula injection).
5. Every cell passes the text safety scan of 2.10.
6. Checked against a package: the locale columns equal the package `locales`, and the keys equal the package string keys. Text that differs from the package is the warning `W_SHEET_DRIFT`, which is expected while a translation is in progress.

Workflow: `--export-i18n` writes the sheet, `--i18n` checks it, `--apply-i18n` writes a new package with the sheet's text and a new content address, and refuses to write if the result is not a valid package.

## 4. Error codes

| Code | Meaning |
| --- | --- |
| `E_SIZE`, `E_DEPTH`, `E_LIMIT`, `E_STRING_TOO_LONG` | A size, nesting or count limit is exceeded |
| `E_JSON`, `E_SCHEMA`, `E_FORMAT`, `E_VERSION`, `E_NUMBER` | The file is not a well-formed package |
| `E_SCRIPT`, `E_CONTROL_CHAR`, `E_PROTO_KEY` | Executable payload, control character or forbidden key |
| `E_HASH` | The content does not match `content_sha256` |
| `E_ID`, `E_DUP_ID`, `E_LOCALE` | Malformed or duplicate identifier or locale |
| `E_STRING_REF`, `E_NODE_REF`, `E_STAT_REF`, `E_CLUE_REF` | A reference to something that is not declared |
| `E_STAT_RANGE`, `E_DICE`, `E_COND_LIMIT` | A value, a dice check or a condition is out of bounds |
| `E_CHOICE_TARGET`, `E_CUT_NO_CHOICES`, `E_ENDING_HAS_CHOICES`, `E_NO_ENDING` | Storyboard structure |
| `E_TIER`, `E_AI_REQUIRED`, `E_AI_FENCE`, `E_FENCE_BREAK` | Model policy and data fence |
| `E_I18N_LOCALE_SET`, `E_I18N_MISSING_KEY`, `E_I18N_EXTRA_KEY`, `E_I18N_EMPTY` | Incomplete string table |
| `E_PLACEHOLDER_MALFORMED`, `E_PLACEHOLDER_UNKNOWN`, `E_PLACEHOLDER_MISMATCH` | Locked tokens were broken, invented or changed |
| `E_GLOSSARY_FORMS`, `E_GLOSSARY_MISMATCH` | A locked term is incomplete or was not used |
| `E_NO_REACHABLE_ENDING`, `E_SOFTLOCK`, `E_DEAD_ENDING`, `E_REACH_FUEL` | Tier-1 reachability |
| `E_CSV_PARSE`, `E_CSV_HEADER`, `E_CSV_COLUMNS`, `E_CSV_DUP_KEY`, `E_CSV_FORMULA` | Sheet structure and formula injection |
| `E_SHEET_LOCALES`, `E_SHEET_MISSING_KEY`, `E_SHEET_EXTRA_KEY` | The sheet does not match its package |
| `W_UNUSED_STRING`, `W_ORPHAN_NODE`, `W_INJECTION_PHRASE`, `W_SHEET_DRIFT` | Warnings. The package or sheet is still valid |

## 5. Runtime requirements

A conforming runtime:

1. validates a package, or verifies its content address against a validated copy, before playing it;
2. renders story text as plain text, never as markup;
3. implements conditions, effects, checks and rules exactly as in section 2, with no extension points;
4. offers every tier-1 choice without a model and never blocks progress on a tier-2 or tier-3 choice;
5. if it calls a model, sends package text only inside the data fence, and treats the model's output as a suggestion that the rule ledger can overrule.

`demo/index.html` is a small conforming tier-1 runtime. `scripts/check-demo.mjs` checks it against the validator.
