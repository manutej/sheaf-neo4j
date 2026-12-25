//! Tier X: O2–O6 and K2 over every skill of `common::domain()` and every admissible hole choice.
mod common;
use sheaf_graph::operad::{compose, unit_for, Kind, Port, Skill, Step, Wire};
use sheaf_graph::skillsheaf::{cohomology, glue, skill_sheaf, Types};

fn fits(g: &Skill, f: &Skill, h: &str) -> bool { let s = f.step(h).unwrap(); sheaf_graph::operad::iface(&s.inputs, &s.outputs) == g.interface() }
fn holes(f: &Skill) -> Vec<String> { f.steps.iter().map(|s| s.id.clone()).collect() }

#[test]
fn domain_is_well_typed_and_nontrivial() {
    let d = common::domain();
    assert_eq!(d.len(), 498, "unexpected domain size: {}", d.len());
    for s in &d { assert!(s.check().is_empty(), "{:?}: {:?}", s, s.check()); }
    eprintln!("X domain: {} skills", d.len());
}

#[test]
fn o2_o3_closure_and_interface_exhaustive() {
    let d = common::domain(); let (mut ok, mut refused) = (0, 0);
    for f in &d { for h in holes(f) { for g in &d {
        match compose(f, &h, g) {
            Ok(c) => { assert!(fits(g, f, &h)); assert!(c.check().is_empty()); assert_eq!(c.interface(), f.interface()); ok += 1; }
            Err(_) => { assert!(!fits(g, f, &h), "refused a fitting composition {} ∘_{h} {}", f.name, g.name); refused += 1; }
        }
    } } }
    eprintln!("O2/O3: {ok} compositions built, {refused} refused (all refusals were interface mismatches)");
    assert_eq!(ok, 13_340);
    assert_eq!(refused, 444_820);
}

#[test]
fn o4_unit_laws_exhaustive() {
    let d = common::domain();
    for f in &d {
        for h in holes(f) { // right unit: f ∘_h unit(h) ≅ f, renaming h/u ↦ h
            let u = unit_for("unit", f.step(&h).unwrap());
            let c = compose(f, &h, &u).unwrap();
            let hu = format!("{h}/u");
            assert_eq!(c.rename(&|id| if id == hu { h.clone() } else { id.to_string() }).normal(), f.normal(), "right unit at {h} of {}", f.name);
        }
        // left unit: unit(interface f) ∘_u f ≅ f, stripping the "u/" prefix
        let box_ = Step { id: "u".into(), kind: Kind::Hole, inputs: f.inputs.clone(), outputs: f.outputs.clone() };
        let u = unit_for("unit", &box_);
        let c = compose(&u, "u", f).unwrap();
        assert_eq!(c.rename(&|id| id.strip_prefix("u/").unwrap_or(id).to_string()).normal(), f.normal(), "left unit of {}", f.name);
    }
}

#[test]
fn o5_associativity_exhaustive() {
    let d = common::domain(); let mut n = 0;
    for f in &d { for h in holes(f) { for g in d.iter().filter(|g| fits(g, f, &h)) { for k in holes(g) { for k2 in d.iter().filter(|x| fits(x, g, &k)) {
        let left = compose(&compose(f, &h, g).unwrap(), &format!("{h}/{k}"), k2).unwrap();
        let right = compose(f, &h, &compose(g, &k, k2).unwrap()).unwrap();
        assert_eq!(left.normal(), right.normal(), "assoc {} ∘{h} ({} ∘{k} {})", f.name, g.name, k2.name);
        n += 1;
    } } } } }
    eprintln!("O5: {n} triples"); assert_eq!(n, 346_840);
}

#[test]
fn o6_interchange_exhaustive() {
    let d = common::domain(); let mut n = 0;
    for f in d.iter().filter(|f| f.steps.len() == 2) {
        let (h1, h2) = ("s0", "s1");
        for g1 in d.iter().filter(|g| fits(g, f, h1)) { for g2 in d.iter().filter(|g| fits(g, f, h2)) {
            let a = compose(&compose(f, h1, g1).unwrap(), h2, g2).unwrap();
            let b = compose(&compose(f, h2, g2).unwrap(), h1, g1).unwrap();
            assert_eq!(a.normal(), b.normal()); n += 1;
        } }
    }
    eprintln!("O6: {n} pairs"); assert_eq!(n, 90_828);
}

#[test]
fn k2_bridge_law_exhaustive_through_the_core() {
    let d = common::domain();
    let types = Types::from_value(&serde_json::json!({"A": "number", "B": "number"})).unwrap();
    let mut n = 0;
    for f in &d { for h in holes(f) { for g in d.iter().filter(|g| fits(g, f, &h)) {
        let c = compose(f, &h, g).unwrap();
        let a = cohomology(&skill_sheaf(&c, &types, "")).unwrap();
        let b = cohomology(&glue(f, &h, g, &types)).unwrap();
        assert_eq!(a, b, "K2 fails for {} ∘_{h} {}", f.name, g.name); n += 1;
    } } }
    eprintln!("K2: {n} compositions checked through sheaf-core"); assert_eq!(n, 13_340);
}

#[test]
fn k2_holds_with_opaque_ports_on_the_loan_skills() {
    let sf = sheaf_graph::skillsheaf::load_skills(&common::fixture("skills.json")).unwrap();
    let get = |n: &str| sf.skills.iter().find(|s| s.name == n).unwrap().clone();
    let (f, g) = (get("loan_approval"), get("risk_pipeline"));
    let c = compose(&f, "risk_model", &g).unwrap();
    assert_eq!(cohomology(&skill_sheaf(&c, &sf.types, "")).unwrap(), cohomology(&glue(&f, "risk_model", &g, &sf.types)).unwrap());
}

#[test]
fn o1_check_names_every_violation() {
    let p = |n: &str, t: &str| Port { name: n.into(), ty: t.into() };
    let s = Skill { name: "bad".into(), inputs: vec![p("a", "A")], outputs: vec![p("o", "B"), p("o", "B")],
        steps: vec![Step { id: "x".into(), kind: Kind::Script, inputs: vec![p("i", "A")], outputs: vec![p("y", "A")] },
                    Step { id: "x".into(), kind: Kind::Script, inputs: vec![], outputs: vec![] }],
        wires: vec![Wire { from: "$in.a".into(), to: "$out.o".into() }, Wire { from: "x.y".into(), to: "x.i".into() }, Wire { from: "$in.zz".into(), to: "x.i".into() }] };
    let v = s.check().join("\n");
    for needle in ["duplicate step id x", "duplicate port o", "type A does not match B", "is fed by 2 wires", "$in.zz is not an outer input", "cycle"] {
        assert!(v.contains(needle), "missing {needle:?} in\n{v}");
    }
}
