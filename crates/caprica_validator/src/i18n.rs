//! The `caprica-i18n-sheet-v1` localization sheet: an Excel-ready CSV with the
//! columns `key, context, <locale>...`.

use crate::model::{Check, Package, Rule};
use crate::{limits, safety, Report};
use std::collections::{BTreeMap, BTreeSet};

pub const BOM: char = '\u{feff}';

#[derive(Debug, Clone, Default)]
pub struct Sheet {
    pub locales: Vec<String>,
    /// key -> (context, one text per locale column)
    pub rows: BTreeMap<String, (String, Vec<String>)>,
}

/// RFC 4180 parser. Accepts a leading BOM and both CRLF and LF line ends.
pub fn parse_csv(src: &str) -> Result<Vec<Vec<String>>, String> {
    let src = src.strip_prefix(BOM).unwrap_or(src);
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut cell_was_quoted = false;
    let mut chars = src.chars().peekable();
    let mut line = 1usize;

    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    chars.next();
                    cell.push('"');
                }
                '"' => quoted = false,
                '\r' if chars.peek() == Some(&'\n') => {}
                '\n' => {
                    line += 1;
                    cell.push('\n');
                }
                other => cell.push(other),
            }
            continue;
        }
        match c {
            '"' if cell.is_empty() && !cell_was_quoted => {
                quoted = true;
                cell_was_quoted = true;
            }
            '"' => return Err(format!("line {line}: stray quote inside an unquoted cell")),
            ',' => {
                row.push(std::mem::take(&mut cell));
                cell_was_quoted = false;
            }
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' => {
                line += 1;
                row.push(std::mem::take(&mut cell));
                cell_was_quoted = false;
                rows.push(std::mem::take(&mut row));
            }
            other if cell_was_quoted => {
                return Err(format!("line {line}: `{other}` after a closing quote"));
            }
            other => cell.push(other),
        }
    }
    if quoted {
        return Err(format!("line {line}: unterminated quoted cell"));
    }
    if !cell.is_empty() || cell_was_quoted || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    Ok(rows)
}

fn csv_cell(text: &str) -> String {
    let needs_quotes = text.contains([',', '"', '\n', '\r'])
        || text.starts_with(' ')
        || text.ends_with(' ');
    if needs_quotes {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}

/// Where each string key is used, as a short note for translators.
pub fn contexts(pkg: &Package) -> BTreeMap<&str, String> {
    let mut map: BTreeMap<&str, String> = BTreeMap::new();
    let mut notes: Vec<(&str, String)> = vec![
        (pkg.title.as_str(), "meta: story title".to_string()),
        (pkg.summary.as_str(), "meta: story summary".to_string()),
    ];
    for (id, stat) in &pkg.stats {
        notes.push((stat.label.as_str(), format!("stat {id}: name")));
    }
    for (id, clue) in &pkg.clues {
        notes.push((clue.label.as_str(), format!("clue {id}: name")));
    }
    for rule in &pkg.rules {
        let kind = match rule {
            Rule::Gate { .. } => "gate",
            Rule::Redirect { .. } => "redirect",
        };
        notes.push((rule.text(), format!("rule {} ({kind}): ledger text", rule.id())));
    }
    for start in &pkg.starts {
        notes.push((start.label.as_str(), format!("start {}: name", start.id)));
    }
    for (id, node) in &pkg.nodes {
        notes.push((node.title.as_str(), format!("node {id}: title")));
        notes.push((node.text.as_str(), format!("node {id}: body")));
        for choice in &node.choices {
            let kind = match &choice.check {
                Some(Check::Dice { .. }) => "dice choice",
                Some(Check::Ox { .. }) => "OX choice",
                None => "choice",
            };
            notes.push((choice.label.as_str(), format!("node {id}: {kind} {}", choice.id)));
            if let Some(brief) = &choice.ai_brief {
                notes.push((brief.as_str(), format!("node {id}: AI brief for {} (data only)", choice.id)));
            }
        }
    }
    for (key, note) in notes {
        map.entry(key).or_insert(note);
    }
    map
}

/// Exports the string table as an Excel-ready sheet: UTF-8 with BOM, CRLF
/// line ends, rows sorted by key, default locale first.
pub fn export_csv(pkg: &Package) -> String {
    let mut locales: Vec<&str> = vec![pkg.default_locale.as_str()];
    locales.extend(
        pkg.locales
            .iter()
            .map(String::as_str)
            .filter(|l| *l != pkg.default_locale),
    );
    let notes = contexts(pkg);
    let empty = BTreeMap::new();
    let source = pkg.strings.get(&pkg.default_locale).unwrap_or(&empty);

    let mut out = String::new();
    out.push(BOM);
    out.push_str("key,context");
    for locale in &locales {
        out.push(',');
        out.push_str(locale);
    }
    out.push_str("\r\n");
    for key in source.keys() {
        out.push_str(&csv_cell(key));
        out.push(',');
        out.push_str(&csv_cell(notes.get(key.as_str()).map_or("", String::as_str)));
        for locale in &locales {
            out.push(',');
            let text = pkg
                .strings
                .get(*locale)
                .and_then(|table| table.get(key))
                .map_or("", String::as_str);
            out.push_str(&csv_cell(text));
        }
        out.push_str("\r\n");
    }
    out
}

/// Validates a sheet. With `pkg`, also checks it against that package.
/// Returns the parsed sheet when its structure is sound.
pub fn validate_sheet(src: &str, pkg: Option<&Package>, report: &mut Report) -> Option<Sheet> {
    if src.len() > limits::MAX_PACKAGE_BYTES {
        report.err("E_SIZE", "", format!("sheet is larger than {} bytes", limits::MAX_PACKAGE_BYTES));
        return None;
    }
    let rows = match parse_csv(src) {
        Ok(rows) => rows,
        Err(message) => {
            report.err("E_CSV_PARSE", "", message);
            return None;
        }
    };
    let Some(header) = rows.first() else {
        report.err("E_CSV_HEADER", "row 1", "the sheet is empty");
        return None;
    };
    if header.len() < 3 || header[0] != "key" || header[1] != "context" {
        report.err(
            "E_CSV_HEADER",
            "row 1",
            "the header must be `key,context,<locale>,...` with at least one locale column",
        );
        return None;
    }
    let locales: Vec<String> = header[2..].to_vec();
    let mut seen_locales = BTreeSet::new();
    for locale in &locales {
        if !safety::is_locale(locale) || !seen_locales.insert(locale.as_str()) {
            report.err("E_CSV_HEADER", "row 1", format!("`{locale}` is not a unique, valid locale column"));
            return None;
        }
    }

    let mut sheet = Sheet { locales: locales.clone(), rows: BTreeMap::new() };
    for (n, row) in rows.iter().enumerate().skip(1) {
        let at = format!("row {}", n + 1);
        if row.len() != header.len() {
            report.err(
                "E_CSV_COLUMNS",
                &at,
                format!("expected {} cells, found {}", header.len(), row.len()),
            );
            continue;
        }
        let key = &row[0];
        if !safety::is_string_key(key) {
            report.err("E_ID", &at, format!("`{key}` is not a valid string key"));
            continue;
        }
        if sheet.rows.contains_key(key) {
            report.err("E_CSV_DUP_KEY", &at, format!("key `{key}` appears more than once"));
            continue;
        }
        for (col, cell) in row.iter().enumerate().skip(1) {
            let cell_at = format!("{at}, column {}", header[col]);
            if safety::is_formula_cell(cell) {
                report.err(
                    "E_CSV_FORMULA",
                    &cell_at,
                    "a cell may not start with `=`, `+`, `-`, `@`, tab or carriage return (spreadsheet formula injection)",
                );
            }
            if cell.chars().count() > limits::MAX_STRING_CHARS {
                report.err("E_STRING_TOO_LONG", &cell_at, "cell is too long");
            }
            if let Some((code, reason)) = safety::scan_text(cell) {
                report.err(code, &cell_at, reason);
            }
        }

        let texts = &row[2..];
        let mut source_tokens: Option<Vec<String>> = None;
        for (i, text) in texts.iter().enumerate() {
            let cell_at = format!("{at}, column {}", locales[i]);
            if text.trim().is_empty() {
                report.err("E_I18N_EMPTY", &cell_at, format!("`{key}` has no text"));
                continue;
            }
            match safety::placeholders(text) {
                Err(message) => report.err("E_PLACEHOLDER_MALFORMED", &cell_at, message),
                Ok(tokens) => match &source_tokens {
                    None if i == 0 => source_tokens = Some(tokens),
                    Some(source) if *source != tokens => report.err(
                        "E_PLACEHOLDER_MISMATCH",
                        &cell_at,
                        format!(
                            "`{key}` must keep exactly the placeholders of column {}: [{}], found [{}]",
                            locales[0],
                            source.join(" "),
                            tokens.join(" ")
                        ),
                    ),
                    _ => {}
                },
            }
        }
        sheet.rows.insert(key.clone(), (row[1].clone(), texts.to_vec()));
    }

    if let Some(pkg) = pkg {
        let want: BTreeSet<&str> = pkg.locales.iter().map(String::as_str).collect();
        if want != seen_locales {
            report.err(
                "E_SHEET_LOCALES",
                "row 1",
                "the locale columns differ from the package `locales`",
            );
        }
        let empty = BTreeMap::new();
        let source = pkg.strings.get(&pkg.default_locale).unwrap_or(&empty);
        for key in source.keys() {
            if !sheet.rows.contains_key(key) {
                report.err("E_SHEET_MISSING_KEY", key, "the package key is missing from the sheet");
            }
        }
        for (key, (_, texts)) in &sheet.rows {
            if !source.contains_key(key) {
                report.err("E_SHEET_EXTRA_KEY", key, "the sheet key does not exist in the package");
                continue;
            }
            for (i, locale) in sheet.locales.iter().enumerate() {
                let in_package = pkg.strings.get(locale).and_then(|t| t.get(key));
                if in_package.is_some_and(|t| t != &texts[i]) {
                    report.warn(
                        "W_SHEET_DRIFT",
                        format!("{key}, column {locale}"),
                        "the sheet text differs from the package; apply the sheet to update the package",
                    );
                }
            }
        }
    }
    Some(sheet)
}
