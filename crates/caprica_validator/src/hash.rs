//! Canonical JSON, SHA-256 content addressing and the deterministic dice stream.

use serde_json::Value;
use sha2::{Digest, Sha256};

/// Name of the top-level field that carries the content address.
pub const HASH_FIELD: &str = "content_sha256";

pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest.iter() {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// Canonical form: object keys sorted by code point, no insignificant
/// whitespace, strings escaped as by ECMAScript `JSON.stringify`, integers only.
pub fn canonical_json(value: &Value) -> String {
    let mut out = String::new();
    write_canonical(value, &mut out);
    out
}

fn write_canonical(value: &Value, out: &mut String) {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push('{');
            for (i, key) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&Value::String((*key).clone()).to_string());
                out.push(':');
                write_canonical(&map[*key], out);
            }
            out.push('}');
        }
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical(item, out);
            }
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}

/// SHA-256 of the canonical JSON of the package with `content_sha256` removed.
pub fn content_hash(package: &Value) -> String {
    let mut copy = package.clone();
    if let Value::Object(map) = &mut copy {
        map.remove(HASH_FIELD);
    }
    sha256_hex(canonical_json(&copy).as_bytes())
}

/// One die of the deterministic dice stream, in `1..=sides`.
///
/// The same seed and the same sequence of choices always give the same rolls,
/// in any runtime, so a play-through can be replayed and audited.
pub fn dice_roll(
    seed: &str,
    story_id: &str,
    node: &str,
    choice: &str,
    step: u64,
    die: u32,
    sides: u32,
) -> u32 {
    let material = format!("caprica-dice-v1|{seed}|{story_id}|{node}|{choice}|{step}|{die}");
    let digest = Sha256::digest(material.as_bytes());
    let n = u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]);
    n % sides.max(1) + 1
}
