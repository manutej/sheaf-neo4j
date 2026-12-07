//! Facts and the append-only bitemporal log (SPEC 1.1). A fact is an attributed, time-stamped claim:
//!   (id, subject, attr, value, valid [vf, vt), tx = HLC stamp, agent, source, op)
//! `attr` is a property name, or "@labels" (node existence + labels) or "@rel" ({type, start, end}) for structure.
//! Laws here: T0 append-only (no API removes or edits a fact) · stamps strictly increase with the log (HLC) · fact ids
//! are content hashes, so re-appending the same fact is idempotent · T3 the log is a set: every derived view sorts by
//! (tx, id), never by arrival.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

/// +∞ for open valid intervals.
pub const FOREVER: i64 = i64::MAX;

/// Hybrid logical clock stamp: physical wall time (caller-supplied, ms), a counter that breaks ties and absorbs clock
/// skew, and the agent as the last tiebreak. Totally ordered (lexicographic).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Stamp {
    pub wall: i64,
    pub counter: u32,
    pub agent: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Op {
    Assert,
    Supersede,
    Retract,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fact {
    #[serde(default)]
    pub id: String,
    pub subject: String,
    pub attr: String,
    #[serde(default)]
    pub value: Value,
    pub vf: i64,
    #[serde(default = "forever")]
    pub vt: i64,
    #[serde(default)]
    pub tx: Option<Stamp>,
    pub agent: String,
    #[serde(default)]
    pub source: String,
    #[serde(default = "assert_op")]
    pub op: Op,
    /// for supersede / retract: the fact this one replaces or withdraws
    #[serde(default)]
    pub target: Option<String>,
    /// set by commit when the gate quarantined the delta this fact arrived in: kept and reported, not part of the accepted view
    #[serde(default)]
    pub quarantined: bool,
}
fn forever() -> i64 {
    FOREVER
}
fn assert_op() -> Op {
    Op::Assert
}

impl Fact {
    /// Content id: everything that makes the claim, nothing about when or how it arrived (so a replay or a retry is the same fact).
    pub fn content_id(&self) -> String {
        let canon = serde_json::json!([
            self.subject,
            self.attr,
            self.value,
            self.vf,
            self.vt,
            self.agent,
            self.source,
            self.op,
            self.target
        ]);
        sheaf_graph::sha256_hex(canon.to_string().as_bytes())[..20].to_string()
    }
    pub fn valid_at(&self, v: i64) -> bool {
        self.vf <= v && v < self.vt
    }
    pub fn overlaps(&self, vf: i64, vt: i64) -> bool {
        self.vf < vt && vf < self.vt
    }
    pub fn stamp(&self) -> &Stamp {
        self.tx.as_ref().expect("committed facts carry a stamp")
    }
    pub fn check(&self) -> Vec<String> {
        let mut v = vec![];
        if self.subject.is_empty() {
            v.push("subject is empty".into());
        }
        for (name, f) in [
            ("subject", &self.subject),
            ("attr", &self.attr),
            ("agent", &self.agent),
            ("source", &self.source),
        ] {
            if f.chars().any(|c| c.is_control()) {
                v.push(format!("{name} contains a control character"));
            }
        }
        if self.attr.is_empty() {
            v.push("attr is empty".into());
        }
        if self.agent.is_empty() {
            v.push("agent is empty (every fact is attributed)".into());
        }
        if self.source.is_empty() {
            v.push("source is empty (every fact says where it came from)".into());
        }
        if self.attr.starts_with('@') && self.attr != "@labels" && self.attr != "@rel" {
            v.push(format!(
                "{} is not a structural attribute (only @labels and @rel)",
                self.attr
            ));
        }
        if self.op == Op::Retract && !self.value.is_null() {
            v.push("a retract carries value null".into());
        }
        if self.vf >= self.vt {
            v.push(format!(
                "valid interval [{}, {}) is empty",
                self.vf, self.vt
            ));
        }
        match self.op {
            Op::Assert => {
                if self.target.is_some() {
                    v.push("an assert has no target".into());
                }
            }
            Op::Supersede | Op::Retract => {
                if self.target.is_none() {
                    v.push(format!("{:?} needs a target fact id", self.op));
                }
            }
        }
        if self.attr == "@labels"
            && !(self.value.is_array()
                && self.value.as_array().unwrap().iter().all(|x| x.is_string()))
            && self.op != Op::Retract
        {
            v.push("@labels value must be a list of strings".into());
        }
        if self.attr == "@rel"
            && self.op != Op::Retract
            && !(self.value.get("type").and_then(|x| x.as_str()).is_some()
                && self.value.get("start").and_then(|x| x.as_str()).is_some()
                && self.value.get("end").and_then(|x| x.as_str()).is_some())
        {
            v.push("@rel value must be {type, start, end} strings".into());
        }
        v
    }
}

/// The append-only log. Facts are only ever appended; ids are unique; stamps strictly increase in append order.
#[derive(Debug, Clone, Default)]
pub struct Log {
    facts: Vec<Fact>,
    index: HashMap<String, usize>,
}
impl PartialEq for Log {
    fn eq(&self, o: &Log) -> bool {
        self.facts == o.facts
    }
}

impl Log {
    pub fn new() -> Log {
        Log::default()
    }
    pub fn facts(&self) -> &[Fact] {
        &self.facts
    }
    pub fn head(&self) -> Option<&Stamp> {
        self.facts.last().map(|f| f.stamp())
    }
    pub fn contains(&self, id: &str) -> bool {
        self.index.contains_key(id)
    }
    pub fn get(&self, id: &str) -> Option<&Fact> {
        self.index.get(id).map(|&i| &self.facts[i])
    }

    /// HLC: the next stamp after the head for a proposed wall time.
    pub fn next_stamp(&self, wall: i64, agent: &str) -> Stamp {
        match self.head() {
            Some(h) => tick(h, wall, agent),
            _ => Stamp {
                wall,
                counter: 0,
                agent: agent.into(),
            },
        }
    }

    /// Append a batch at one wall time (T0, IF-FACT-APPEND): all-or-nothing; every error named; targets must exist (in the
    /// log or earlier in the batch) and be about the same key; an already-present content id is skipped (idempotent).
    pub fn append(
        &mut self,
        batch: Vec<Fact>,
        wall: i64,
        quarantined: bool,
    ) -> Result<Vec<String>, Vec<String>> {
        let staged = self.stage(batch, wall)?;
        let mut out = vec![];
        for mut f in staged {
            f.quarantined = quarantined;
            out.push(f.id.clone());
            self.index.insert(f.id.clone(), self.facts.len());
            self.facts.push(f);
        }
        Ok(out)
    }

    /// Validate and stamp a batch as `append` would, without appending: the gate's staged delta (no log copy).
    pub fn stage(&self, batch: Vec<Fact>, wall: i64) -> Result<Vec<Fact>, Vec<String>> {
        // stamps continue from this log's head; targets may be in this log or earlier in the batch
        let mut errs = vec![];
        let mut out: Vec<Fact> = vec![];
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut out_ix: HashMap<String, usize> = HashMap::new();
        let mut head = self.head().cloned();
        for (i, mut f) in batch.into_iter().enumerate() {
            for e in f.check() {
                errs.push(format!("fact {i} ({} {}): {e}", f.subject, f.attr));
            }
            f.id = f.content_id();
            if let Some(t) = &f.target {
                match self
                    .get(t)
                    .or_else(|| out_ix.get(t.as_str()).map(|&k| &out[k]))
                {
                    None => errs.push(format!("fact {i}: target {t} is not in the log")),
                    Some(g)
                        if (g.subject.as_str(), g.attr.as_str())
                            != (f.subject.as_str(), f.attr.as_str()) =>
                    {
                        errs.push(format!(
                            "fact {i}: target {t} is about ({}, {}), not ({}, {})",
                            g.subject, g.attr, f.subject, f.attr
                        ))
                    }
                    _ => {}
                }
            }
            if self.contains(&f.id) || !seen.insert(f.id.clone()) {
                continue;
            }
            out_ix.insert(f.id.clone(), out.len());
            let s = match &head {
                Some(h) => tick(h, wall, &f.agent),
                None => Stamp {
                    wall,
                    counter: 0,
                    agent: f.agent.clone(),
                },
            };
            head = Some(s.clone());
            f.tx = Some(s);
            out.push(f);
        }
        if errs.is_empty() {
            Ok(out)
        } else {
            Err(errs)
        }
    }

    /// The log prefix with tx ≤ t (T1's order: prefixes).
    pub fn prefix<'a>(&'a self, t: &'a Stamp) -> impl Iterator<Item = &'a Fact> + 'a {
        self.facts.iter().filter(move |f| f.stamp() <= t)
    }

    /// Canonical digest of the prefix ≤ t (certificate basis).
    pub fn digest(&self, t: Option<&Stamp>) -> String {
        let mut ids: Vec<(&Stamp, &str, bool)> = self
            .facts
            .iter()
            .filter(|f| t.is_none_or(|t| f.stamp() <= t))
            .map(|f| (f.stamp(), f.id.as_str(), f.quarantined))
            .collect();
        ids.sort();
        sheaf_graph::sha256_hex(serde_json::to_string(&ids).unwrap().as_bytes())
    }

    /// Canonical digest of the prefix ≤ basis, where no basis means the empty prefix (a certificate's basis).
    pub fn basis_digest(&self, basis: Option<&Stamp>) -> String {
        match basis {
            Some(_) => self.digest(basis),
            None => sheaf_graph::sha256_hex(b"[]"),
        }
    }

    /// Rebuild a log from committed facts in any order (T3 replay): sorted by (tx, id). A log read from a file is not
    /// trusted: every fact must carry a stamp, be well formed and carry its own content id; one id appears at one stamp;
    /// two facts never share a stamp.
    pub fn from_facts(mut facts: Vec<Fact>) -> Result<Log, String> {
        for f in &facts {
            if f.tx.is_none() {
                return Err(format!(
                    "fact {} ({} {}) has no stamp",
                    f.id, f.subject, f.attr
                ));
            }
            let e = f.check();
            if !e.is_empty() {
                return Err(format!(
                    "fact {} ({} {}): {}",
                    f.id,
                    f.subject,
                    f.attr,
                    e.join("; ")
                ));
            }
            if f.id != f.content_id() {
                return Err(format!(
                    "fact {} ({} {}) does not carry its content id {}: edited or forged",
                    f.id,
                    f.subject,
                    f.attr,
                    f.content_id()
                ));
            }
        }
        facts.sort_by(|a, b| a.stamp().cmp(b.stamp()).then(a.id.cmp(&b.id)));
        for w in facts.windows(2) {
            if w[0].stamp() == w[1].stamp() && w[0].id != w[1].id {
                return Err(format!("two facts share stamp {:?}", w[0].stamp()));
            }
        }
        facts.dedup_by(|a, b| a.id == b.id && a.tx == b.tx);
        let mut index = HashMap::with_capacity(facts.len());
        for (i, f) in facts.iter().enumerate() {
            if index.insert(f.id.clone(), i).is_some() {
                return Err(format!("fact {} appears at two stamps", f.id));
            }
        }
        Ok(Log { facts, index })
    }
}

/// The HLC tick after `h` for a proposed wall time; the counter rolls into the wall instead of overflowing.
fn tick(h: &Stamp, wall: i64, agent: &str) -> Stamp {
    if wall > h.wall {
        return Stamp {
            wall,
            counter: 0,
            agent: agent.into(),
        };
    }
    match h.counter.checked_add(1) {
        Some(c) => Stamp {
            wall: h.wall,
            counter: c,
            agent: agent.into(),
        },
        None => Stamp {
            wall: h.wall.saturating_add(1),
            counter: 0,
            agent: agent.into(),
        },
    }
}

/// Helper for tests and the CLI: a property assertion.
pub fn assert(
    subject: &str,
    attr: &str,
    value: Value,
    vf: i64,
    vt: i64,
    agent: &str,
    source: &str,
) -> Fact {
    Fact {
        id: String::new(),
        subject: subject.into(),
        attr: attr.into(),
        value,
        vf,
        vt,
        tx: None,
        agent: agent.into(),
        source: source.into(),
        op: Op::Assert,
        target: None,
        quarantined: false,
    }
}
pub fn node(subject: &str, labels: &[&str], vf: i64, agent: &str) -> Fact {
    assert(
        subject,
        "@labels",
        serde_json::json!(labels),
        vf,
        FOREVER,
        agent,
        "structure",
    )
}
pub fn rel(subject: &str, ty: &str, start: &str, end: &str, vf: i64, agent: &str) -> Fact {
    assert(
        subject,
        "@rel",
        serde_json::json!({"type": ty, "start": start, "end": end}),
        vf,
        FOREVER,
        agent,
        "structure",
    )
}
pub fn supersede(target: &Fact, value: Value, vf: i64, vt: i64, agent: &str, source: &str) -> Fact {
    Fact {
        op: Op::Supersede,
        target: Some(target.id.clone()),
        ..assert(&target.subject, &target.attr, value, vf, vt, agent, source)
    }
}
pub fn retract(target: &Fact, agent: &str, source: &str) -> Fact {
    Fact {
        op: Op::Retract,
        target: Some(target.id.clone()),
        value: Value::Null,
        ..assert(
            &target.subject,
            &target.attr,
            Value::Null,
            target.vf,
            target.vt,
            agent,
            source,
        )
    }
}
