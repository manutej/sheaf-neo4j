//! The typed vocabulary shared by every node. The status scale and the edge-kind ordinal are the Rust image of
//! bend/Sheaf.bend (Status / level / MemKind) — see tests/bridge_b.rs.
use serde::{Deserialize, Serialize};

/// SPEC v1.18 status lattice. `level` is the Bend scale (quarter units shifted by +2 so every level is a Nat):
/// verified 6 · partly 5 · search 4 · claimed 3 · unverified 2 · not found 1 · refuted 0. `value` is the SPEC's real
/// status s = (level − 2) / 4, so with gain g = 4 the discord g²(Δs)² is exactly (Δlevel)².
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Status {
    #[serde(rename = "verified")] Verified, #[serde(rename = "partly verified")] Partly, #[serde(rename = "search-verified")] SearchVerified,
    #[serde(rename = "claimed")] Claimed, #[serde(rename = "unverified")] Unverified, #[serde(rename = "not found")] NotFound, #[serde(rename = "refuted")] Refuted,
}

impl Status {
    pub const ALL: [Status; 7] = [Status::Verified, Status::Partly, Status::SearchVerified, Status::Claimed, Status::Unverified, Status::NotFound, Status::Refuted];
    pub fn parse(s: &str) -> Option<Status> {
        Some(match s {
            "verified" => Status::Verified, "partly verified" => Status::Partly, "search-verified" => Status::SearchVerified,
            "claimed" => Status::Claimed, "unverified" => Status::Unverified, "not found" => Status::NotFound, "refuted" => Status::Refuted,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        match self { Status::Verified => "verified", Status::Partly => "partly verified", Status::SearchVerified => "search-verified",
                     Status::Claimed => "claimed", Status::Unverified => "unverified", Status::NotFound => "not found", Status::Refuted => "refuted" }
    }
    pub fn level(self) -> u64 {
        match self { Status::Verified => 6, Status::Partly => 5, Status::SearchVerified => 4, Status::Claimed => 3, Status::Unverified => 2, Status::NotFound => 1, Status::Refuted => 0 }
    }
    pub fn value(self) -> f64 { (self.level() as f64 - 2.0) / 4.0 }
    pub fn nearest(s: f64) -> Status {
        let mut best = Status::Unverified; let mut d = f64::INFINITY;
        for st in Status::ALL { let dd = (st.value() - s).abs(); if dd < d { d = dd; best = st; } }
        best
    }
}

/// Gain on the status / assertiveness coordinates (SPEC v1.18 R-DETECT-19).
pub const GAIN: f64 = 4.0;
/// Detection threshold on discord g²(Δs)² (R-DETECT-19: every differing pair scores ≥ 1 > 0.5; equal pairs score 0).
pub const FLAG_THRESHOLD: f64 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind { Source, Claim, Topic }
impl Kind {
    pub fn parse(s: &str) -> Option<Kind> { Some(match s { "source" => Kind::Source, "claim" => Kind::Claim, "topic" => Kind::Topic, _ => return None }) }
    pub fn name(self) -> &'static str { match self { Kind::Source => "source", Kind::Claim => "claim", Kind::Topic => "topic" } }
}

/// Edge kinds of the memory contract (R-TYPE-03); `ordinal` is Bend's MemKind constructor order = Haskell kindOrdinal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeType { Related, SameSlug, About, Logged, ClaimOf }
impl EdgeType {
    pub fn parse(s: &str) -> Option<EdgeType> {
        Some(match s { "related" => EdgeType::Related, "same_slug" => EdgeType::SameSlug, "about" => EdgeType::About, "logged" => EdgeType::Logged, "claim_of" => EdgeType::ClaimOf, _ => return None })
    }
    pub fn name(self) -> &'static str { match self { EdgeType::Related => "related", EdgeType::SameSlug => "same_slug", EdgeType::About => "about", EdgeType::Logged => "logged", EdgeType::ClaimOf => "claim_of" } }
    pub fn ordinal(self) -> u64 { match self { EdgeType::Related => 0, EdgeType::SameSlug => 1, EdgeType::About => 2, EdgeType::Logged => 3, EdgeType::ClaimOf => 4 } }
}

/// What ingest produces: strings as found, nothing interpreted (so validate can name every error).
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct RawCorpus {
    pub nodes: Vec<RawNode>,
    pub edges: Vec<RawEdge>,
    /// N1: a link that cannot become an edge is a NAMED error, not a silent drop
    pub ingest_errors: Vec<String>,
}

fn de_assertive<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    struct V;
    impl<'de> serde::de::Visitor<'de> for V {
        type Value = u8;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("0, 1, true or false") }
        fn visit_bool<E: serde::de::Error>(self, v: bool) -> Result<u8, E> { Ok(u8::from(v)) }
        fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<u8, E> {
            match v { 0 => Ok(0), 1 => Ok(1), _ => Err(E::custom(format!("assertive must be 0, 1, true or false, got {v}"))) }
        }
        fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<u8, E> {
            match v { 0 => Ok(0), 1 => Ok(1), _ => Err(E::custom(format!("assertive must be 0, 1, true or false, got {v}"))) }
        }
    }
    d.deserialize_any(V)
}

struct Assertive(u8);
impl<'de> Deserialize<'de> for Assertive {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> { de_assertive(d).map(Assertive) }
}

/// Skip unknown JSON fields while still refusing duplicate keys inside nested objects.
struct StrictIgnored;
impl<'de> Deserialize<'de> for StrictIgnored {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = StrictIgnored;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("any JSON value") }
            fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> { Ok(StrictIgnored) }
            fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> { Ok(StrictIgnored) }
            fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> { Ok(StrictIgnored) }
            fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> { Ok(StrictIgnored) }
            fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> { Ok(StrictIgnored) }
            fn visit_unit<E>(self) -> Result<Self::Value, E> { Ok(StrictIgnored) }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                while seq.next_element::<StrictIgnored>()?.is_some() {}
                Ok(StrictIgnored)
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut seen = std::collections::BTreeSet::new();
                while let Some(k) = map.next_key::<String>()? {
                    if !seen.insert(k.clone()) { return Err(serde::de::Error::custom(format!("duplicate key {k:?}"))); }
                    let _: StrictIgnored = map.next_value()?;
                }
                Ok(StrictIgnored)
            }
        }
        d.deserialize_any(V)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RawNode { pub id: String, pub kind: String, pub status: String, pub assertive: u8 }
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RawEdge { pub u: String, pub v: String, #[serde(rename = "type")] pub ty: String }

impl<'de> Deserialize<'de> for RawCorpus {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = RawCorpus;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("a JSON object with 'nodes' and 'edges' lists") }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let (mut nodes, mut edges, mut ingest_errors) = (None, None, None);
                let mut seen = std::collections::BTreeSet::new();
                while let Some(k) = map.next_key::<String>()? {
                    if !seen.insert(k.clone()) { return Err(serde::de::Error::custom(format!("duplicate key {k:?}"))); }
                    match k.as_str() {
                        "nodes" => nodes = Some(map.next_value()?),
                        "edges" => edges = Some(map.next_value()?),
                        "ingest_errors" => ingest_errors = Some(map.next_value()?),
                        _ => { let _: StrictIgnored = map.next_value()?; }
                    }
                }
                Ok(RawCorpus {
                    nodes: nodes.ok_or_else(|| serde::de::Error::missing_field("nodes"))?,
                    edges: edges.ok_or_else(|| serde::de::Error::missing_field("edges"))?,
                    ingest_errors: ingest_errors.unwrap_or_default(),
                })
            }
        }
        d.deserialize_map(V)
    }
}

impl<'de> Deserialize<'de> for RawNode {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = RawNode;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("a JSON object representing a node") }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let (mut id, mut kind, mut status, mut assertive) = (None, None, None, None);
                let mut seen = std::collections::BTreeSet::new();
                while let Some(k) = map.next_key::<String>()? {
                    if !seen.insert(k.clone()) { return Err(serde::de::Error::custom(format!("duplicate key {k:?}"))); }
                    match k.as_str() {
                        "id" => id = Some(map.next_value()?),
                        "kind" => kind = Some(map.next_value()?),
                        "status" => status = Some(map.next_value()?),
                        "assertive" => assertive = Some(map.next_value::<Assertive>()?.0),
                        _ => { let _: StrictIgnored = map.next_value()?; }
                    }
                }
                Ok(RawNode {
                    id: id.ok_or_else(|| serde::de::Error::missing_field("id"))?,
                    kind: kind.ok_or_else(|| serde::de::Error::missing_field("kind"))?,
                    status: status.ok_or_else(|| serde::de::Error::missing_field("status"))?,
                    assertive: assertive.unwrap_or(0),
                })
            }
        }
        d.deserialize_map(V)
    }
}

impl<'de> Deserialize<'de> for RawEdge {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = RawEdge;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("a JSON object representing an edge") }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let (mut u, mut v, mut ty) = (None, None, None);
                let mut seen = std::collections::BTreeSet::new();
                while let Some(k) = map.next_key::<String>()? {
                    if !seen.insert(k.clone()) { return Err(serde::de::Error::custom(format!("duplicate key {k:?}"))); }
                    match k.as_str() {
                        "u" => u = Some(map.next_value()?),
                        "v" => v = Some(map.next_value()?),
                        "type" => ty = Some(map.next_value()?),
                        _ => { let _: StrictIgnored = map.next_value()?; }
                    }
                }
                Ok(RawEdge {
                    u: u.ok_or_else(|| serde::de::Error::missing_field("u"))?,
                    v: v.ok_or_else(|| serde::de::Error::missing_field("v"))?,
                    ty: ty.ok_or_else(|| serde::de::Error::missing_field("type"))?,
                })
            }
        }
        d.deserialize_map(V)
    }
}

/// What validate produces: typed, canonical (nodes sorted by id; edges a set ordered by (type, u, v) — N2).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Corpus { pub nodes: Vec<Node>, pub edges: Vec<CEdge>, pub ingest_errors: Vec<String> }
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Node { pub id: String, pub kind: Kind, pub status: Status, pub assertive: bool }
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct CEdge { pub ty: EdgeType, pub u: String, pub v: String }

impl CEdge {
    /// The flag key (Bend Label{kind, u, v}; the runtime spelling is the report's edge label).
    pub fn label(&self) -> String { format!("{}:{}->{}", self.ty.name(), self.u, self.v) }
}

impl Corpus {
    pub fn index(&self, id: &str) -> Option<usize> { self.nodes.binary_search_by(|n| n.id.as_str().cmp(id)).ok() }
    pub fn node(&self, id: &str) -> Option<&Node> { self.index(id).map(|i| &self.nodes[i]) }
    pub fn topics(&self) -> usize { self.nodes.iter().filter(|n| n.kind == Kind::Topic).count() }
}
