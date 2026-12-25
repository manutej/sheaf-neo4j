//! Spec laws of 1.3 engine and 1.4 audit (neo4j/v2/spec.json). The core (sheaf_cli through sheaf_graph) appears here
//! only as the oracle.
mod common;
use common::*;
use rayon::prelude::*;
use serde_json::json;
use sheaf_chrono::audit::{audit, block_results};
use sheaf_chrono::engine::{
    self, blocks, run, run_serial, solve, solve_capped, Block, BlockResult, Cache, ENGINE_VERSION,
};
use sheaf_chrono::fact::{self, Fact, Log, FOREVER};
use sheaf_chrono::recall::recall;
use sheaf_chrono::view::{as_of, View};
use sheaf_graph::compile::{compile, CoordNode, CoordSheaf, Row};
use std::collections::{BTreeMap, BTreeSet};

fn js<T: serde::Serialize>(t: &T) -> String {
    serde_json::to_string(t).unwrap()
}
fn chain(
    n: usize,
    vals: &[(usize, f64)],
    gains: &dyn Fn(usize) -> f64,
    close: Option<f64>,
) -> CoordSheaf {
    let mut nodes: Vec<CoordNode> = (0..n)
        .map(|i| CoordNode {
            id: format!("c{i:06}.x"),
            node: format!("c{i:06}"),
            coord: "x".into(),
            prop: "x".into(),
            raw: None,
            value: None,
        })
        .collect();
    for &(i, v) in vals {
        nodes[i].value = Some(v);
        nodes[i].raw = Some(json!(v));
    }
    let mut rows: Vec<Row> = (1..n)
        .map(|i| Row {
            label: format!("r{i:06}#0"),
            rel: format!("r{i:06}"),
            ty: "T".into(),
            k: 0,
            u: i - 1,
            v: i,
            gu: 1.0,
            gv: gains(i),
        })
        .collect();
    if let Some(g) = close {
        rows.push(Row {
            label: "rz#0".into(),
            rel: "rz".into(),
            ty: "T".into(),
            k: 0,
            u: n - 1,
            v: 0,
            gu: 1.0,
            gv: g,
        });
    }
    CoordSheaf {
        nodes,
        rows,
        warnings: vec![],
        illtyped: vec![],
    }
}
fn results(cs: &CoordSheaf) -> (Vec<Block>, Vec<BlockResult>) {
    let b = blocks(cs, "test-salt");
    let r = run_serial(&b);
    (b, r)
}
/// φ by breadth-first propagation in f64 (exact for gains 1, 2, −1), None if a row disagrees
fn phi_of(b: &Block) -> Option<Vec<f64>> {
    let n = b.nodes.len();
    let mut p: Vec<Option<f64>> = vec![None; n];
    p[0] = Some(1.0);
    loop {
        let mut ch = false;
        for r in &b.rows {
            match (p[r.u], p[r.v]) {
                (Some(a), None) => {
                    p[r.v] = Some(r.gu * a / r.gv);
                    ch = true;
                }
                (None, Some(c)) => {
                    p[r.u] = Some(r.gv * c / r.gu);
                    ch = true;
                }
                _ => {}
            }
        }
        if !ch {
            break;
        }
    }
    let p: Vec<f64> = p.into_iter().map(|v| v.unwrap()).collect();
    if b.rows.iter().all(|r| r.gv * p[r.v] == r.gu * p[r.u]) {
        Some(p)
    } else {
        None
    }
}
fn rec(b: &Block) -> Vec<(usize, f64)> {
    b.nodes
        .iter()
        .enumerate()
        .filter_map(|(i, c)| c.value.map(|v| (i, v)))
        .collect()
}
/// the oracle's (O, ω): least squares over c, and the minimax over c on all candidate breakpoints
fn oracle(b: &Block) -> (f64, f64) {
    let xb = rec(b);
    match phi_of(b) {
        None => (
            xb.iter().map(|(_, v)| v * v).sum(),
            xb.iter().map(|(_, v)| v.abs()).fold(0.0, f64::max),
        ),
        Some(_) if xb.is_empty() => (0.0, 0.0),
        Some(p) => {
            let c = xb.iter().map(|&(i, v)| v * p[i]).sum::<f64>()
                / xb.iter().map(|&(i, _)| p[i] * p[i]).sum::<f64>();
            let o = xb.iter().map(|&(i, v)| (v - c * p[i]).powi(2)).sum::<f64>();
            let g = |c: f64| {
                xb.iter()
                    .map(|&(i, v)| (v - c * p[i]).abs())
                    .fold(0.0, f64::max)
            };
            let mut cands = vec![];
            for &(i, v) in &xb {
                cands.push(v / p[i]);
                for &(j, w) in &xb {
                    for s in [1.0, -1.0] {
                        let d = p[i] - s * p[j];
                        if d != 0.0 {
                            cands.push((v - s * w) / d);
                        }
                    }
                }
            }
            (o, cands.into_iter().map(g).fold(f64::INFINITY, f64::min))
        }
    }
}
fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol * (1.0 + a.abs().max(b.abs()))
}

#[test]
fn law_s1_fast_path_equals_core() {
    let cases = d_sheaf();
    assert_eq!(cases.len(), 34_698);
    let n: usize = cases
        .par_iter()
        .map(|cs| {
            let or = sheaf_graph::coherence::fill(cs, 1).unwrap();
            let rep = sheaf_graph::core_analyze(&cs.spec(&or.x, 1), None).unwrap();
            let (bs, rs) = results(cs);
            assert_eq!(rs.iter().map(|r| r.h0).sum::<usize>(), rep.h0.dim, "H0");
            assert_eq!(rs.iter().map(|r| r.h1).sum::<usize>(), rep.h1.dim, "H1");
            let mut x = vec![f64::NAN; cs.nodes.len()];
            let mut d = vec![f64::NAN; cs.rows.len()];
            for (b, r) in bs.iter().zip(&rs) {
                for (a, &i) in b.global_nodes.iter().enumerate() {
                    x[i] = r.x[a];
                }
                for (a, &j) in b.global_rows.iter().enumerate() {
                    d[j] = r.row_discord[a];
                }
            }
            for (i, c) in cs.nodes.iter().enumerate() {
                match c.value {
                    Some(v) => assert_eq!(x[i].to_bits(), v.to_bits()),
                    None => assert!(
                        (x[i] - or.x[i]).abs() <= 1e-9,
                        "fill {i}: {} vs {}",
                        x[i],
                        or.x[i]
                    ),
                }
            }
            let mut core_d = vec![0.0; cs.rows.len()];
            for e in &rep.edges_by_discord {
                core_d[e.edge] = e.discord;
            }
            for j in 0..cs.rows.len() {
                assert!((d[j] - core_d[j]).abs() <= 1e-9, "discord row {j}");
            }
            1
        })
        .sum();
    assert_eq!(n, 34_698);
}
#[test]
fn law_obs_def_distance_to_sections() {
    let cases = d_sheaf();
    assert_eq!(cases.len(), 34_698);
    let n: usize = cases
        .par_iter()
        .map(|cs| {
            let (bs, rs) = results(cs);
            let mut k = 0;
            for (b, r) in bs.iter().zip(&rs) {
                let (o, _) = oracle(b);
                assert!(
                    (r.obstruction - o).abs() <= 1e-12 * (1.0 + o),
                    "O {} vs {o}",
                    r.obstruction
                );
                // O = 0 ⇔ the recorded values extend: the minimum fill energy with them fixed is 0
                if r.recorded > 0 {
                    assert_eq!(
                        r.obstruction <= 1e-12,
                        r.energy <= 1e-12,
                        "O = 0 iff extendable"
                    );
                }
                if r.recorded == 0 {
                    assert_eq!(r.obstruction, 0.0);
                }
                k += 1;
            }
            k
        })
        .sum();
    eprintln!("OBS-DEF: {n} blocks");
}
#[test]
fn law_obs_pair_omega_is_chebyshev_distance() {
    let cases = d_sheaf();
    assert_eq!(cases.len(), 34_698);
    cases.par_iter().for_each(|cs| {
        let (bs, rs) = results(cs);
        for (b, r) in bs.iter().zip(&rs) {
            let (o, w) = oracle(b);
            let xb = rec(b);
            assert!(
                (r.omega - w).abs() <= 1e-12 * (1.0 + w),
                "ω {} vs {w}",
                r.omega
            );
            assert!(
                r.omega * r.omega <= o + 1e-12 && o <= xb.len() as f64 * r.omega * r.omega + 1e-12,
                "sandwich"
            );
            assert_eq!(r.omega == 0.0, r.obstruction <= 1e-24, "ω = 0 ⇔ O = 0");
            match phi_of(b) {
                Some(_) if xb.len() <= 1 => {
                    assert_eq!(r.omega, 0.0);
                    assert!(r.witness.is_none());
                }
                Some(p) => {
                    if r.omega > 0.0 {
                        let (a, c) = r.witness.clone().expect("witness");
                        let ix = |id: &str| b.nodes.iter().position(|n| n.id == id).unwrap();
                        let (i, j) = (ix(&a), ix(&c));
                        let rho = p[i] / p[j];
                        let (xi, xj) = (b.nodes[i].value.unwrap(), b.nodes[j].value.unwrap());
                        let d = if rho.abs() <= 1.0 {
                            (xi - rho * xj).abs() / (1.0 + rho.abs())
                        } else {
                            (xj - xi / rho).abs() / (1.0 + 1.0 / rho.abs())
                        };
                        assert!(
                            (d - r.omega).abs() <= 1e-12 * (1.0 + d),
                            "the witness pair attains ω"
                        );
                        assert!(a <= c);
                    }
                }
                None => assert_eq!(r.omega, xb.iter().map(|(_, v)| v.abs()).fold(0.0, f64::max)),
            }
        }
    });
}
#[test]
fn law_obs_mono_insertions_never_lower() {
    let cases = d_sheaf();
    assert_eq!(cases.len(), 34_698);
    let (case_count, n): (usize, usize) = cases
        .par_iter()
        .map(|cs| {
            let (bb, br) = results(cs);
            let mut ins: Vec<CoordSheaf> = vec![];
            let nn = cs.nodes.len();
            for i in 0..nn {
                if cs.nodes[i].value.is_none() {
                    for v in [0.0, 1.0, 3.0] {
                        let mut c = cs.clone();
                        c.nodes[i].value = Some(v);
                        c.nodes[i].raw = Some(json!(v));
                        ins.push(c);
                    }
                }
            }
            for u in 0..nn {
                for v in u + 1..nn {
                    for g in [1.0, 2.0, -1.0] {
                        let mut c = cs.clone();
                        c.rows.push(Row {
                            label: "zz#0".into(),
                            rel: "zz".into(),
                            ty: "T".into(),
                            k: 0,
                            u,
                            v,
                            gu: 1.0,
                            gv: g,
                        });
                        ins.push(c);
                    }
                }
            }
            for u in 0..nn {
                for g in [1.0, 2.0, -1.0] {
                    for val in [None, Some(0.0), Some(1.0), Some(3.0)] {
                        let mut c = cs.clone();
                        c.nodes.push(CoordNode {
                            id: "zz.x".into(),
                            node: "zz".into(),
                            coord: "x".into(),
                            prop: "x".into(),
                            raw: val.map(|v| json!(v)),
                            value: val,
                        });
                        c.rows.push(Row {
                            label: "zz#0".into(),
                            rel: "zz".into(),
                            ty: "T".into(),
                            k: 0,
                            u,
                            v: nn,
                            gu: 1.0,
                            gv: g,
                        });
                        ins.push(c);
                    }
                }
            }
            for c in &ins {
                let (ab, ar) = results(c);
                for (b, r) in ab.iter().zip(&ar) {
                    let ids: BTreeSet<&str> = b.nodes.iter().map(|n| n.id.as_str()).collect();
                    let preds: Vec<&BlockResult> = bb
                        .iter()
                        .zip(&br)
                        .filter(|(p, _)| p.nodes.iter().any(|n| ids.contains(n.id.as_str())))
                        .map(|(_, r)| r)
                        .collect();
                    let (so, mw) = (
                        preds.iter().map(|p| p.obstruction).sum::<f64>(),
                        preds.iter().map(|p| p.omega).fold(0.0, f64::max),
                    );
                    assert!(
                        r.obstruction >= so - 1e-12 * (1.0 + so),
                        "O fell: {} < {so}",
                        r.obstruction
                    );
                    assert!(
                        r.omega >= mw - 1e-12 * (1.0 + mw),
                        "ω fell: {} < {mw}",
                        r.omega
                    );
                }
            }
            (1usize, ins.len())
        })
        .reduce(|| (0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    eprintln!("OBS-MONO: {n} insertions over {case_count} cases");
    assert_eq!(case_count, 34_698);
    assert_eq!(n, 2_335_140);
}
#[test]
fn law_obs_len_length_free() {
    for n in [0usize, 1, 30, 1_000, 100_000] {
        let cs = chain(n + 2, &[(0, 0.0), (n + 1, 1.0)], &|_| 1.0, None);
        let (_, r) = results(&cs);
        assert_eq!(r.len(), 1);
        let r = &r[0];
        assert!((r.obstruction - 0.5).abs() <= 1e-12, "O at n = {n}");
        assert!((r.omega - 0.5).abs() <= 1e-12, "ω at n = {n}");
        assert!(
            close(r.energy, 1.0 / (n + 1) as f64, 1e-9),
            "energy {} at n = {n}",
            r.energy
        );
        assert_eq!(r.status, "ok");
    }
}
#[test]
fn law_sol_hol_log_space_holonomy() {
    let half = |i: usize| if i <= 10_000 { 2.0 } else { 0.5 };
    let b = |cs: &CoordSheaf| blocks(cs, "s").remove(0);
    let trivial = chain(20_001, &[], &half, Some(1.0));
    let broken = chain(20_001, &[], &half, Some(2.0));
    let sign = chain(20_001, &[], &half, Some(-1.0));
    let ph = engine::free_section(20_001, &b(&trivial).rows)
        .expect("trivial holonomy around 2^10000 · 2^-10000");
    assert!(ph.iter().all(|(l, _)| l.is_finite()));
    let m = ph.iter().map(|p| p.0.abs()).fold(0.0, f64::max);
    assert!(
        (m - 10_000.0 * 2f64.ln()).abs() <= 1e-6 * m,
        "log|φ| spans 2^±10000 without overflow"
    );
    assert!(engine::free_section(20_001, &b(&broken).rows).is_none());
    assert!(
        engine::free_section(20_001, &b(&sign).rows).is_none(),
        "odd sign parity"
    );
    assert_eq!(solve(&b(&trivial)).h0, 1);
    assert_eq!(solve(&b(&broken)).h0, 0);
    assert_eq!(solve(&b(&broken)).kind, "holonomy");
    let two = chain(20_001, &[(0, 1.0), (20_000, 1.0)], &|_| 2.0, None);
    let r = solve(&b(&two));
    assert!(
        (r.omega - 1.0).abs() < 1e-9 && r.omega * r.omega > 1e-6,
        "two recorded values 2^20000 apart in φ: ω = {}",
        r.omega
    );
    let open = chain(20_001, &[(0, 1.0)], &|_| 2.0, None);
    let r = solve(&b(&open));
    assert!(r.x.iter().all(|v| v.is_finite()) && r.h0 == 1 && r.omega == 0.0);
}
#[test]
fn law_sol_fill_boundary_fixed_and_grounding() {
    let cases = d_sheaf();
    cases.par_iter().for_each(|cs| {
        let (bs, rs) = results(cs);
        for (b, r) in bs.iter().zip(&rs) {
            for (i, c) in b.nodes.iter().enumerate() {
                if let Some(v) = c.value {
                    assert_eq!(r.x[i].to_bits(), v.to_bits());
                }
            }
            if r.missing == 0 {
                assert_eq!(r.iterations, 0);
            }
            if r.recorded == 0 {
                assert!(r.x.iter().all(|&v| v == 0.0));
                assert_eq!(r.unique, !r.free_section);
            } else {
                assert!(r.unique);
                for (i, c) in b.nodes.iter().enumerate() {
                    if c.value.is_none() {
                        // stationarity: ∂E/∂x_i = 0
                        let g: f64 = b
                            .rows
                            .iter()
                            .map(|w| {
                                let d = w.gv * r.x[w.v] - w.gu * r.x[w.u];
                                (if w.v == i { w.gv * d } else { 0.0 })
                                    - (if w.u == i { w.gu * d } else { 0.0 })
                            })
                            .sum();
                        assert!(g.abs() <= 1e-9, "gradient {g}");
                    }
                }
            }
        }
    });
}
#[test]
fn law_eng_key_binds_engine_schema_policy_content() {
    let cs = chain(
        5,
        &[(0, 1.0), (3, 2.0)],
        &|i| if i == 2 { 2.0 } else { 1.0 },
        Some(0.5),
    );
    let key = |cs: &CoordSheaf, salt: &str| {
        blocks(cs, salt)
            .iter()
            .map(|b| b.key.clone())
            .collect::<Vec<_>>()
    };
    let k0 = key(&cs, "salt");
    // independent statement of the canonical bytes
    let canon = |engine: &str, b: &Block, salt: &str| {
        let f = |x: &str| format!("{}:{x}", x.len());
        let mut s = format!("{}{}N{}:", f(engine), f(salt), b.nodes.len());
        for n in &b.nodes {
            s += &f(&n.id);
            s += &n
                .value
                .map(|v| format!("{:016x};", v.to_bits()))
                .unwrap_or("-;".into());
        }
        s += &format!("R{}:", b.rows.len());
        for r in &b.rows {
            s += &f(&r.label);
            s += &format!(
                "{}:{}:{:016x}:{:016x};",
                r.u,
                r.v,
                r.gu.to_bits(),
                r.gv.to_bits()
            );
        }
        s
    };
    let b0 = blocks(&cs, "salt").remove(0);
    assert_eq!(
        b0.key,
        sheaf_graph::sha256_hex(canon(ENGINE_VERSION, &b0, "salt").as_bytes())
    );
    assert_ne!(
        b0.key,
        sheaf_graph::sha256_hex(canon("sheaf-chrono-engine/2", &b0, "salt").as_bytes()),
        "engine version is in the key"
    );
    let (s1, st1) = one(&[("T", 1.0, 1.0)]);
    let mut s2 = s1.clone();
    s2.policy.tau = 2e-6;
    let st2 = st1.replace("\"labels\"", " \"labels\"");
    let salts = [
        sheaf_chrono::audit::salt(&st1, &s1),
        sheaf_chrono::audit::salt(&st2, &s1),
        sheaf_chrono::audit::salt(&st1, &s2),
    ];
    let ks: BTreeSet<Vec<String>> = salts.iter().map(|s| key(&cs, s)).collect();
    assert_eq!(ks.len(), 3, "schema byte and τ are in the key");
    let mut muts: Vec<CoordSheaf> = vec![];
    {
        let mut c = cs.clone();
        c.nodes[0].value = Some(f64::from_bits(1.0f64.to_bits() + 1));
        muts.push(c);
    }
    {
        let mut c = cs.clone();
        c.rows[1].gv = 3.0;
        muts.push(c);
    }
    {
        let mut c = cs.clone();
        c.nodes[4].id = "c999.x".into();
        muts.push(c);
    }
    {
        let mut c = cs.clone();
        c.rows.push(Row {
            label: "extra#0".into(),
            rel: "extra".into(),
            ty: "T".into(),
            k: 0,
            u: 1,
            v: 3,
            gu: 1.0,
            gv: 1.0,
        });
        muts.push(c);
    }
    {
        let mut c = cs.clone();
        c.nodes[1].value = Some(5.0);
        muts.push(c);
    }
    for m in &muts {
        assert_ne!(key(m, "salt"), k0);
    }
    // reorder input lines: permute nodes and rows
    let perm = [3usize, 0, 4, 1, 2];
    let inv: Vec<usize> = (0..5)
        .map(|i| perm.iter().position(|&p| p == i).unwrap())
        .collect();
    let mut c = cs.clone();
    c.nodes = perm.iter().map(|&i| cs.nodes[i].clone()).collect();
    c.rows.reverse();
    for r in c.rows.iter_mut() {
        r.u = inv[r.u];
        r.v = inv[r.v];
    }
    assert_eq!(key(&c, "salt"), k0);
    // anything outside the block
    let mut c = cs.clone();
    c.nodes.push(CoordNode {
        id: "zz.x".into(),
        node: "zz".into(),
        coord: "x".into(),
        prop: "x".into(),
        raw: None,
        value: Some(9.0),
    });
    c.nodes.push(CoordNode {
        id: "zy.x".into(),
        node: "zy".into(),
        coord: "x".into(),
        prop: "x".into(),
        raw: None,
        value: None,
    });
    c.rows.push(Row {
        label: "o#0".into(),
        rel: "o".into(),
        ty: "T".into(),
        k: 0,
        u: 5,
        v: 6,
        gu: 1.0,
        gv: 1.0,
    });
    assert!(key(&c, "salt").contains(&k0[0]));
    // trust, agents, stamps: a log with other agents and stamps compiles to the same block
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let l1 = log_of(vec![
        n("a", "s"),
        n("b", "s"),
        x("a", 1.0, 0, FOREVER, "s"),
        e("r", "a", "b", "s"),
    ]);
    let mut l2 = Log::new();
    l2.append(
        vec![
            e("r", "a", "b", "q"),
            n("b", "z"),
            x("a", 1.0, 0, FOREVER, "q"),
            n("a", "z"),
        ],
        777,
        false,
    )
    .unwrap();
    let k = |l: &Log| {
        audit(&as_of(l, 0, None, View::Accepted), &s, &st, &Cache::new())
            .unwrap()
            .blocks
            .keys()
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(k(&l1), k(&l2));
}
#[test]
fn law_c_key_equal_keys_equal_results() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let l = gen_log(11, &mixed_sizes(11, 40, 2, 40), 0.3, 1e-4, &[3, 9]);
    let snap = as_of(&l, 0, None, View::Accepted);
    let c = Cache::new();
    let cold = block_results(&snap, &s, &st, &c).unwrap();
    let warm = block_results(&snap, &s, &st, &c).unwrap();
    assert_eq!(js(&cold), js(&warm));
    let cs = compile(&snap.graph, &s).unwrap();
    let bs = blocks(&cs, &sheaf_chrono::audit::salt(&st, &s));
    for (b, r) in bs.iter().zip(&warm) {
        assert_eq!(js(&solve(b)), js(r), "a hit is a fresh solve");
    }
    // the same block in another log shares one result
    let other = gen_log(11, &mixed_sizes(11, 40, 2, 40), 0.3, 1e-4, &[3, 9]);
    let mut more = other.clone();
    more.append(
        vec![
            n("zz", "s"),
            n("zy", "s"),
            e("rz", "zz", "zy", "s"),
            x("zz", 4.0, 0, FOREVER, "s"),
        ],
        9_000,
        false,
    )
    .unwrap();
    let before = c.len();
    let (_, w) = engine::run(
        &blocks(
            &compile(&as_of(&more, 0, None, View::Accepted).graph, &s).unwrap(),
            &sheaf_chrono::audit::salt(&st, &s),
        ),
        &c,
    );
    assert_eq!(c.len(), before + 1);
    assert_eq!(w.solved, 1);
    assert_eq!(w.cache_hits, bs.len());
}
#[test]
fn law_w1_work_counters() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let l = gen_log(5, &mixed_sizes(5, 60, 2, 60), 0.3, 1e-4, &[]);
    let snap = as_of(&l, 0, None, View::Accepted);
    let c = Cache::new();
    let cs = compile(&snap.graph, &s).unwrap();
    let a = audit(&snap, &s, &st, &c).unwrap();
    let w = &a.work;
    assert_eq!(w.solved + w.cache_hits, w.blocks);
    assert_eq!(w.blocks, a.blocks.len());
    assert_eq!(w.solved, w.blocks);
    assert_eq!((w.coords, w.rows), (cs.nodes.len(), cs.rows.len()));
    assert!(w.cg_iterations > 0);
    assert_eq!(w.over_budget, 0);
    let b = audit(&snap, &s, &st, &c).unwrap();
    assert_eq!(
        (b.work.solved, b.work.cache_hits, b.work.cg_iterations),
        (0, b.work.blocks, 0)
    );
    assert_eq!(a.body(), b.body(), "counters are outside the body");
}
#[test]
fn law_p3_counted_budget_over_budget_verdict() {
    // every solve stays within its cap
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let l = gen_log(3, &mixed_sizes(3, 80, 3, 200), 0.3, 1e-4, &[]);
    let snap = as_of(&l, 0, None, View::Accepted);
    let cs = compile(&snap.graph, &s).unwrap();
    for b in blocks(&cs, "s") {
        let r = solve(&b);
        assert!(r.iterations <= 20 * b.nodes.len() + 200);
        assert_eq!(r.status, "ok");
    }
    // a ring with a chord, two recorded values, ten missing: one CG iteration does not converge
    let mut f = vec![];
    for i in 0..12 {
        f.push(n(&format!("k{i:02}"), "s"));
        f.push(e(
            &format!("rk{i:02}"),
            &format!("k{i:02}"),
            &format!("k{:02}", (i + 1) % 12),
            "s",
        ));
    }
    f.push(e("rkc", "k00", "k05", "s"));
    f.push(x("k00", 0.5, 0, FOREVER, "s"));
    f.push(x("k06", 0.5, 0, FOREVER, "s"));
    let l = log_of(f);
    let snap = as_of(&l, 0, None, View::Accepted);
    let capped = Cache::with_cap(1);
    let bl = blocks(&compile(&snap.graph, &s).unwrap(), "s").remove(0);
    let r = solve_capped(&bl, 1);
    assert_eq!(r.status, "over-budget");
    assert!(r.iterations <= 1);
    assert!(!r.converged);
    let a = audit(&snap, &s, &st, &capped).unwrap();
    assert_eq!(a.verdict, "over-budget");
    assert_eq!(a.over_budget.len(), 1);
    assert!(a.fills.is_empty(), "no fill is published");
    assert_eq!(a.work.over_budget, 1);
    let rc = recall(
        &l,
        &s,
        &st,
        "k03",
        "x",
        0,
        None,
        &Default::default(),
        &Cache::with_cap(1),
    )
    .unwrap();
    assert_eq!(rc.tag, "unknown");
    assert!(rc.recommendation.is_none());
    let full = recall(
        &l,
        &s,
        &st,
        "k03",
        "x",
        0,
        None,
        &Default::default(),
        &Cache::new(),
    )
    .unwrap();
    assert_eq!(full.tag, "filled-recommendation");
    let cert = sheaf_chrono::gate::gate(
        &l,
        &[x("k03", 0.5, 0, FOREVER, "s")],
        &s,
        &st,
        &Cache::with_cap(1),
        500,
    )
    .unwrap();
    assert_eq!(cert.verdict, sheaf_chrono::gate::Verdict::Quarantine);
    assert!(
        cert.reasons.iter().any(|r| r.contains(": Q7 ")),
        "{:?}",
        cert.reasons
    );
}
#[test]
fn law_loc_block_result_ignores_other_blocks() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let salt = sheaf_chrono::audit::salt(&st, &s);
    let facts = gen_facts(21, &vec![10; 200], 0.3, 1e-4, &[7]);
    let whole: BTreeMap<String, BlockResult> = {
        let snap = as_of(&log_of(facts.clone()), 0, None, View::Accepted);
        run_serial(&blocks(&compile(&snap.graph, &s).unwrap(), &salt))
            .into_iter()
            .map(|r| (r.key.clone(), r))
            .collect()
    };
    let shuffled: Vec<Fact> = {
        let mut v = facts.clone();
        v.reverse();
        v
    };
    let rev: BTreeMap<String, BlockResult> = {
        let snap = as_of(&log_of(shuffled), 0, None, View::Accepted);
        engine::run(
            &blocks(&compile(&snap.graph, &s).unwrap(), &salt),
            &Cache::new(),
        )
        .0
        .into_iter()
        .map(|r| (r.key.clone(), r))
        .collect()
    };
    assert_eq!(js(&whole), js(&rev));
    for b in 0..200 {
        let pre = format!("b{b:04}");
        let alone: Vec<Fact> = facts
            .iter()
            .filter(|f| f.subject.starts_with(&pre))
            .cloned()
            .collect();
        let snap = as_of(&log_of(alone), 0, None, View::Accepted);
        let r = run_serial(&blocks(&compile(&snap.graph, &s).unwrap(), &salt));
        assert_eq!(r.len(), 1);
        assert_eq!(js(&r[0]), js(&whole[&r[0].key]), "block {b}");
    }
    let mut big = gen_facts(22, &[10, 5_001], 0.3, 1e-4, &[]);
    big.retain(|f| !(f.subject.starts_with("b0001") && f.attr == "x" && f.subject != "b0001n0000"));
    let snap = as_of(&log_of(big.clone()), 0, None, View::Accepted);
    let rs = run_serial(&blocks(&compile(&snap.graph, &s).unwrap(), &salt));
    assert!(rs.iter().any(|r| r.missing == 5_000));
    let alone: Vec<Fact> = big
        .into_iter()
        .filter(|f| f.subject.starts_with("b0000"))
        .collect();
    let r1 = run_serial(&blocks(
        &compile(&as_of(&log_of(alone), 0, None, View::Accepted).graph, &s).unwrap(),
        &salt,
    ))
    .remove(0);
    assert_eq!(js(rs.iter().find(|r| r.key == r1.key).unwrap()), js(&r1));
}
#[test]
fn law_p1_parallel_equals_serial() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let sizes = mixed_sizes(31, 220, 2, 400);
    let l = gen_log(31, &sizes, 0.3, 1e-4, &[2, 50, 101]);
    let snap = as_of(&l, 0, None, View::Accepted);
    let bs = blocks(
        &compile(&snap.graph, &s).unwrap(),
        &sheaf_chrono::audit::salt(&st, &s),
    );
    assert!(bs.len() >= 200);
    let serial = js(&run_serial(&bs));
    let mut bodies = BTreeSet::new();
    let mut cg = 0;
    for th in [1, 2, 4, 8] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(th)
            .build()
            .unwrap();
        let (r, w) = pool.install(|| run(&bs, &Cache::new()));
        assert_eq!(js(&r), serial, "{th} threads");
        cg = w.cg_iterations;
        bodies.insert(pool.install(|| audit(&snap, &s, &st, &Cache::new()).unwrap().body()));
    }
    assert_eq!(bodies.len(), 1);
    assert!(cg > 0, "some blocks take the CG route");
}
#[test]
fn law_p2_incremental_equals_full() {
    const SEED: u64 = 0x5eed_0002;
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let n: usize = (0..200u64)
        .into_par_iter()
        .map(|k| {
            let mut r = Rng(SEED ^ (k * 0x9e37_79b9));
            let sizes = mixed_sizes(SEED + k, 30, 2, 30);
            let base = gen_log(SEED + k, &sizes, 0.3, 1e-4, &[]);
            let b = r.below(sizes.len());
            let i = r.below(sizes[b]);
            let id = format!("b{b:04}n{i:04}");
            let delta: Vec<Fact> = match r.below(3) {
                0 => {
                    let snap = as_of(&base, 0, None, View::Accepted);
                    let held = base
                        .facts()
                        .iter()
                        .find(|f| {
                            f.subject == id
                                && f.attr == "x"
                                && snap
                                    .graph
                                    .node(&id)
                                    .is_some_and(|n| n.props.contains_key("x"))
                        })
                        .cloned();
                    match held {
                        Some(t) => vec![fact::supersede(&t, json!(2.0), 0, FOREVER, "s", "p2")],
                        None => vec![x(&id, 0.1, 0, FOREVER, "s")],
                    }
                }
                1 => vec![n("zz", "s"), e("rzz", &id, "zz", "s")],
                _ => vec![x(&id, 0.3 + r.f(), 0, FOREVER, "s")],
            };
            let mut after = base.clone();
            after.append(delta, 9_000, false).unwrap();
            let c = Cache::new();
            let a0 = audit(&as_of(&base, 0, None, View::Accepted), &s, &st, &c).unwrap();
            let snap = as_of(&after, 0, None, View::Accepted);
            let warm = audit(&snap, &s, &st, &c).unwrap();
            let full = audit(&snap, &s, &st, &Cache::new()).unwrap();
            assert_eq!(warm.body(), full.body());
            let new_keys = warm
                .blocks
                .keys()
                .filter(|k| !a0.blocks.contains_key(*k))
                .count();
            assert_eq!(warm.work.solved, new_keys);
            assert!(
                new_keys <= 2,
                "a one-fact delta changes at most the blocks it touches"
            );
            1
        })
        .sum();
    assert_eq!(n, 200);
}
#[test]
fn law_det_canonical_fold() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let facts = gen_facts(41, &mixed_sizes(41, 120, 2, 80), 0.3, 1e-3, &[4, 40, 80]);
    let l = log_of(facts.clone());
    let snap = as_of(&l, 0, None, View::Accepted);
    let base = audit(&snap, &s, &st, &Cache::new()).unwrap();
    let body = base.body();
    let c = Cache::new();
    audit(&snap, &s, &st, &c).unwrap();
    for th in [1, 3, 8] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(th)
            .build()
            .unwrap();
        assert_eq!(
            pool.install(|| audit(&snap, &s, &st, &c).unwrap().body()),
            body
        );
        assert_eq!(
            pool.install(|| audit(&snap, &s, &st, &Cache::new()).unwrap().body()),
            body
        );
    }
    let mut sh = l.facts().to_vec();
    let mut r = Rng(9);
    for i in (1..sh.len()).rev() {
        sh.swap(i, r.below(i + 1));
    }
    assert_eq!(
        audit(
            &as_of(&Log::from_facts(sh).unwrap(), 0, None, View::Accepted),
            &s,
            &st,
            &Cache::new()
        )
        .unwrap()
        .body(),
        body,
        "input line order"
    );
    let mut rev = facts.clone();
    rev.reverse();
    let lr = log_of(rev);
    let other = audit(&as_of(&lr, 0, None, View::Accepted), &s, &st, &Cache::new()).unwrap();
    assert_eq!(
        erase(&serde_json::from_str(&other.body()).unwrap()),
        erase(&serde_json::from_str(&body).unwrap()),
        "arrival order changes stamps only"
    );
    // the fold: totals in key order, every list sorted by its stated key
    let rs = block_results(&snap, &s, &st, &Cache::new()).unwrap();
    assert!(rs.windows(2).all(|w| w[0].key < w[1].key));
    let mut e = 0.0;
    for r in &rs {
        e += r.energy;
    }
    assert_eq!(base.totals.energy.to_bits(), e.to_bits());
    assert_eq!(base.totals.h0, rs.iter().map(|r| r.h0).sum::<usize>());
    assert!(base.conflicts.windows(2).all(|w| w[0].block < w[1].block));
    assert!(base.fills.windows(2).all(|w| w[0].coord < w[1].coord));
    assert!(base
        .flags
        .windows(2)
        .all(|w| (-w[0].max_row_discord, &w[0].rel) <= (-w[1].max_row_discord, &w[1].rel)));
    assert_eq!(base.conflicts.len(), 3);
}
#[test]
fn law_obs_thr_conflict_iff_omega_squared_exceeds_tau() {
    let (s, st) = one(&[("T", 1.0, 1.0), ("D", 1.0, 2.0)]);
    let tau = s.policy.tau;
    let sig = tau.sqrt();
    for (d, want) in [
        (0.9 * sig, false),
        (1.9 * sig, false),
        (2.1 * sig, true),
        (1.0, true),
    ] {
        let l = log_of(vec![
            n("a", "s"),
            n("b", "s"),
            n("m", "s"),
            e("r1", "a", "m", "s"),
            e("r2", "m", "b", "s"),
            x("a", 0.3, 0, FOREVER, "s"),
            x("b", 0.3 + d, 0, FOREVER, "s"),
        ]);
        let a = audit(&as_of(&l, 0, None, View::Accepted), &s, &st, &Cache::new()).unwrap();
        assert_eq!(!a.conflicts.is_empty(), want, "d = {d}");
        for (k, (w, _, _)) in &a.blocks {
            assert_eq!(w * w > tau, a.conflicts.iter().any(|c| &c.block == k));
        }
        if want {
            let c = &a.conflicts[0];
            assert_eq!(c.witness, Some(("a.x".into(), "b.x".into())));
            assert_eq!(c.kind, "disagreement");
            assert_eq!(c.recorded.len(), 2);
            assert!(c.obstruction > 0.0 && c.energy > 0.0);
            assert_eq!(c.claims.len(), 2);
        }
    }
    let l = log_of(vec![
        n("a", "s"),
        n("b", "s"),
        e("r1", "a", "b", "s"),
        fact::rel("r2", "D", "b", "a", 0, "s"),
        x("a", 0.5, 0, FOREVER, "s"),
    ]);
    let a = audit(&as_of(&l, 0, None, View::Accepted), &s, &st, &Cache::new()).unwrap();
    assert_eq!(a.conflicts.len(), 1);
    assert_eq!(a.conflicts[0].kind, "holonomy");
    assert_eq!(a.conflicts[0].omega, 0.5);
}
#[test]
fn law_thr_int_verdict_is_intensive() {
    let st = json!({"format":"sheaf-schema/v1","labels":{"N":{"x":{"prop":"x"},"y":{"prop":"y"}}},"relations":{
        "T":{"from":"N","to":"N","agree":[{"u":"x","v":"x"}]},"T2":{"from":"N","to":"N","agree":[{"u":"x","v":"x"},{"u":"y","v":"y"}]},
        "TX":{"from":"N","to":"N","agree":[{"u":"x","v":"x"}]},"TY":{"from":"N","to":"N","agree":[{"u":"y","v":"y"}]}}}).to_string();
    let s = sheaf_graph::schema::load(&st).unwrap();
    let wit = |l: &Log| {
        let a = audit(&as_of(l, 0, None, View::Accepted), &s, &st, &Cache::new()).unwrap();
        a.conflicts
            .iter()
            .map(|c| (c.witness.clone().unwrap(), (c.omega * 1e9).round() as i64))
            .collect::<BTreeSet<_>>()
    };
    let core = vec![
        n("a", "s"),
        n("b", "s"),
        e("r", "a", "b", "s"),
        x("a", 0.0, 0, FOREVER, "s"),
        x("b", 1.0, 0, FOREVER, "s"),
    ];
    let w0 = wit(&log_of(core.clone()));
    assert_eq!(w0.len(), 1);
    let mut f = core.clone();
    f.extend(gen_facts(1, &vec![6; 50], 0.3, 0.0, &[]));
    assert_eq!(wit(&log_of(f)), w0, "(i) coherent blocks");
    let mut f = core.clone();
    f.extend(vec![
        n("p", "s"),
        n("q", "s"),
        e("rpq", "p", "q", "s"),
        x("p", 0.0, 0, FOREVER, "s"),
        x("q", 4e6, 0, FOREVER, "s"),
    ]);
    let w = wit(&log_of(f));
    assert!(
        w0.is_subset(&w) && w.len() == 2,
        "(ii) a conflict at scale 4e6 elsewhere"
    );
    let two = |pair: bool| {
        let mut f = vec![
            n("a", "s"),
            n("b", "s"),
            x("a", 0.0, 0, FOREVER, "s"),
            x("b", 1.0, 0, FOREVER, "s"),
            fact::assert("a", "y", json!(2.0), 0, FOREVER, "s", "t"),
            fact::assert("b", "y", json!(2.0), 0, FOREVER, "s", "t"),
        ];
        if pair {
            f.push(fact::rel("r", "T2", "a", "b", 0, "s"));
        } else {
            f.push(fact::rel("rx", "TX", "a", "b", 0, "s"));
            f.push(fact::rel("ry", "TY", "a", "b", 0, "s"));
        }
        wit(&log_of(f))
    };
    assert_eq!(
        two(true),
        two(false),
        "(iii) one relationship with k pairs = k relationships"
    );
    for k in [1usize, 10, 300] {
        let mut f = vec![
            n("a", "s"),
            n("b", "s"),
            x("a", 0.0, 0, FOREVER, "s"),
            x("b", 1.0, 0, FOREVER, "s"),
        ];
        let mut prev = "a".to_string();
        for i in 0..k {
            let m = format!("m{i:04}");
            f.push(n(&m, "s"));
            f.push(e(&format!("rm{i:04}"), &prev, &m, "s"));
            prev = m;
        }
        f.push(e("rmb", &prev, "b", "s"));
        assert_eq!(wit(&log_of(f)), w0, "(iv) path of {k} missing values");
    }
    let mut f = core.clone();
    for i in 0..20 {
        let c = format!("c{i:02}");
        f.extend(vec![
            n(&c, "s"),
            e(&format!("rc{i:02}"), "a", &c, "s"),
            x(&c, 0.0, 0, FOREVER, "s"),
        ]);
    }
    assert_eq!(wit(&log_of(f)), w0, "(v) agreeing votes do not dilute");
    for size in [10usize, 1_000] {
        let eta = 1e-4;
        let mut r = Rng(size as u64);
        let mut f = vec![];
        for i in 0..size {
            let id = format!("z{i:05}");
            f.push(n(&id, "s"));
            f.push(x(&id, 0.5 + eta * (r.f() - 0.5), 0, FOREVER, "s"));
            if i > 0 {
                f.push(e(&format!("rz{i:05}"), &format!("z{:05}", i - 1), &id, "s"));
            }
        }
        let a = audit(
            &as_of(&log_of(f), 0, None, View::Accepted),
            &s,
            &st,
            &Cache::new(),
        )
        .unwrap();
        assert!(a.blocks.values().all(|(w, _, _)| *w <= eta));
        assert_eq!(
            a.verdict, "coherent",
            "coherent is reachable at scale {size}"
        );
    }
}
#[test]
fn law_cr1_planted_contradiction_is_located() {
    let (l0, s, st) = loan_coherent();
    let snap = as_of(&l0, 0, None, View::Accepted);
    let a0 = audit(&snap, &s, &st, &Cache::new()).unwrap();
    assert!(a0.conflicts.is_empty(), "the corrected fixture is coherent");
    let cs = compile(&snap.graph, &s).unwrap();
    let cands: Vec<&CoordNode> = cs
        .nodes
        .iter()
        .filter(|c| c.value.is_some() && c.raw.as_ref().is_some_and(|v| v.is_number()))
        .filter(|c| {
            let k = &a0.coord_block[&c.id].0;
            a0.coord_block
                .values()
                .filter(|(b, rec)| b == k && *rec)
                .count()
                >= 2
        })
        .collect();
    assert!(cands.len() >= 5);
    for seed in 0..50u64 {
        let mut r = Rng(seed + 1);
        let c = cands[r.below(cands.len())];
        let enc = sheaf_graph::compile::stalk(&s, &snap.graph.node(&c.node).unwrap().labels)
            .unwrap()[c.coord.as_str()]
        .encode
        .clone();
        let v = c.value.unwrap();
        let shifted = if v < 0.5 { v + 0.3 } else { v - 0.3 };
        let raw = sheaf_graph::schema::decode(&enc, shifted);
        let facts: Vec<Fact> = l0
            .facts()
            .iter()
            .map(|f| {
                if f.subject == c.node && f.attr == c.prop {
                    Fact {
                        value: raw.clone(),
                        tx: None,
                        quarantined: false,
                        ..f.clone()
                    }
                } else {
                    Fact {
                        tx: None,
                        quarantined: false,
                        ..f.clone()
                    }
                }
            })
            .collect();
        let a = audit(
            &as_of(&log_of(facts), 0, None, View::Accepted),
            &s,
            &st,
            &Cache::new(),
        )
        .unwrap();
        assert_eq!(a.conflicts.len(), 1, "seed {seed}: exactly one block");
        let w = a.conflicts[0].witness.clone().unwrap();
        assert!(
            w.0 == c.id || w.1 == c.id,
            "seed {seed}: witness {w:?} names {}",
            c.id
        );
        let blk = &a.conflicts[0].block;
        assert!(
            a.conflicts[0]
                .recorded
                .iter()
                .all(|(id, _)| &a.coord_block[id].0 == blk),
            "no fact of another block"
        );
    }
}
#[test]
fn law_flag_loc_flags_are_evidence_only() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let tau = s.policy.tau;
    let st2 = json!({"format":"sheaf-schema/v1","labels":{"N":{"x":{"prop":"x"},"y":{"prop":"y"}}},"relations":{"T2":{"from":"N","to":"N","agree":[{"u":"x","v":"x"},{"u":"y","v":"y"}]}}}).to_string();
    let s2 = sheaf_graph::schema::load(&st2).unwrap();
    let d = 0.8 * tau.sqrt(); // each row just under σ; two rows would flag if squared residuals were summed against τ·2… they are not summed
    let l = log_of(vec![
        n("a", "s"),
        n("b", "s"),
        fact::rel("r", "T2", "a", "b", 0, "s"),
        x("a", 0.0, 0, FOREVER, "s"),
        x("b", d, 0, FOREVER, "s"),
        fact::assert("a", "y", json!(0.0), 0, FOREVER, "s", "t"),
        fact::assert("b", "y", json!(d), 0, FOREVER, "s", "t"),
    ]);
    let a = audit(
        &as_of(&l, 0, None, View::Accepted),
        &s2,
        &st2,
        &Cache::new(),
    )
    .unwrap();
    assert!(a.flags.is_empty(), "k pairs flag no sooner than one");
    let l = gen_log(51, &mixed_sizes(51, 40, 2, 30), 0.3, 0.003, &[1, 2]);
    let snap = as_of(&l, 0, None, View::Accepted);
    let a = audit(&snap, &s, &st, &Cache::new()).unwrap();
    let cs = compile(&snap.graph, &s).unwrap();
    assert!(!a.flags.is_empty());
    let fills: BTreeSet<&str> = a.fills.iter().map(|f| f.coord.as_str()).collect();
    for f in &a.flags {
        let rows: Vec<&Row> = cs.rows.iter().filter(|r| r.rel == f.rel).collect();
        assert!(f.max_row_discord > tau);
        assert_eq!(
            f.inferred,
            rows.iter()
                .any(|r| fills.contains(cs.nodes[r.u].id.as_str())
                    || fills.contains(cs.nodes[r.v].id.as_str()))
        );
    }
    // no verdict reads a flag: the verdict and the conflict set are a function of block ω alone
    let conflicts_from_blocks: BTreeSet<&String> = a
        .blocks
        .iter()
        .filter(|(_, (w, _, _))| w * w > tau)
        .map(|(k, _)| k)
        .collect();
    assert_eq!(
        conflicts_from_blocks,
        a.conflicts.iter().map(|c| &c.block).collect()
    );
    assert_eq!(
        a.verdict,
        if conflicts_from_blocks.is_empty() {
            "coherent"
        } else {
            "conflicts"
        }
    );
    let rc = recall(
        &l,
        &s,
        &st,
        "b0005n0000",
        "x",
        0,
        None,
        &Default::default(),
        &Cache::new(),
    )
    .unwrap();
    assert!(["clean", "flagged"].contains(&rc.tag));
    assert!(!rc.reason.contains("flag "), "no tag reads a flag");
}
#[test]
fn law_fill_band_fills_stay_in_boundary_band() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let sig = s.policy.tau.sqrt();
    let n: usize = (0..256u64)
        .into_par_iter()
        .map(|k| {
            let mut r = Rng(0xf111 + k);
            let m = 4 + r.below(30);
            let mut f = vec![];
            for i in 0..m {
                f.push(n(&format!("v{i:03}"), "s"));
            }
            for i in 1..m {
                f.push(e(
                    &format!("t{i:03}"),
                    &format!("v{:03}", r.below(i)),
                    &format!("v{i:03}"),
                    "s",
                ));
            }
            for j in 0..(m / 2) {
                let (a, b) = (r.below(m), r.below(m));
                f.push(e(
                    &format!("c{j:03}"),
                    &format!("v{a:03}"),
                    &format!("v{b:03}"),
                    "s",
                ));
                f.push(e(
                    &format!("d{j:03}"),
                    &format!("v{a:03}"),
                    &format!("v{b:03}"),
                    "s",
                ));
            }
            let spread = if k % 2 == 0 { 1.0 } else { 1e-4 };
            for i in 0..m {
                if i == 0 || r.f() < 0.4 {
                    f.push(x(&format!("v{i:03}"), spread * r.f(), 0, FOREVER, "s"));
                }
            }
            let l = log_of(f);
            let snap = as_of(&l, 0, None, View::Accepted);
            let a = audit(&snap, &s, &st, &Cache::new()).unwrap();
            let rec: Vec<f64> = snap
                .graph
                .nodes
                .iter()
                .filter_map(|n| n.props.get("x").and_then(|v| v.as_f64()))
                .collect();
            let (lo, hi) = (
                rec.iter().cloned().fold(f64::INFINITY, f64::min),
                rec.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
            );
            for fl in a.fills.iter().filter(|f| f.grounded) {
                assert!(
                    fl.value >= lo - 1e-9 && fl.value <= hi + 1e-9,
                    "fill {} outside [{lo}, {hi}]",
                    fl.value
                );
                if a.conflicts.is_empty() {
                    assert!(rec
                        .iter()
                        .all(|v| (fl.value - v).abs() <= 2.0 * sig + 1e-12));
                }
            }
            1
        })
        .sum();
    assert_eq!(n, 256);
}
#[test]
fn law_fill_rec_contested_gets_recommendation_not_value() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let l = log_of(vec![
        n("a", "s"),
        n("m", "s"),
        n("b", "s"),
        e("r1", "a", "m", "s"),
        e("r2", "m", "b", "s"),
        x("a", 0.4, 0, FOREVER, "s"),
        x("b", 0.4, 0, FOREVER, "s"),
        x("m", 0.9, 0, FOREVER, "p"),
        x("m", 0.41, 0, FOREVER, "q"),
        x("m", 0.1, 0, FOREVER, "z"),
    ]);
    let snap = as_of(&l, 0, None, View::Accepted);
    let a = audit(&snap, &s, &st, &Cache::new()).unwrap();
    assert!(
        !snap.graph.node("m").unwrap().props.contains_key("x"),
        "the contested value is absent"
    );
    let rc = &a.recommendations[0];
    assert_eq!((rc.subject.as_str(), rc.attr.as_str()), ("m", "x"));
    assert!((rc.structure_favours.as_f64().unwrap() - 0.4).abs() < 1e-9);
    assert_eq!(rc.nearest_claim.as_ref().unwrap().agent, "q");
    assert_eq!(rc.claims.len(), 3);
    assert!(rc.note.contains("recommendation"));
    assert!(
        a.conflicts.is_empty(),
        "the contest is not averaged into a conflict"
    );
    // ties: smallest fact id
    let l = log_of(vec![
        n("a", "s"),
        n("m", "s"),
        n("b", "s"),
        e("r1", "a", "m", "s"),
        e("r2", "m", "b", "s"),
        x("a", 0.5, 0, FOREVER, "s"),
        x("b", 0.5, 0, FOREVER, "s"),
        x("m", 0.75, 0, FOREVER, "p"),
        x("m", 0.25, 0, FOREVER, "q"),
    ]);
    let a = audit(&as_of(&l, 0, None, View::Accepted), &s, &st, &Cache::new()).unwrap();
    let ids: Vec<&String> = a.recommendations[0]
        .claims
        .iter()
        .map(|c| &c.fact)
        .collect();
    assert_eq!(
        &a.recommendations[0].nearest_claim.as_ref().unwrap().fact,
        *ids.iter().min().unwrap()
    );
    // the recommendation changes nothing: removing it leaves verdict, graph and tags as they were
    assert_eq!(a.verdict, "contested");
    let rcl = recall(
        &l,
        &s,
        &st,
        "m",
        "x",
        0,
        None,
        &Default::default(),
        &Cache::new(),
    )
    .unwrap();
    assert_eq!(rcl.tag, "contested");
    assert_eq!(rcl.value, serde_json::Value::Null);
}
#[test]
fn law_if_asof_eng_contested_value_never_enters_a_boundary() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let mut l = log_of(vec![
        n("a", "s"),
        n("m", "s"),
        n("b", "s"),
        e("r1", "a", "m", "s"),
        e("r2", "m", "b", "s"),
        x("a", 0.4, 0, FOREVER, "s"),
        x("b", 0.4, 0, FOREVER, "s"),
        x("m", 0.9, 0, FOREVER, "p"),
        x("m", 0.1, 0, FOREVER, "q"),
    ]);
    l.append(vec![x("b", 50.0, 0, FOREVER, "z")], 300, true)
        .unwrap();
    let snap = as_of(&l, 0, None, View::Accepted);
    let cs = compile(&snap.graph, &s).unwrap();
    assert!(
        cs.nodes
            .iter()
            .find(|c| c.id == "m.x")
            .unwrap()
            .value
            .is_none(),
        "contested ⇒ missing coordinate"
    );
    assert_eq!(
        cs.nodes.iter().find(|c| c.id == "b.x").unwrap().value,
        Some(0.4),
        "a quarantined claim is not a boundary value"
    );
    let a = audit(&snap, &s, &st, &Cache::new()).unwrap();
    assert!(a.conflicts.is_empty());
    let f = a.fills.iter().find(|f| f.coord == "m.x").unwrap();
    assert!(
        (f.value - 0.4).abs() < 1e-12,
        "neither 0.9 nor 0.1 nor 50 is averaged in"
    );
}
