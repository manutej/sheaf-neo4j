//! Bridge B: the Rust runtime agrees with bend/PROOF.bend main() (and therefore with haskell/Bridge.hs — bridge A
//! checks those two) on the shared demo lines. The expected strings below ARE the Bend output; haskell/run.sh
//! re-derives them on every run, and this test fails if Rust's encoder shapes, level scale, decoder or diff drift.
mod common;
use common::*;
use sheaf_audit::*;

const BEND_MEMORY: &str = "memory:0>3:1,1x2,1x2;3>5:1,1x2,1x2;1>2:1,1x2,1x2;0>1:1,1x2,1x2;";
const BEND_FILL: &str = "fill:0>4:1,1x2,1x1;4>2:1,1x1,1x2;1>3:1,1x2,1x2;";
const BEND_DECODE: &str = "decode:consistent,local,cyclic,mixed";
const BEND_DIFF: &str = "diff_new:2,False,True";

fn shape(v: &serde_json::Value) -> String { format!("{}x{}", v.as_array().unwrap().len(), v[0].as_array().unwrap().len()) }
fn render(spec: &serde_json::Value, ids: &[&str]) -> Vec<String> {
    spec["edges"].as_array().unwrap().iter().map(|e| {
        let idx = |s: &str| ids.iter().position(|x| *x == s).unwrap();
        format!("{}>{}:{},{},{}", idx(e["u"].as_str().unwrap()), idx(e["v"].as_str().unwrap()), e["Fu"].as_array().unwrap().len(), shape(&e["Fu"]), shape(&e["Fv"]))
    }).collect()
}
fn bend_set(line: &str) -> Vec<String> { let mut v: Vec<String> = line.split_once(':').unwrap().1.split(';').filter(|s| !s.is_empty()).map(String::from).collect(); v.sort(); v }

#[test]
fn memory_encoder_shapes_match_bend() {
    let ids = ["0", "1", "2", "3", "4", "5"];
    let c = corpus(ids.iter().map(|i| node(i, if *i == "3" { Kind::Claim } else { Kind::Source }, Status::Verified, false)).collect(),
                   vec![edge(EdgeType::ClaimOf, "0", "3"), edge(EdgeType::About, "3", "5"), edge(EdgeType::SameSlug, "1", "2"), edge(EdgeType::Related, "0", "1")]);
    let j = encode::memory_spec_json(&c, 1, &Default::default());
    let mut got = render(&j, &ids); got.sort();
    assert_eq!(got, bend_set(BEND_MEMORY));
}

#[test]
fn fill_encoder_shapes_match_bend() {
    let ids = ["0", "1", "2", "3", "4"];
    let c = corpus(ids.iter().map(|i| node(i, if *i == "4" { Kind::Topic } else { Kind::Source }, Status::Verified, false)).collect(),
                   vec![edge(EdgeType::About, "0", "4"), edge(EdgeType::About, "4", "2"), edge(EdgeType::Related, "1", "3")]);
    let j = fill::fill_spec_json(&c, 1);
    let mut got = render(&j, &ids); got.sort();
    assert_eq!(got, bend_set(BEND_FILL));
}

#[test]
fn decoder_and_levels_match_bend() {
    use verdict::{decode, Verdict};
    let line = format!("decode:{},{},{},{}", decode(true, 900, 100).name(), decode(false, 1000, 0).name(), decode(false, 0, 1000).name(), decode(false, 835, 165).name());
    assert_eq!(line, BEND_DECODE);
    assert_eq!(Status::ALL.map(|s| s.level()), [6, 5, 4, 3, 2, 1, 0]);
    assert_eq!(decode(false, 51, 51), Verdict::Mixed);
    assert_eq!([EdgeType::Related, EdgeType::SameSlug, EdgeType::About, EdgeType::Logged, EdgeType::ClaimOf].map(|k| k.ordinal()), [0, 1, 2, 3, 4]);
}

#[test]
fn diff_demo_matches_bend() {
    // PROOF.bend demo_prev / demo_cur on Label{kind,u,v}, spelled as runtime labels
    let lab = |k: u64, u: u64, v: u64| format!("{}:{u}->{v}", [EdgeType::Related, EdgeType::SameSlug, EdgeType::About, EdgeType::Logged, EdgeType::ClaimOf][k as usize].name());
    let prev: detect::Flags = [(lab(0, 0, 1), 4.0), (lab(4, 0, 3), 16.0), (lab(2, 3, 5), 1.0)].into_iter().collect();
    let cur: detect::Flags = [(lab(4, 0, 3), 36.0), (lab(1, 1, 2), 9.0), (lab(0, 0, 1), 4.0), (lab(2, 5, 3), 1.0)].into_iter().collect();
    let new = diff::new_flags(&prev, &cur);
    let subset = prev.keys().all(|k| cur.contains_key(k));
    let disjoint = new.iter().all(|k| !prev.contains_key(k));
    let b = |x: bool| if x { "True" } else { "False" };
    assert_eq!(format!("diff_new:{},{},{}", new.len(), b(subset), b(disjoint)), BEND_DIFF);
}
