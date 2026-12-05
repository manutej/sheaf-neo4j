//! 1.2 type : SheafSchema × PropertyGraph → TypedSchema, and 1.3.3 encode : property value → ℝ.
//! The schema is the ontology: each label declares its stalk (named coordinates read from properties), each
//! relationship type declares which coordinates must agree across it, with gains — PG-Schema-style declarations compiled
//! into restriction maps (white-space item 5 in RESEARCH/06).
//!
//! ```json
//! {"format":"sheaf-schema/v1",
//!  "policy":{"tau":1e-6,"epsilon":1e-9},
//!  "labels":{"Application":{"risk":{"prop":"risk_score","encode":{"affine":[0,1]}}}},
//!  "relations":{"ASSESSED_BY":[{"from":"Application","to":"RiskAssessment","agree":[{"u":"risk","v":"risk"}]}]}}
//! ```
//! Laws: T1 agree coordinates exist on the declared labels · T2 gains finite non-zero, affine lo < hi, ordinals finite ·
//! E1 affine monotone, maps [lo,hi] → [0,1] · E2 ordinal = lookup · E3 unknown/ill-typed value = missing + warning.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Encode {
    Number,
    Bool,
    Affine([f64; 2]),
    Ordinal(BTreeMap<String, f64>),
}
impl Default for Encode { fn default() -> Self { Encode::Number } }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coord { pub prop: String, #[serde(default)] pub encode: Encode }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Agree { pub u: String, pub v: String, #[serde(default = "one")] pub gu: f64, #[serde(default = "one")] pub gv: f64 }
fn one() -> f64 { 1.0 }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule { pub from: String, pub to: String, pub agree: Vec<Agree> }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Rules { One(Rule), Many(Vec<Rule>) }
impl Rules { pub fn list(&self) -> Vec<&Rule> { match self { Rules::One(r) => vec![r], Rules::Many(v) => v.iter().collect() } } }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy { #[serde(default = "tau")] pub tau: f64, #[serde(default = "eps")] pub epsilon: f64, #[serde(default = "seed")] pub seed: u64 }
fn tau() -> f64 { 1e-6 } fn eps() -> f64 { 1e-9 } fn seed() -> u64 { 1 }
impl Default for Policy { fn default() -> Self { Policy { tau: tau(), epsilon: eps(), seed: seed() } } }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schema {
    pub format: String,
    #[serde(default)] pub policy: Policy,
    pub labels: BTreeMap<String, BTreeMap<String, Coord>>,
    #[serde(default)] pub relations: BTreeMap<String, Rules>,
}

pub const FORMAT: &str = "sheaf-schema/v1";

/// 1.2 type: parse + T1/T2. Returns every violation, by name.
pub fn load(text: &str) -> Result<Schema, Vec<String>> {
    let s: Schema = serde_json::from_str(text).map_err(|e| vec![format!("schema is not sheaf-schema/v1 JSON: {e}")])?;
    let v = check(&s); if v.is_empty() { Ok(s) } else { Err(v) }
}

/// A name that can be emitted as a backtick-quoted Cypher identifier with no escape interpretation: non-empty, no
/// backslash (Cypher interprets \uXXXX inside backticks), no control or line-separator characters (E1).
pub fn safe_name(s: &str) -> bool { !s.is_empty() && !s.chars().any(|c| c == '\\' || c.is_control() || c == '\u{2028}' || c == '\u{2029}') }

pub fn check(s: &Schema) -> Vec<String> {
    let mut v = vec![];
    for (label, coords) in &s.labels { if !safe_name(label) { v.push(format!("label {label:?}: names may not be empty or contain a backslash or control characters")); }
        for c in coords.values() { if !safe_name(&c.prop) { v.push(format!("{label}: property name {:?} may not be empty or contain a backslash or control characters", c.prop)); } } }
    for ty in s.relations.keys() { if !safe_name(ty) { v.push(format!("relationship type {ty:?}: names may not be empty or contain a backslash or control characters")); } }
    if s.format != FORMAT { v.push(format!("format must be {FORMAT}, got {}", s.format)); }
    if !(s.policy.tau.is_finite() && s.policy.tau >= 0.0) { v.push("policy.tau must be finite and >= 0".into()); }
    if !(s.policy.epsilon.is_finite() && s.policy.epsilon >= 0.0) { v.push("policy.epsilon must be finite and >= 0".into()); }
    for (label, coords) in &s.labels { for (name, c) in coords {
        if name.contains('.') || name.contains('#') || !safe_name(name) { v.push(format!("{label}.{name:?}: coordinate names may not be empty or contain '.', '#', a backslash or control characters")); }
        match &c.encode {
            Encode::Affine([lo, hi]) => if !(lo.is_finite() && hi.is_finite() && lo < hi) { v.push(format!("{label}.{name}: affine needs finite lo < hi")); },
            Encode::Ordinal(t) => { if t.is_empty() { v.push(format!("{label}.{name}: empty ordinal table")); }
                                    if t.values().any(|x| !x.is_finite()) { v.push(format!("{label}.{name}: ordinal values must be finite")); } }
            _ => {}
        }
    } }
    for (ty, rules) in &s.relations { for (i, r) in rules.list().into_iter().enumerate() {
        for (side, label) in [("from", &r.from), ("to", &r.to)] { if !s.labels.contains_key(label) { v.push(format!("{ty}[{i}].{side}: label {label} has no stalk declared")); } }
        if r.agree.is_empty() { v.push(format!("{ty}[{i}]: agree list is empty")); }
        for (k, a) in r.agree.iter().enumerate() {
            if !s.labels.get(&r.from).is_some_and(|c| c.contains_key(&a.u)) { v.push(format!("{ty}[{i}].agree[{k}].u: {} is not a coordinate of {}", a.u, r.from)); }
            if !s.labels.get(&r.to).is_some_and(|c| c.contains_key(&a.v)) { v.push(format!("{ty}[{i}].agree[{k}].v: {} is not a coordinate of {}", a.v, r.to)); }
            for (g, n) in [(a.gu, "gu"), (a.gv, "gv")] { if !(g.is_finite() && (1e-100..=1e100).contains(&g.abs())) { v.push(format!("{ty}[{i}].agree[{k}].{n}: gain must be finite and non-zero, with 1e-100 <= |gain| <= 1e100 (so squares and sums of squares stay in f64)")); } }
        }
    } }
    v
}

/// Inverse of `encode` for reporting a filled value in the property's own units: affine back to [lo, hi], ordinal to
/// the nearest table entry (ties → the alphabetically first key), bool to ≥ 0.5.
pub fn decode(e: &Encode, x: f64) -> Value {
    match e {
        Encode::Number => serde_json::json!(x),
        Encode::Bool => Value::Bool(x >= 0.5),
        Encode::Affine([lo, hi]) => serde_json::json!(lo + x * (hi - lo)),
        Encode::Ordinal(t) => t.iter().min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()).then(a.0.cmp(b.0)))
                                .map(|(k, _)| Value::String(k.clone())).unwrap_or(Value::Null),
    }
}

/// Result of encoding one property value.
#[derive(Debug, Clone, PartialEq)]
pub enum Enc { Value(f64), Missing, Bad(String) }

/// 1.3.3 encode (E1–E3). `None` raw = property absent.
pub fn encode(e: &Encode, raw: Option<&Value>) -> Enc {
    let Some(raw) = raw else { return Enc::Missing };
    if raw.is_null() { return Enc::Missing; }
    let num = || raw.as_f64().filter(|x| x.is_finite());
    if let Some(x) = raw.as_f64() { if x.abs() > 1e75 { return Enc::Bad(format!("|{x:e}| exceeds 1e75 (the core's bound)")); } }
    match e {
        Encode::Number => num().map(Enc::Value).unwrap_or_else(|| Enc::Bad(format!("expected a number, got {raw}"))),
        Encode::Bool => match raw { Value::Bool(b) => Enc::Value(if *b { 1.0 } else { 0.0 }), _ => Enc::Bad(format!("expected a boolean, got {raw}")) },
        Encode::Affine([lo, hi]) => match num().map(|x| (x - lo) / (hi - lo)) {
            Some(y) if y.is_finite() && y.abs() <= 1e75 => Enc::Value(y),
            Some(y) => Enc::Bad(format!("{raw} encodes to {y:e}, beyond the core's bound 1e75")),
            None => Enc::Bad(format!("expected a number, got {raw}")) },
        Encode::Ordinal(t) => match raw.as_str().and_then(|s| t.get(s)) { Some(x) => Enc::Value(*x),
                                                                          None => Enc::Bad(format!("{raw} is not in the ordinal table")) },
    }
}
