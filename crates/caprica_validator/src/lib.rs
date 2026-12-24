//! Caprica open-format validator.
//!
//! A `.caprica.json` story package is declarative data. This crate proves,
//! before any runtime touches it, that a package
//!
//! * contains no script, markup or executable payload,
//! * stays inside fixed size, depth and complexity limits,
//! * only uses the whitelisted condition language,
//! * matches its SHA-256 content address,
//! * keeps every placeholder and locked glossary term in every language,
//! * and can be played from every starting set to an ending with no model.

pub mod hash;
pub mod i18n;
pub mod model;
pub mod reach;
pub mod safety;

use model::{Check, Choice, Cond, Effect, NodeKind, Package, Rule};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const FORMAT: &str = "caprica-story-v1";

pub mod limits {
    pub const MAX_PACKAGE_BYTES: usize = 2 * 1024 * 1024;
    pub const MAX_JSON_DEPTH: usize = 24;
    pub const MAX_STRING_CHARS: usize = 8000;
    pub const MAX_LOCALES: usize = 16;
    pub const MAX_NODES: usize = 2000;
    pub const MAX_CHOICES_PER_NODE: usize = 12;
    pub const MAX_STATS: usize = 32;
    pub const MAX_CLUES: usize = 64;
    pub const MAX_RULES: usize = 128;
    pub const MAX_STARTS: usize = 16;
    pub const MAX_STAT_ABS: i64 = 1_000_000;
    pub const MAX_COND_DEPTH: usize = 8;
    pub const MAX_COND_NODES: usize = 64;
    pub const MAX_DICE_COUNT: u32 = 10;
    pub const MAX_DICE_SIDES: u32 = 100;
    pub const MAX_FENCE_CHARS: usize = 32;
    pub const EVAL_FUEL: u32 = 256;
    pub const MAX_REACH_STATES: usize = 200_000;
    pub const MAX_REPORTED_ISSUES: usize = 100;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub code: &'static str,
    pub path: String,
    pub message: String,
}

impl std::fmt::Display for Issue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.path.is_empty() {
            write!(f, "{}: {}", self.code, self.message)
        } else {
            write!(f, "{} at {}: {}", self.code, self.path, self.message)
        }
    }
}

#[derive(Debug, Default)]
pub struct Report {
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
    /// The content address computed from the package body.
    pub content_sha256: Option<String>,
    pub proof: Option<reach::Proof>,
}

impl Report {
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }
    pub fn has_error(&self, code: &str) -> bool {
        self.errors.iter().any(|e| e.code == code)
    }
    pub fn has_warning(&self, code: &str) -> bool {
        self.warnings.iter().any(|e| e.code == code)
    }
    pub(crate) fn err(&mut self, code: &'static str, path: impl Into<String>, message: impl Into<String>) {
        if self.errors.len() < limits::MAX_REPORTED_ISSUES {
            self.errors.push(Issue { code, path: path.into(), message: message.into() });
        }
    }
    pub(crate) fn warn(&mut self, code: &'static str, path: impl Into<String>, message: impl Into<String>) {
        if self.warnings.len() < limits::MAX_REPORTED_ISSUES {
            self.warnings.push(Issue { code, path: path.into(), message: message.into() });
        }
    }
}

/// Validates the text of a `.caprica.json` file.
pub fn validate_package_str(src: &str) -> Report {
    validate_package(src).0
}

/// Validates a package and also returns the typed model when it parsed.
pub fn validate_package(src: &str) -> (Report, Option<Package>) {
    let mut report = Report::default();
    if src.len() > limits::MAX_PACKAGE_BYTES {
        report.err(
            "E_SIZE",
            "",
            format!("package is {} bytes; the limit is {}", src.len(), limits::MAX_PACKAGE_BYTES),
        );
        return (report, None);
    }
    let src = src.strip_prefix(i18n::BOM).unwrap_or(src);
    let value: Value = match serde_json::from_str(src) {
        Ok(value) => value,
        Err(e) => {
            report.err("E_JSON", "", e.to_string());
            return (report, None);
        }
    };
    if !value.is_object() {
        report.err("E_SCHEMA", "", "the package must be a JSON object");
        return (report, None);
    }
    let depth = json_depth(&value);
    if depth > limits::MAX_JSON_DEPTH {
        report.err(
            "E_DEPTH",
            "",
            format!("JSON nesting depth {depth} exceeds {}", limits::MAX_JSON_DEPTH),
        );
        return (report, None);
    }
    scan_value(&value, "", &mut report);

    let computed = hash::content_hash(&value);
    if let Some(declared) = value.get(hash::HASH_FIELD).and_then(Value::as_str) {
        if declared != computed {
            report.err(
                "E_HASH",
                "/content_sha256",
                format!("declared {declared}, but the content hashes to {computed}"),
            );
        }
    }
    report.content_sha256 = Some(computed);

    let pkg: Package = match serde_json::from_value(value) {
        Ok(pkg) => pkg,
        Err(e) => {
            report.err("E_SCHEMA", "", e.to_string());
            return (report, None);
        }
    };

    Checker::new(&pkg, &mut report).run();

    // The proof needs sound references, but a stale hash alone must not hide it.
    if report.errors.iter().all(|e| e.code == "E_HASH") {
        reach::prove(&pkg, &mut report);
    }
    (report, Some(pkg))
}

/// Validates a localization sheet, optionally against the package it belongs to.
pub fn validate_i18n_csv(src: &str, pkg: Option<&Package>) -> Report {
    let mut report = Report::default();
    i18n::validate_sheet(src, pkg, &mut report);
    report
}

/// Returns a copy of `package` with `strings` replaced by the sheet and the
/// content address recomputed. The result still has to pass validation.
pub fn apply_sheet(package: &Value, sheet: &i18n::Sheet) -> Value {
    let mut out = package.clone();
    let mut strings = serde_json::Map::new();
    for (i, locale) in sheet.locales.iter().enumerate() {
        let mut table = serde_json::Map::new();
        for (key, (_, texts)) in &sheet.rows {
            table.insert(key.clone(), Value::String(texts[i].clone()));
        }
        strings.insert(locale.clone(), Value::Object(table));
    }
    if let Value::Object(map) = &mut out {
        map.insert("strings".to_string(), Value::Object(strings));
    }
    stamp(&mut out);
    out
}

/// Writes the correct `content_sha256` into `package`.
pub fn stamp(package: &mut Value) {
    let computed = hash::content_hash(package);
    if let Value::Object(map) = package {
        map.insert(hash::HASH_FIELD.to_string(), Value::String(computed));
    }
}

fn json_depth(value: &Value) -> usize {
    match value {
        Value::Object(map) => 1 + map.values().map(json_depth).max().unwrap_or(0),
        Value::Array(items) => 1 + items.iter().map(json_depth).max().unwrap_or(0),
        _ => 0,
    }
}

fn scan_string(text: &str, path: &str, report: &mut Report) {
    if text.chars().count() > limits::MAX_STRING_CHARS {
        report.err(
            "E_STRING_TOO_LONG",
            path,
            format!("string is longer than {} characters", limits::MAX_STRING_CHARS),
        );
    }
    if let Some((code, reason)) = safety::scan_text(text) {
        report.err(code, path, reason);
    }
}

/// Walks the raw JSON before any typing: every key and every string is checked.
fn scan_value(value: &Value, path: &str, report: &mut Report) {
    match value {
        Value::String(text) => scan_string(text, path, report),
        Value::Number(n) => {
            if !n.is_i64() {
                report.err("E_NUMBER", path, "only 64-bit integers are allowed");
            }
        }
        Value::Object(map) => {
            for (key, child) in map {
                let child_path = format!("{path}/{key}");
                if safety::FORBIDDEN_KEYS.contains(&key.as_str()) {
                    report.err("E_PROTO_KEY", &child_path, format!("key `{key}` is forbidden"));
                }
                scan_string(key, &child_path, report);
                scan_value(child, &child_path, report);
            }
        }
        Value::Array(items) => {
            for (i, child) in items.iter().enumerate() {
                scan_value(child, &format!("{path}/{i}"), report);
            }
        }
        Value::Bool(_) | Value::Null => {}
    }
}

struct Checker<'a> {
    pkg: &'a Package,
    report: &'a mut Report,
    source: &'a BTreeMap<String, String>,
    used: BTreeSet<&'a str>,
}

static EMPTY_TABLE: BTreeMap<String, String> = BTreeMap::new();

impl<'a> Checker<'a> {
    fn new(pkg: &'a Package, report: &'a mut Report) -> Self {
        Checker {
            pkg,
            report,
            source: pkg.strings.get(&pkg.default_locale).unwrap_or(&EMPTY_TABLE),
            used: BTreeSet::new(),
        }
    }

    fn run(mut self) {
        self.header();
        self.strings();
        self.ai();
        self.stats_and_clues();
        self.glossary();
        self.nodes();
        self.rules();
        self.starts();
        for key in self.source.keys() {
            if !self.used.contains(key.as_str()) {
                self.report.warn(
                    "W_UNUSED_STRING",
                    format!("/strings/{}/{key}", self.pkg.default_locale),
                    "the string is never referenced",
                );
            }
        }
    }

    /// Records a reference to a string key and checks that it resolves.
    fn sref(&mut self, key: &'a str, path: String) {
        if self.source.contains_key(key) {
            self.used.insert(key);
        } else {
            self.report.err(
                "E_STRING_REF",
                path,
                format!("string key `{key}` is not defined in the default locale"),
            );
        }
    }

    fn id(&mut self, value: &str, path: String) {
        if !safety::is_id(value, 64) {
            self.report.err(
                "E_ID",
                path,
                format!("`{value}` must match ^[a-z][a-z0-9_]{{0,63}}$"),
            );
        }
    }

    fn node_ref(&mut self, target: &str, path: String) {
        if !self.pkg.nodes.contains_key(target) {
            self.report.err("E_NODE_REF", path, format!("node `{target}` does not exist"));
        }
    }

    fn stat_ref(&mut self, key: &str, path: String) {
        if !self.pkg.stats.contains_key(key) {
            self.report.err("E_STAT_REF", path, format!("stat `{key}` is not declared"));
        }
    }

    fn clue_ref(&mut self, id: &str, path: String) {
        if !self.pkg.clues.contains_key(id) {
            self.report.err("E_CLUE_REF", path, format!("clue `{id}` is not declared"));
        }
    }

    fn header(&mut self) {
        let pkg = self.pkg;
        if pkg.format != FORMAT {
            self.report.err("E_FORMAT", "/format", format!("expected `{FORMAT}`, found `{}`", pkg.format));
        }
        if !safety::is_package_id(&pkg.id) {
            self.report.err("E_ID", "/id", "package id must match ^[a-z][a-z0-9-]{0,63}$");
        }
        let parts: Vec<&str> = pkg.version.split('.').collect();
        let numeric = |p: &&str| !p.is_empty() && p.len() <= 6 && p.bytes().all(|b| b.is_ascii_digit());
        if parts.len() != 3 || !parts.iter().all(numeric) {
            self.report.err("E_VERSION", "/version", "version must be MAJOR.MINOR.PATCH");
        }
        if pkg.author.trim().is_empty() {
            self.report.err("E_SCHEMA", "/author", "author must not be empty");
        }
        if pkg.license.trim().is_empty() {
            self.report.err("E_SCHEMA", "/license", "license must not be empty");
        }
        if pkg.locales.is_empty() || pkg.locales.len() > limits::MAX_LOCALES {
            self.report.err(
                "E_LOCALE",
                "/locales",
                format!("between 1 and {} locales are required", limits::MAX_LOCALES),
            );
        }
        let mut seen = BTreeSet::new();
        for (i, locale) in pkg.locales.iter().enumerate() {
            if !safety::is_locale(locale) || !seen.insert(locale.as_str()) {
                self.report.err(
                    "E_LOCALE",
                    format!("/locales/{i}"),
                    format!("`{locale}` is not a unique, valid locale tag"),
                );
            }
        }
        if !pkg.locales.contains(&pkg.default_locale) {
            self.report.err("E_LOCALE", "/default_locale", "default_locale must be listed in locales");
        }
        self.sref(&pkg.title, "/title".to_string());
        self.sref(&pkg.summary, "/summary".to_string());
    }

    fn known_placeholder(&self, name: &str) -> bool {
        if name == "user" || self.pkg.glossary.placeholders.iter().any(|p| p == name) {
            return true;
        }
        if let Some(stat) = name.strip_prefix("stat.") {
            return self.pkg.stats.contains_key(stat);
        }
        if let Some(clue) = name.strip_prefix("clue.") {
            return self.pkg.clues.contains_key(clue);
        }
        false
    }

    fn strings(&mut self) {
        let pkg = self.pkg;
        let declared: BTreeSet<&str> = pkg.locales.iter().map(String::as_str).collect();
        let present: BTreeSet<&str> = pkg.strings.keys().map(String::as_str).collect();
        if declared != present {
            self.report.err(
                "E_I18N_LOCALE_SET",
                "/strings",
                "`strings` must contain exactly the locales listed in `locales`",
            );
        }
        for key in self.source.keys() {
            if !safety::is_string_key(key) {
                self.report.err(
                    "E_ID",
                    format!("/strings/{}/{key}", pkg.default_locale),
                    "string keys must match ^[a-z][a-z0-9_.]{0,95}$",
                );
            }
        }

        let mut source_tokens: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for (key, text) in self.source {
            let path = format!("/strings/{}/{key}", pkg.default_locale);
            if let Some(tokens) = self.text(text, path) {
                source_tokens.insert(key.as_str(), tokens);
            }
        }

        for (locale, table) in &pkg.strings {
            if *locale == pkg.default_locale {
                continue;
            }
            for key in self.source.keys() {
                if !table.contains_key(key) {
                    self.report.err(
                        "E_I18N_MISSING_KEY",
                        format!("/strings/{locale}/{key}"),
                        format!("`{key}` has no `{locale}` translation"),
                    );
                }
            }
            for (key, text) in table {
                let path = format!("/strings/{locale}/{key}");
                if !self.source.contains_key(key) {
                    self.report.err(
                        "E_I18N_EXTRA_KEY",
                        path,
                        format!("`{key}` does not exist in the default locale"),
                    );
                    continue;
                }
                let Some(tokens) = self.text(text, path.clone()) else {
                    continue;
                };
                if let Some(source) = source_tokens.get(key.as_str()) {
                    if *source != tokens {
                        self.report.err(
                            "E_PLACEHOLDER_MISMATCH",
                            path,
                            format!(
                                "must keep exactly the placeholders of `{}`: [{}], found [{}]",
                                pkg.default_locale,
                                source.join(" "),
                                tokens.join(" ")
                            ),
                        );
                    }
                }
            }
        }
    }

    /// Checks one localized text and returns its placeholder tokens.
    fn text(&mut self, text: &str, path: String) -> Option<Vec<String>> {
        let fence = &self.pkg.ai.fence;
        if text.trim().is_empty() {
            self.report.err("E_I18N_EMPTY", path, "the text is empty");
            return None;
        }
        for marker in [&fence.open, &fence.close] {
            if !marker.is_empty() && text.contains(marker.as_str()) {
                self.report.err(
                    "E_FENCE_BREAK",
                    path.clone(),
                    "story text may not contain the data fence marker",
                );
            }
        }
        if let Some(phrase) = safety::injection_phrase(text) {
            self.report.warn(
                "W_INJECTION_PHRASE",
                path.clone(),
                format!("reads like an instruction to a model (`{phrase}`); runtimes pass it as fenced data only"),
            );
        }
        match safety::placeholders(text) {
            Err(message) => {
                self.report.err("E_PLACEHOLDER_MALFORMED", path, message);
                None
            }
            Ok(tokens) => {
                for token in &tokens {
                    if let Some(name) = safety::placeholder_name(token) {
                        if !self.known_placeholder(name) {
                            self.report.err(
                                "E_PLACEHOLDER_UNKNOWN",
                                path.clone(),
                                format!("`{token}` names no declared stat, clue or glossary placeholder"),
                            );
                        }
                    }
                }
                Some(tokens)
            }
        }
    }

    fn ai(&mut self) {
        let ai = &self.pkg.ai;
        if ai.required {
            self.report.err(
                "E_AI_REQUIRED",
                "/ai/required",
                "a package may not require a model; every story must finish at tier 1",
            );
        }
        if ai.fence.policy != "data-only" {
            self.report.err("E_AI_FENCE", "/ai/fence/policy", "the fence policy must be `data-only`");
        }
        let ok = |m: &str| !m.trim().is_empty() && m.chars().count() <= limits::MAX_FENCE_CHARS;
        if !ok(&ai.fence.open) || !ok(&ai.fence.close) || ai.fence.open == ai.fence.close {
            self.report.err(
                "E_AI_FENCE",
                "/ai/fence",
                format!(
                    "`open` and `close` must be distinct, non-empty markers of at most {} characters",
                    limits::MAX_FENCE_CHARS
                ),
            );
        }
    }

    fn stats_and_clues(&mut self) {
        let pkg = self.pkg;
        if pkg.stats.len() > limits::MAX_STATS {
            self.report.err("E_LIMIT", "/stats", format!("at most {} stats", limits::MAX_STATS));
        }
        for (key, stat) in &pkg.stats {
            let path = format!("/stats/{key}");
            self.id(key, path.clone());
            self.sref(&stat.label, format!("{path}/label"));
            let bounded = [stat.min, stat.max, stat.initial]
                .iter()
                .all(|v| v.abs() <= limits::MAX_STAT_ABS);
            if !bounded || stat.min > stat.initial || stat.initial > stat.max {
                self.report.err(
                    "E_STAT_RANGE",
                    path,
                    format!(
                        "requires min <= initial <= max within +/-{}",
                        limits::MAX_STAT_ABS
                    ),
                );
            }
        }
        if pkg.clues.len() > limits::MAX_CLUES {
            self.report.err("E_LIMIT", "/clues", format!("at most {} clues", limits::MAX_CLUES));
        }
        for (id, clue) in &pkg.clues {
            self.id(id, format!("/clues/{id}"));
            self.sref(&clue.label, format!("/clues/{id}/label"));
        }
    }

    fn glossary(&mut self) {
        let pkg = self.pkg;
        let mut seen = BTreeSet::new();
        for (i, term) in pkg.glossary.terms.iter().enumerate() {
            let path = format!("/glossary/terms/{i}");
            self.id(&term.id, format!("{path}/id"));
            if !seen.insert(term.id.as_str()) {
                self.report.err("E_DUP_ID", path.clone(), format!("term `{}` is declared twice", term.id));
            }
            let complete = pkg
                .locales
                .iter()
                .all(|l| term.forms.get(l).is_some_and(|f| !f.trim().is_empty()))
                && term.forms.len() == pkg.locales.len();
            if !complete {
                self.report.err(
                    "E_GLOSSARY_FORMS",
                    path,
                    format!("term `{}` needs exactly one non-empty form per locale", term.id),
                );
                continue;
            }
            let source_form = &term.forms[&pkg.default_locale];
            for (key, text) in self.source {
                if !text.contains(source_form.as_str()) {
                    continue;
                }
                for (locale, form) in &term.forms {
                    let translated = pkg.strings.get(locale).and_then(|t| t.get(key));
                    if translated.is_some_and(|t| !t.contains(form.as_str())) {
                        self.report.err(
                            "E_GLOSSARY_MISMATCH",
                            format!("/strings/{locale}/{key}"),
                            format!(
                                "the source uses the locked term `{source_form}`; this text must use `{form}`"
                            ),
                        );
                    }
                }
            }
        }
    }

    fn cond(&mut self, cond: &Cond, path: &str) {
        let mut count = 0usize;
        self.cond_walk(cond, path, 1, &mut count);
        if count > limits::MAX_COND_NODES {
            self.report.err(
                "E_COND_LIMIT",
                path,
                format!("a condition may have at most {} terms", limits::MAX_COND_NODES),
            );
        }
    }

    fn cond_walk(&mut self, cond: &Cond, path: &str, depth: usize, count: &mut usize) {
        *count += 1;
        if depth > limits::MAX_COND_DEPTH {
            if depth == limits::MAX_COND_DEPTH + 1 {
                self.report.err(
                    "E_COND_LIMIT",
                    path,
                    format!("a condition may nest at most {} levels", limits::MAX_COND_DEPTH),
                );
            }
            return;
        }
        match cond {
            Cond::Always => {}
            Cond::All { of } | Cond::Any { of } => {
                if of.is_empty() {
                    self.report.err("E_COND_LIMIT", path, "`all` and `any` need at least one term");
                }
                for child in of {
                    self.cond_walk(child, path, depth + 1, count);
                }
            }
            Cond::Not { of } => self.cond_walk(of, path, depth + 1, count),
            Cond::Stat { key, value, .. } => {
                self.stat_ref(key, path.to_string());
                if value.abs() > limits::MAX_STAT_ABS {
                    self.report.err("E_STAT_RANGE", path, "comparison value is out of range");
                }
            }
            Cond::HasClue { id } => self.clue_ref(id, path.to_string()),
        }
    }

    fn nodes(&mut self) {
        let pkg = self.pkg;
        if pkg.nodes.is_empty() || pkg.nodes.len() > limits::MAX_NODES {
            self.report.err(
                "E_LIMIT",
                "/nodes",
                format!("between 1 and {} nodes are required", limits::MAX_NODES),
            );
        }
        if !pkg.nodes.values().any(|n| n.kind == NodeKind::Ending) {
            self.report.err("E_NO_ENDING", "/nodes", "the story declares no ending node");
        }
        for (id, node) in &pkg.nodes {
            let path = format!("/nodes/{id}");
            self.id(id, path.clone());
            self.sref(&node.title, format!("{path}/title"));
            self.sref(&node.text, format!("{path}/text"));
            match node.kind {
                NodeKind::Ending if !node.choices.is_empty() => {
                    self.report.err("E_ENDING_HAS_CHOICES", path.clone(), "an ending may not have choices");
                }
                NodeKind::Cut if node.choices.is_empty() => {
                    self.report.err("E_CUT_NO_CHOICES", path.clone(), "a cut needs at least one choice");
                }
                _ => {}
            }
            if node.choices.len() > limits::MAX_CHOICES_PER_NODE {
                self.report.err(
                    "E_LIMIT",
                    path.clone(),
                    format!("at most {} choices per node", limits::MAX_CHOICES_PER_NODE),
                );
            }
            let mut seen = BTreeSet::new();
            for (i, choice) in node.choices.iter().enumerate() {
                if !seen.insert(choice.id.as_str()) {
                    self.report.err(
                        "E_DUP_ID",
                        format!("{path}/choices/{i}"),
                        format!("choice `{}` is declared twice in this node", choice.id),
                    );
                }
                self.choice(choice, &format!("{path}/choices/{i}"));
            }
        }
    }

    fn choice(&mut self, choice: &'a Choice, path: &str) {
        self.id(&choice.id, format!("{path}/id"));
        self.sref(&choice.label, format!("{path}/label"));
        for tag in &choice.tags {
            self.id(tag, format!("{path}/tags"));
        }
        match choice.tier {
            1 if choice.ai_brief.is_some() => {
                self.report.err("E_TIER", path, "a tier-1 choice may not carry `ai_brief`");
            }
            1 => {}
            2 | 3 => match &choice.ai_brief {
                Some(brief) => self.sref(brief, format!("{path}/ai_brief")),
                None => self.report.err("E_TIER", path, "a tier-2 or tier-3 choice needs `ai_brief`"),
            },
            _ => self.report.err("E_TIER", path, "tier must be 1, 2 or 3"),
        }
        if let Some(cond) = &choice.requires {
            self.cond(cond, &format!("{path}/requires"));
        }
        for (i, effect) in choice.effects.iter().enumerate() {
            let at = format!("{path}/effects/{i}");
            match effect {
                Effect::Add { stat, value } | Effect::Set { stat, value } => {
                    self.stat_ref(stat, at.clone());
                    if value.abs() > limits::MAX_STAT_ABS {
                        self.report.err("E_STAT_RANGE", at, "effect value is out of range");
                    }
                }
                Effect::Grant { clue } | Effect::Revoke { clue } => self.clue_ref(clue, at),
            }
        }
        match (&choice.goto, &choice.check) {
            (Some(target), None) => self.node_ref(target, format!("{path}/goto")),
            (None, Some(check)) => {
                let at = format!("{path}/check");
                match check {
                    Check::Dice { count, sides, stat, dc, pass, fail } => {
                        let dice_ok = (1..=limits::MAX_DICE_COUNT).contains(count)
                            && (2..=limits::MAX_DICE_SIDES).contains(sides)
                            && dc.abs() <= limits::MAX_STAT_ABS;
                        if !dice_ok {
                            self.report.err(
                                "E_DICE",
                                at.clone(),
                                format!(
                                    "dice need 1..={} dice of 2..={} sides",
                                    limits::MAX_DICE_COUNT,
                                    limits::MAX_DICE_SIDES
                                ),
                            );
                        }
                        if let Some(stat) = stat {
                            self.stat_ref(stat, at.clone());
                        }
                        self.node_ref(pass, format!("{at}/pass"));
                        self.node_ref(fail, format!("{at}/fail"));
                    }
                    Check::Ox { clues, pass, fail } => {
                        if clues.is_empty() {
                            self.report.err("E_CLUE_REF", at.clone(), "an OX check needs at least one clue");
                        }
                        for clue in clues {
                            self.clue_ref(clue, at.clone());
                        }
                        self.node_ref(pass, format!("{at}/pass"));
                        self.node_ref(fail, format!("{at}/fail"));
                    }
                }
            }
            _ => self.report.err(
                "E_CHOICE_TARGET",
                path,
                "a choice needs exactly one of `goto` or `check`",
            ),
        }
    }

    fn rules(&mut self) {
        let pkg = self.pkg;
        if pkg.rules.len() > limits::MAX_RULES {
            self.report.err("E_LIMIT", "/rules", format!("at most {} rules", limits::MAX_RULES));
        }
        let mut seen = BTreeSet::new();
        for (i, rule) in pkg.rules.iter().enumerate() {
            let path = format!("/rules/{i}");
            self.id(rule.id(), format!("{path}/id"));
            if !seen.insert(rule.id()) {
                self.report.err("E_DUP_ID", path.clone(), format!("rule `{}` is declared twice", rule.id()));
            }
            self.sref(rule.text(), format!("{path}/text"));
            match rule {
                Rule::Gate { blocks_tag, unless, .. } => {
                    self.id(blocks_tag, format!("{path}/blocks_tag"));
                    self.cond(unless, &format!("{path}/unless"));
                }
                Rule::Redirect { when, goto, .. } => {
                    self.cond(when, &format!("{path}/when"));
                    self.node_ref(goto, format!("{path}/goto"));
                }
            }
        }
    }

    fn starts(&mut self) {
        let pkg = self.pkg;
        if pkg.starts.is_empty() || pkg.starts.len() > limits::MAX_STARTS {
            self.report.err(
                "E_LIMIT",
                "/starts",
                format!("between 1 and {} starting sets are required", limits::MAX_STARTS),
            );
        }
        let mut seen = BTreeSet::new();
        for (i, start) in pkg.starts.iter().enumerate() {
            let path = format!("/starts/{i}");
            self.id(&start.id, format!("{path}/id"));
            if !seen.insert(start.id.as_str()) {
                self.report.err("E_DUP_ID", path.clone(), format!("start `{}` is declared twice", start.id));
            }
            self.sref(&start.label, format!("{path}/label"));
            self.node_ref(&start.node, format!("{path}/node"));
            for (key, value) in &start.stats {
                match pkg.stats.get(key) {
                    None => self.stat_ref(key, format!("{path}/stats/{key}")),
                    Some(def) if *value < def.min || *value > def.max => self.report.err(
                        "E_STAT_RANGE",
                        format!("{path}/stats/{key}"),
                        "the starting value is outside the stat range",
                    ),
                    Some(_) => {}
                }
            }
            for clue in &start.clues {
                self.clue_ref(clue, format!("{path}/clues"));
            }
        }
    }
}
