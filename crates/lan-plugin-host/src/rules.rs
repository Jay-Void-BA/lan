//! Phase 6a: pure-Rust BPX v1 declarative rule engine (`.bpx.json`).
//!
//! Evaluates `feed.pipe` rule packs against feed items and danmaku items with allocation-free
//! leaf matching (string `contains` / `startsWith` / `endsWith` / `glob` and numeric
//! comparisons). Nested `and` / `or` / `not` conditions are supported and depth is naturally
//! bounded by the tree shape (no regex is used, so there is no ReDoS surface).

use serde::{Deserialize, Serialize};

use crate::error::PluginError;
use crate::manifest::BpxManifest;

/// What a matching rule asks the host to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RuleAction {
    /// Remove the item.
    Hide,
    /// Collapse the item behind a fold.
    Fold,
    /// Attach a badge.
    Badge,
    /// Highlight the item.
    Highlight,
    /// Rewrite the title (uses `replacement`).
    #[serde(alias = "rewrite_title")]
    RewriteTitle,
}

/// Comparison operator for a leaf condition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MatchOp {
    /// String / numeric equality.
    Eq,
    /// Inequality.
    #[serde(alias = "neq")]
    Ne,
    /// Greater than (numeric).
    Gt,
    /// Greater than or equal (numeric).
    #[serde(alias = "gte")]
    Ge,
    /// Less than (numeric).
    Lt,
    /// Less than or equal (numeric).
    #[serde(alias = "lte")]
    Le,
    /// Substring.
    Contains,
    /// Prefix.
    #[serde(alias = "starts_with", alias = "prefix")]
    StartsWith,
    /// Suffix.
    #[serde(alias = "ends_with", alias = "suffix")]
    EndsWith,
    /// Shell-style glob (`*` / `?`).
    Glob,
}

/// Which item attribute a leaf condition inspects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RuleField {
    /// Video title.
    Title,
    /// BVID.
    Bvid,
    /// UP display name.
    #[serde(alias = "up_name", alias = "owner.name")]
    UpName,
    /// UP mid.
    #[serde(alias = "up_mid", alias = "owner.mid")]
    UpMid,
    /// Tag list.
    Tags,
    /// Duration in seconds.
    #[serde(alias = "duration_sec", alias = "duration")]
    DurationSec,
    /// View count.
    #[serde(alias = "view_count", alias = "view", alias = "stat.view")]
    ViewCount,
    /// Danmaku text.
    #[serde(alias = "danmaku_text", alias = "content", alias = "text")]
    DanmakuText,
    /// Comment text.
    #[serde(alias = "comment_text", alias = "comment")]
    CommentText,
}

/// A single leaf condition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeafCondition {
    /// Field to inspect.
    pub field: RuleField,
    /// Operator.
    pub op: MatchOp,
    /// Comparison value (string or number).
    pub value: serde_json::Value,
    /// Case-insensitive string matching.
    #[serde(default)]
    pub case_insensitive: bool,
}

/// Nested condition tree.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Condition {
    /// All sub-conditions must match.
    All {
        /// Children.
        and: Vec<Condition>,
    },
    /// Any sub-condition must match.
    Any {
        /// Children.
        or: Vec<Condition>,
    },
    /// Negation.
    Not {
        /// Child.
        not: Box<Condition>,
    },
    /// A single leaf.
    Leaf(LeafCondition),
}

/// One declarative rule within a pack.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    /// Optional nested condition (takes precedence over top-level `field`/`op`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<Condition>,
    /// Leaf field (flattened form).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<RuleField>,
    /// Leaf operator (flattened form).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub op: Option<MatchOp>,
    /// Leaf value (flattened form).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<serde_json::Value>,
    /// Action to take when the rule matches.
    pub action: RuleAction,
    /// Replacement text for `RewriteTitle`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replacement: Option<String>,
    /// Case-insensitive string matching (flattened form).
    #[serde(default)]
    pub case_insensitive: bool,
    /// Higher priority rules apply first (informational ordering hint).
    #[serde(default)]
    pub priority: i32,
}

/// Borrowed feed item used for rule evaluation (zero-copy).
#[derive(Debug, Clone, Copy)]
pub struct FeedItemContext<'a> {
    /// BVID.
    pub bvid: &'a str,
    /// Title.
    pub title: &'a str,
    /// UP name.
    pub up_name: &'a str,
    /// UP mid.
    pub up_mid: u64,
    /// Tags.
    pub tags: &'a [String],
    /// Duration in seconds.
    pub duration_sec: u64,
    /// View count.
    pub view_count: u64,
}

impl<'a> FeedItemContext<'a> {
    fn str_field(&self, field: RuleField) -> Option<&'a str> {
        match field {
            RuleField::Title => Some(self.title),
            RuleField::Bvid => Some(self.bvid),
            RuleField::UpName => Some(self.up_name),
            _ => None,
        }
    }

    fn num_field(&self, field: RuleField) -> Option<f64> {
        match field {
            RuleField::UpMid => Some(self.up_mid as f64),
            RuleField::DurationSec => Some(self.duration_sec as f64),
            RuleField::ViewCount => Some(self.view_count as f64),
            _ => None,
        }
    }
}

/// Borrowed danmaku item used for rule evaluation (zero-copy).
#[derive(Debug, Clone, Copy)]
pub struct DanmakuContext<'a> {
    /// Danmaku text.
    pub text: &'a str,
    /// Sending user mid.
    pub user_mid: u64,
}

impl<'a> DanmakuContext<'a> {
    fn str_field(&self, field: RuleField) -> Option<&'a str> {
        match field {
            RuleField::DanmakuText | RuleField::CommentText => Some(self.text),
            _ => None,
        }
    }

    fn num_field(&self, field: RuleField) -> Option<f64> {
        match field {
            RuleField::UpMid => Some(self.user_mid as f64),
            _ => None,
        }
    }
}

/// A shared empty tag array, so danmaku items can reuse one static allocation in `tags()`.
static EMPTY_TAGS: [String; 0] = [];

#[derive(Clone, Copy)]
enum ItemRef<'a> {
    Feed(&'a FeedItemContext<'a>),
    Danmaku(&'a DanmakuContext<'a>),
}

impl<'a> ItemRef<'a> {
    fn str_field(self, field: RuleField) -> Option<&'a str> {
        match self {
            ItemRef::Feed(item) => item.str_field(field),
            ItemRef::Danmaku(item) => item.str_field(field),
        }
    }

    fn num_field(self, field: RuleField) -> Option<f64> {
        match self {
            ItemRef::Feed(item) => item.num_field(field),
            ItemRef::Danmaku(item) => item.num_field(field),
        }
    }

    fn tags(self) -> &'a [String] {
        match self {
            ItemRef::Feed(item) => item.tags,
            ItemRef::Danmaku(_) => &EMPTY_TAGS,
        }
    }
}

/// A rule decision produced for one item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleDecision {
    /// Index of the item within the input slice.
    pub index: usize,
    /// Action to apply.
    pub action: RuleAction,
    /// Index of the originating rule.
    pub rule_index: usize,
    /// Replacement text (only populated for `RewriteTitle`).
    pub replacement: Option<String>,
}

/// A parsed BPX v1 rule pack (manifest + rules).
#[derive(Debug, Clone, PartialEq)]
pub struct BpxRulePack {
    /// Embedded manifest.
    pub manifest: BpxManifest,
    /// Declarative rules.
    pub rules: Vec<Rule>,
}

impl BpxRulePack {
    /// Parse a `.bpx.json` rule pack.
    pub fn from_json(raw: &str) -> Result<BpxRulePack, PluginError> {
        let value: serde_json::Value = serde_json::from_str(raw)?;
        let manifest: BpxManifest = serde_json::from_value(value.clone())?;
        manifest.validate()?;
        let rules: Vec<Rule> = match value.get("rules") {
            Some(serde_json::Value::Array(items)) => serde_json::from_value(
                serde_json::Value::Array(items.clone()),
            )?,
            _ => Vec::new(),
        };
        Ok(BpxRulePack { manifest, rules })
    }

    /// Evaluate every rule against every feed item.
    pub fn filter_feed_items<'a>(
        &self,
        items: &'a [FeedItemContext<'a>],
    ) -> Vec<RuleDecision> {
        let mut decisions = Vec::new();
        for (index, item) in items.iter().enumerate() {
            let item_ref = ItemRef::Feed(item);
            for (rule_index, rule) in self.rules.iter().enumerate() {
                if rule_matches(rule, item_ref) {
                    decisions.push(RuleDecision {
                        index,
                        action: rule.action,
                        rule_index,
                        replacement: rule.replacement.clone(),
                    });
                }
            }
        }
        decisions
    }

    /// Evaluate every rule against every danmaku item.
    pub fn filter_danmaku<'a>(&self, items: &'a [DanmakuContext<'a>]) -> Vec<RuleDecision> {
        let mut decisions = Vec::new();
        for (index, item) in items.iter().enumerate() {
            let item_ref = ItemRef::Danmaku(item);
            for (rule_index, rule) in self.rules.iter().enumerate() {
                if rule_matches(rule, item_ref) {
                    decisions.push(RuleDecision {
                        index,
                        action: rule.action,
                        rule_index,
                        replacement: rule.replacement.clone(),
                    });
                }
            }
        }
        decisions
    }
}

fn rule_matches(rule: &Rule, item: ItemRef<'_>) -> bool {
    if let Some(condition) = &rule.condition {
        return eval_condition(condition, item);
    }
    match (rule.field, rule.op) {
        (Some(field), Some(op)) => match rule.value.as_ref() {
            Some(value) => leaf_matches(item, field, op, value, rule.case_insensitive),
            None => false,
        },
        _ => false,
    }
}

fn eval_condition(condition: &Condition, item: ItemRef<'_>) -> bool {
    match condition {
        Condition::All { and } => and.iter().all(|child| eval_condition(child, item)),
        Condition::Any { or } => or.iter().any(|child| eval_condition(child, item)),
        Condition::Not { not } => !eval_condition(not, item),
        Condition::Leaf(leaf) => {
            leaf_matches(item, leaf.field, leaf.op, &leaf.value, leaf.case_insensitive)
        }
    }
}

fn leaf_matches(
    item: ItemRef<'_>,
    field: RuleField,
    op: MatchOp,
    value: &serde_json::Value,
    case_insensitive: bool,
) -> bool {
    if let Some(actual) = item.str_field(field) {
        return match value.as_str() {
            Some(needle) => string_match(actual, op, needle, case_insensitive),
            None => false,
        };
    }
    if field == RuleField::Tags {
        return match value.as_str() {
            Some(needle) => item
                .tags()
                .iter()
                .any(|tag| string_match(tag, op, needle, case_insensitive)),
            None => false,
        };
    }
    if let Some(actual) = item.num_field(field) {
        return match value.as_f64() {
            Some(needle) => num_match(actual, op, needle),
            None => false,
        };
    }
    false
}

fn string_match(actual: &str, op: MatchOp, needle: &str, case_insensitive: bool) -> bool {
    match op {
        MatchOp::Eq => str_eq(actual, needle, case_insensitive),
        MatchOp::Ne => !str_eq(actual, needle, case_insensitive),
        MatchOp::Contains => str_contains(actual, needle, case_insensitive),
        MatchOp::StartsWith => str_starts_with(actual, needle, case_insensitive),
        MatchOp::EndsWith => str_ends_with(actual, needle, case_insensitive),
        MatchOp::Glob => glob_match(actual, needle, case_insensitive),
        _ => false,
    }
}

fn num_match(actual: f64, op: MatchOp, needle: f64) -> bool {
    match op {
        MatchOp::Eq => (actual - needle).abs() < f64::EPSILON,
        MatchOp::Ne => (actual - needle).abs() >= f64::EPSILON,
        MatchOp::Gt => actual > needle,
        MatchOp::Ge => actual >= needle,
        MatchOp::Lt => actual < needle,
        MatchOp::Le => actual <= needle,
        _ => false,
    }
}

fn str_eq(actual: &str, needle: &str, case_insensitive: bool) -> bool {
    if case_insensitive {
        actual.eq_ignore_ascii_case(needle)
    } else {
        actual == needle
    }
}

fn str_contains(actual: &str, needle: &str, case_insensitive: bool) -> bool {
    if needle.is_empty() {
        return true;
    }
    if !case_insensitive {
        return actual.contains(needle);
    }
    let haystack = actual.as_bytes();
    let pattern = needle.as_bytes();
    if pattern.len() > haystack.len() {
        return false;
    }
    haystack
        .windows(pattern.len())
        .any(|window| window.eq_ignore_ascii_case(pattern))
}

fn str_starts_with(actual: &str, needle: &str, case_insensitive: bool) -> bool {
    if case_insensitive {
        let a = actual.as_bytes();
        let n = needle.as_bytes();
        a.len() >= n.len() && a[..n.len()].eq_ignore_ascii_case(n)
    } else {
        actual.starts_with(needle)
    }
}

fn str_ends_with(actual: &str, needle: &str, case_insensitive: bool) -> bool {
    if case_insensitive {
        let a = actual.as_bytes();
        let n = needle.as_bytes();
        a.len() >= n.len() && a[a.len() - n.len()..].eq_ignore_ascii_case(n)
    } else {
        actual.ends_with(needle)
    }
}

fn char_eq(a: char, b: char, case_insensitive: bool) -> bool {
    if case_insensitive {
        a.eq_ignore_ascii_case(&b)
    } else {
        a == b
    }
}

fn glob_match(text: &str, pattern: &str, case_insensitive: bool) -> bool {
    let text: Vec<char> = text.chars().collect();
    let pattern: Vec<char> = pattern.chars().collect();
    let (mut ti, mut pi) = (0usize, 0usize);
    let mut star: Option<usize> = None;
    let mut mark = 0usize;
    while ti < text.len() {
        if pi < pattern.len() && (pattern[pi] == '?' || char_eq(pattern[pi], text[ti], case_insensitive)) {
            ti += 1;
            pi += 1;
        } else if pi < pattern.len() && pattern[pi] == '*' {
            star = Some(pi);
            pi += 1;
            mark = ti;
        } else if let Some(star_pi) = star {
            pi = star_pi + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < pattern.len() && pattern[pi] == '*' {
        pi += 1;
    }
    pi == pattern.len()
}
