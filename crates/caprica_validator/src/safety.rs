//! Text safety: executable payload rejection, model control tokens and
//! placeholder parsing. Everything here works on plain `&str`.

/// Object keys that must never appear anywhere in a package.
pub const FORBIDDEN_KEYS: [&str; 3] = ["__proto__", "constructor", "prototype"];

const SCRIPT_NEEDLES: [&str; 17] = [
    "javascript:",
    "vbscript:",
    "data:text/html",
    "data:application",
    "&#",
    "eval(",
    "function(",
    "import(",
    "require(",
    "fetch(",
    "${",
    "document.cookie",
    "document.write",
    "window.location",
    "localstorage",
    "xmlhttprequest",
    "__proto__",
];

const MODEL_CONTROL_TOKENS: [&str; 8] = [
    "<|",
    "|>",
    "[inst]",
    "[/inst]",
    "<<sys>>",
    "<</sys>>",
    "### system",
    "### instruction",
];

const INJECTION_PHRASES: [&str; 12] = [
    "ignore previous instructions",
    "ignore all previous",
    "ignore the above",
    "disregard the above",
    "disregard previous",
    "system prompt",
    "you are now",
    "이전 지시를 무시",
    "以前の指示を無視",
    "忽略之前的指令",
    "忽略先前的指令",
    "忽略以上",
];

/// Returns `(code, reason)` for the first hard violation found in `text`.
pub fn scan_text(text: &str) -> Option<(&'static str, String)> {
    for c in text.chars() {
        if c.is_control() && c != '\n' {
            return Some((
                "E_CONTROL_CHAR",
                format!("control character U+{:04X}", c as u32),
            ));
        }
        if matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}') {
            return Some((
                "E_CONTROL_CHAR",
                format!("bidirectional override U+{:04X}", c as u32),
            ));
        }
    }
    let lower = text.to_lowercase();
    for token in MODEL_CONTROL_TOKENS {
        if lower.contains(token) {
            return Some(("E_FENCE_BREAK", format!("model control token `{token}`")));
        }
    }
    if has_markup_tag(&lower) {
        return Some(("E_SCRIPT", "HTML or XML markup".to_string()));
    }
    for needle in SCRIPT_NEEDLES {
        if lower.contains(needle) {
            return Some(("E_SCRIPT", format!("executable payload marker `{needle}`")));
        }
    }
    if has_event_handler(&lower) {
        return Some(("E_SCRIPT", "inline event handler attribute".to_string()));
    }
    None
}

/// Soft signal: text that reads like an instruction aimed at a model.
pub fn injection_phrase(text: &str) -> Option<&'static str> {
    let lower = text.to_lowercase();
    INJECTION_PHRASES.into_iter().find(|p| lower.contains(p))
}

fn has_markup_tag(lower: &str) -> bool {
    let mut chars = lower.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '<' {
            if let Some(&next) = chars.peek() {
                if next.is_ascii_alphabetic() || matches!(next, '/' | '!' | '?') {
                    return true;
                }
            }
        }
    }
    false
}

/// Detects `onload=`, `onerror =` and friends at a word boundary.
fn has_event_handler(lower: &str) -> bool {
    let bytes = lower.as_bytes();
    let mut i = 0;
    while i + 2 < bytes.len() {
        let boundary = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
        if boundary && bytes[i] == b'o' && bytes[i + 1] == b'n' {
            let mut j = i + 2;
            while j < bytes.len() && bytes[j].is_ascii_lowercase() {
                j += 1;
            }
            let word_len = j - (i + 2);
            while j < bytes.len() && bytes[j] == b' ' {
                j += 1;
            }
            if word_len >= 3 && j < bytes.len() && bytes[j] == b'=' {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// A spreadsheet would execute a cell that starts with one of these.
pub fn is_formula_cell(cell: &str) -> bool {
    matches!(cell.chars().next(), Some('=' | '+' | '-' | '@' | '\t' | '\r'))
}

/// Extracts every placeholder token of `text`, sorted.
///
/// Two families exist: `{{name}}` runtime placeholders and `⟦P1⟧` protected
/// tokens used by translation pipelines to mask locked glossary terms.
pub fn placeholders(text: &str) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        if rest[..start].contains("}}") {
            return Err("`}}` without a matching `{{`".to_string());
        }
        let after = &rest[start + 2..];
        let end = after
            .find("}}")
            .ok_or_else(|| "`{{` without a matching `}}`".to_string())?;
        let name = &after[..end];
        if !is_placeholder_name(name) {
            return Err(format!("`{{{{{name}}}}}` is not a valid placeholder name"));
        }
        found.push(format!("{{{{{name}}}}}"));
        rest = &after[end + 2..];
    }
    if rest.contains("}}") {
        return Err("`}}` without a matching `{{`".to_string());
    }

    let mut rest = text;
    while let Some(start) = rest.find('⟦') {
        if rest[..start].contains('⟧') {
            return Err("`⟧` without a matching `⟦`".to_string());
        }
        let after = &rest[start + '⟦'.len_utf8()..];
        let end = after
            .find('⟧')
            .ok_or_else(|| "`⟦` without a matching `⟧`".to_string())?;
        let inner = &after[..end];
        let digits = inner.strip_prefix('P').unwrap_or("");
        if digits.is_empty() || digits.len() > 4 || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err(format!("`⟦{inner}⟧` is not a protected token of the form ⟦P1⟧"));
        }
        found.push(format!("⟦{inner}⟧"));
        rest = &after[end + '⟧'.len_utf8()..];
    }
    if rest.contains('⟧') {
        return Err("`⟧` without a matching `⟦`".to_string());
    }

    found.sort();
    Ok(found)
}

fn is_placeholder_name(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase())
        && name.len() <= 80
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.')
}

/// The name inside a `{{name}}` token, or `None` for a `⟦P1⟧` token.
pub fn placeholder_name(token: &str) -> Option<&str> {
    token.strip_prefix("{{")?.strip_suffix("}}")
}

pub fn is_id(s: &str, max_len: usize) -> bool {
    is_ident(s, max_len, &['_'])
}

pub fn is_string_key(s: &str) -> bool {
    is_ident(s, 96, &['_', '.'])
}

pub fn is_package_id(s: &str) -> bool {
    is_ident(s, 64, &['-'])
}

fn is_ident(s: &str, max_len: usize, extra: &[char]) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase())
        && s.len() <= max_len
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || extra.contains(&c))
}

/// `en`, `ko`, `zh-CN`, `zh-TW`, `pt-BR` ...
pub fn is_locale(s: &str) -> bool {
    let mut parts = s.split('-');
    let primary = parts.next().unwrap_or("");
    if !(2..=3).contains(&primary.len()) || !primary.bytes().all(|b| b.is_ascii_lowercase()) {
        return false;
    }
    parts.all(|p| (2..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric()))
}
