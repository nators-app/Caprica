//! Typed model of a `caprica-story-v1` package.
//!
//! Every struct uses `deny_unknown_fields`: a package is declarative data and
//! anything the format does not name is rejected instead of ignored.

use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    #[serde(rename = "$schema", default)]
    pub schema: Option<String>,
    pub format: String,
    pub id: String,
    pub version: String,
    /// String key of the story title.
    pub title: String,
    /// String key of the one-paragraph summary.
    pub summary: String,
    pub author: String,
    pub license: String,
    pub default_locale: String,
    pub locales: Vec<String>,
    pub content_sha256: String,
    pub ai: AiPolicy,
    #[serde(default)]
    pub glossary: Glossary,
    #[serde(default)]
    pub stats: BTreeMap<String, StatDef>,
    #[serde(default)]
    pub clues: BTreeMap<String, ClueDef>,
    #[serde(default)]
    pub rules: Vec<Rule>,
    pub starts: Vec<Start>,
    pub nodes: BTreeMap<String, Node>,
    /// locale -> string key -> text
    pub strings: BTreeMap<String, BTreeMap<String, String>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AiPolicy {
    /// Must be `false`: a story may never depend on a model to be finished.
    pub required: bool,
    pub fence: Fence,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fence {
    /// Must be `"data-only"`.
    pub policy: String,
    pub open: String,
    pub close: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Glossary {
    /// Extra `{{name}}` placeholders a runtime is expected to fill.
    #[serde(default)]
    pub placeholders: Vec<String>,
    #[serde(default)]
    pub terms: Vec<Term>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Term {
    pub id: String,
    /// locale -> locked spelling
    pub forms: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatDef {
    pub label: String,
    pub initial: i64,
    pub min: i64,
    pub max: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClueDef {
    pub label: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Rule {
    /// Choices carrying `blocks_tag` are unavailable unless `unless` holds.
    Gate {
        id: String,
        text: String,
        blocks_tag: String,
        unless: Cond,
    },
    /// After any transition into a cut, if `when` holds the player is moved to `goto`.
    Redirect {
        id: String,
        text: String,
        when: Cond,
        goto: String,
    },
}

impl Rule {
    pub fn id(&self) -> &str {
        match self {
            Rule::Gate { id, .. } | Rule::Redirect { id, .. } => id,
        }
    }
    pub fn text(&self) -> &str {
        match self {
            Rule::Gate { text, .. } | Rule::Redirect { text, .. } => text,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Start {
    pub id: String,
    pub label: String,
    pub node: String,
    /// Overrides of `stats[..].initial` for this starting set.
    #[serde(default)]
    pub stats: BTreeMap<String, i64>,
    #[serde(default)]
    pub clues: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    Cut,
    Ending,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub kind: NodeKind,
    pub title: String,
    pub text: String,
    #[serde(default)]
    pub choices: Vec<Choice>,
}

fn tier_one() -> u8 {
    1
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub goto: Option<String>,
    #[serde(default)]
    pub check: Option<Check>,
    #[serde(default)]
    pub requires: Option<Cond>,
    #[serde(default)]
    pub effects: Vec<Effect>,
    #[serde(default)]
    pub tags: Vec<String>,
    /// 1 = playable with no AI. 2 and 3 need the player's own model and are
    /// ignored by the Tier-1 reachability proof.
    #[serde(default = "tier_one")]
    pub tier: u8,
    /// String key of the data-fenced brief handed to the player's own model.
    #[serde(default)]
    pub ai_brief: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Check {
    /// Roll `count` dice of `sides`, add `stat` if given, pass on `total >= dc`.
    Dice {
        count: u32,
        sides: u32,
        #[serde(default)]
        stat: Option<String>,
        dc: i64,
        pass: String,
        fail: String,
    },
    /// O when every listed clue is held, X otherwise.
    Ox {
        clues: Vec<String>,
        pass: String,
        fail: String,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Effect {
    Add { stat: String, value: i64 },
    Set { stat: String, value: i64 },
    Grant { clue: String },
    Revoke { clue: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Cmp {
    #[serde(rename = "<")]
    Lt,
    #[serde(rename = "<=")]
    Le,
    #[serde(rename = "==")]
    Eq,
    #[serde(rename = "!=")]
    Ne,
    #[serde(rename = ">=")]
    Ge,
    #[serde(rename = ">")]
    Gt,
}

/// The whole condition language. There is no string expression, no function
/// call and no way to name anything except declared stats and clues.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Cond {
    Always,
    All { of: Vec<Cond> },
    Any { of: Vec<Cond> },
    Not { of: Box<Cond> },
    Stat { key: String, cmp: Cmp, value: i64 },
    HasClue { id: String },
}
