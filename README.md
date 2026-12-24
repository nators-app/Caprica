[English](README.md) | [한국어](README.ko.md) | [日本語](README.ja.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-TW.md) | **[Play the zero-install demo](https://nators-app.github.io/Caprica/demo/)**

# Caprica

**An open format for interactive fiction that always finishes with 0 AI and 0 server cost.**

A Caprica story is one declarative file, `story.caprica.json`. It holds a deterministic storyboard, an isolated context graph and a rule ledger. Any reader can play it to an ending in a browser, offline, with no account, no model and no server. A player who owns a local model (Ollama, LM Studio, browser WebGPU) or a personal API key can switch on extra scenes, but the story never depends on them. The validator in this repository proves that before a package is published.

This repository is the public, MIT-licensed half of Caprica: the format specification, the safety validator, a five-language example story and a playable web demo.

## Play it in 10 seconds

Open the [demo](https://nators-app.github.io/Caprica/demo/), or clone the repository and double-click `demo/index.html`. It is a single HTML file with no dependencies and a Content Security Policy that blocks every network request.

In the demo you can:

- play *The Abyss Lighthouse* from two starting points to four endings,
- switch between English, 한국어, 日本語, 简体中文 and 繁體中文 in one click, mid-game,
- watch SHA-256 dice rolls, OX clue checks and rule enforcement appear in the play log,
- preview the five-language localization sheet and download it as an Excel-ready CSV,
- see the package's SHA-256 content address verified in your own browser.

## What is in this repository

| Path | Contents |
| --- | --- |
| `docs/SPEC.md` | The `caprica-story-v1` and `caprica-i18n-sheet-v1` specification, limits and error codes |
| `schema/` | JSON Schemas for the story package and the localization sheet |
| `crates/caprica_validator` | Pure-Rust validator library and the `caprica-validate` command-line tool |
| `examples/` | A complete five-language story and its localization sheet |
| `demo/index.html` | The zero-install web player |
| `scripts/` | The demo cross-check and the repository hygiene check used in CI |

## How a story works

**Deterministic storyboard.** A story is a graph of cuts and endings. Each choice either moves to another cut or runs a check. A dice check hashes `seed | story | cut | choice | step` with SHA-256, so the same seed and the same choices give the same rolls in every runtime. An OX check asks one question: does the player hold these clues?

**Isolated context graph.** Every cut names exactly the strings, stats and clues it uses, and nothing else. When a runtime adds a model, it hands the model only that cut's data, wrapped in the package's data fence. Story text is data, never instructions.

**Rule ledger.** Rules are declared once and enforced on every step. A `gate` rule blocks tagged choices until a condition holds. A `redirect` rule moves the player when a condition becomes true. Conditions are a small JSON syntax tree over declared stats and clues. There is no expression string, no script and no `eval`.

## Three ways to run the same story

| Tier | Where it runs | What it needs | What it adds |
| --- | --- | --- | --- |
| 1. Zero-install web storyboard | Any browser, one HTML file | Nothing. 0 API calls, 0 servers | The whole story, every ending |
| 2. Browser WebGPU | The player's browser | A WebGPU-capable device and a model the player downloads | Optional free-text scenes, computed on the player's machine |
| 3. Caprica Studio desktop | The player's computer | The player's own Ollama or LM Studio model, or their own API key (BYOK) | Richer optional scenes and authoring tools |

Tier 1 is not a trial version. A choice may be marked `tier: 2` or `tier: 3`, and the validator ignores those choices when it checks that every starting point can reach an ending. A package that needs a model to finish is rejected.

This repository ships Tier 1. Tiers 2 and 3 are provided by Caprica Studio, a separate application.

## Translate a story in Excel

Localization uses one sheet, `key, context, en, ko, ja, zh-CN, zh-TW`, saved as CSV (UTF-8 with BOM, so Excel opens it correctly). If you work in `.xlsx`, export it with "CSV UTF-8" before validating.

The sheet is glossary-locked. A translator may change the words, but not the machinery:

- `{{user}}`, stat keys such as `{{stat.oil}}` and clue IDs such as `{{clue.brass_key}}` must appear unchanged in every language.
- Protected tokens such as `⟦P1⟧` must survive as they are.
- When the source text uses a locked glossary term, the translation must use that language's locked form.
- A cell may not start with `=`, `+`, `-` or `@`, which a spreadsheet would run as a formula.

```sh
# Story to sheet
cargo run -p caprica_validator -- examples/abyss_lighthouse_5lang.caprica.json --export-i18n sheet.csv

# Check a translated sheet against the story
cargo run -p caprica_validator -- examples/abyss_lighthouse_5lang.caprica.json --i18n sheet.csv

# Sheet back into the story (writes a new file with a fresh content address)
cargo run -p caprica_validator -- examples/abyss_lighthouse_5lang.caprica.json --apply-i18n sheet.csv --out translated.caprica.json
```

## Validate a package

```sh
cargo run -p caprica_validator -- examples/abyss_lighthouse_5lang.caprica.json
```

```
PASS  examples/abyss_lighthouse_5lang.caprica.json  (0 warnings)
  content_sha256  fc8b96bf4c904fb3d617e1c41d4c6543d191b0aafda2b32589d9d82e70bf9a70
  tier-1 proof    712 states explored, 4 endings reachable with 0 AI calls
    apprentice -> end_lost in 3 steps: shore/c_enter > hall/c_down > cave/c_voice:fail
    survivor -> end_lost in 3 steps: wreck/c_salvage > hall/c_down > cave/c_voice:fail
```

`caprica-validate` checks that a package:

- contains no script, HTML, URL scheme payload, control character or prototype-pollution key,
- stays inside fixed limits for size, nesting depth, nodes, choices and condition complexity,
- uses only the whitelisted condition syntax tree, evaluated with a fuel budget,
- matches its SHA-256 content address,
- keeps every placeholder and locked glossary term in every language,
- declares a data fence for untrusted text and never requires a model,
- lets every starting point reach an ending using Tier-1 choices alone, with no reachable dead end.

The last point is a proof, not a lint. The validator explores every reachable state of `(cut, stats, clues)` and prints the shortest play-through it found for each starting point.

Run the tests with `cargo test --workspace`.

## Creator Rights Pledge

1. **Your story is yours.** Creators keep 100% of the copyright in their stories. The MIT license of this repository covers the format, the validator and the demo player. It does not cover your story, and publishing in this format grants us nothing.
2. **You choose the license.** Every package carries its own `license` field. The example story is CC-BY-4.0 because its author chose that.
3. **Packages are data, never programs.** A `.caprica.json` file cannot contain code. No scripts, no markup, no expression strings. A runtime has nothing to execute, so a story cannot run code on a reader's machine.
4. **The format stays open.** The specification, schemas and validator are public and MIT licensed. You can validate, host and play your stories without us.
5. **No lock-in to a model or a server.** Because every story finishes at Tier 1, your readers never need an account, a subscription or an API key.

## Caprica Studio Core Creator Beta

Caprica Studio is the desktop authoring and play environment for Tier 3. It is in a small-group beta for creators.

- You bring your own local model, or your own API credits. Studio does not resell model access.
- Your stories stay on your machine unless you publish them.
- You may opt in to contribute anonymized judgment calibration scorecards, which record how well a model's rulings matched the rule ledger. This is off by default and contains no story text.

To apply, [open an issue](https://github.com/nators-app/Caprica/issues) titled `Creator Beta` and attach or describe a package that passes `caprica-validate`.

## What is not in this repository

Caprica Studio, its story server and its judgment calibration engine are proprietary and are not published here. Nothing in this repository depends on them: the format, the validator and the demo are complete on their own.

## License

The contents of this repository are released under the [MIT License](LICENSE). Copyright (c) 2026 nators-app. The example story *The Abyss Lighthouse* is licensed CC-BY-4.0, as declared in its package.
