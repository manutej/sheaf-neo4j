//! The block engine (SPEC 1.3): the connected component of the coordinate sheaf is the unit of compute, cache,
//! parallel task and (later) shard. Each block is solved sequentially by a scalar fast path — holonomy for H⁰,
//! preconditioned CG for the harmonic fill of its missing values only, per-row discord — and never calls the core's
//! spectral stage (≈95 % of core time, unread by the product; SCALE-02). The core stays the oracle in tests (S1).
//! Laws: LOC a block's result is a function of the block's canonical bytes alone · C-KEY equal keys ⇒ equal results ·
//! P1 parallel == serial (bytes) · P2 incremental == full · DET totals are folded in key order · W1 work counters.
//! Obstruction (Θ3): O = dist²(x_B, res_B H⁰) on the recorded values B of a block — length-free (MATH-01): pins 0
//! and 1 joined through any number of missing values give O = 1/2, not Δ²/(n+1).
use rayon::prelude::*;
use serde::Serialize;
use sheaf_graph::compile::{CoordNode, CoordSheaf, Row};
use std::collections::BTreeMap;
use std::sync::Mutex;

pub const ENGINE_VERSION: &str = "sheaf-chrono-engine/1";

/// A block: one connected component, in canonical local order (nodes sorted by id, rows by label).
#[derive(Debug, Clone)]
pub struct Block {
    pub nodes: Vec<CoordNode>,
    pub rows: Vec<Row>,
    pub global_nodes: Vec<usize>,
    pub global_rows: Vec<usize>,
    pub key: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlockResult {
    pub key: String,
    /// filled x in local order (recorded values unchanged)
    pub x: Vec<f64>,
    pub row_discord: Vec<f64>,
    pub h0: usize,
    pub h1: usize,
    /// min ‖δx‖² over fills with recorded values fixed
    pub energy: f64,
    /// dist²(x_B, res_B H⁰): length-free obstruction of the recorded values
    pub obstruction: f64,
    /// intensive obstruction ω = dist_∞(x_B, res_B H⁰): the largest transported half-disagreement (OBS-PAIR)
    pub omega: f64,
    /// the two recorded coordinates attaining ω (ties: smallest ids); one id twice for a holonomy finding
    pub witness: Option<(String, String)>,
    /// "disagreement" (trivial holonomy) or "holonomy" (non-trivial: no non-zero section exists, MATH-24)
    pub kind: &'static str,
    /// "ok" or "over-budget" (CG cap reached: the fill is not published, P3)
    pub status: &'static str,
    pub recorded: usize,
    pub missing: usize,
    /// every missing value is the unique minimiser (block has a recorded value, or no free section)
    pub unique: bool,
    pub free_section: bool,
    pub converged: bool,
    pub iterations: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Work {
    pub blocks: usize,
    pub solved: usize,
    pub cache_hits: usize,
    pub cg_iterations: usize,
    pub coords: usize,
    pub rows: usize,
    pub over_budget: usize,
}

/// Content-addressed result store (C-KEY). Shared across threads; the gate and as-of sweeps reuse it.
#[derive(Default)]
pub struct Cache {
    map: Mutex<BTreeMap<String, BlockResult>>,
    cap: Option<usize>,
}
impl Cache {
    pub fn new() -> Cache {
        Cache::default()
    }
    /// A cache whose solves use a fixed CG cap (P3 tests); a cache is one engine configuration.
    pub fn with_cap(cap: usize) -> Cache {
        Cache {
            map: Mutex::default(),
            cap: Some(cap),
        }
    }
    pub fn len(&self) -> usize {
        self.map.lock().unwrap().len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn get(&self, k: &str) -> Option<BlockResult> {
        self.map.lock().unwrap().get(k).cloned()
    }
    fn put(&self, r: BlockResult) {
        self.map.lock().unwrap().insert(r.key.clone(), r);
    }
}

/// Canonical bytes of a block: everything its result depends on, nothing it does not (LOC).
fn canonical(nodes: &[CoordNode], rows: &[Row], salt: &str) -> String {
    // every field is length-prefixed and every section counted, so no choice of ids can make two blocks share bytes
    let mut s = String::with_capacity(64 * (nodes.len() + rows.len()));
    let field = |s: &mut String, x: &str| {
        s.push_str(&x.len().to_string());
        s.push(':');
        s.push_str(x);
    };
    field(&mut s, ENGINE_VERSION);
    field(&mut s, salt);
    s.push_str(&format!("N{}:", nodes.len()));
    for n in nodes {
        field(&mut s, &n.id);
        match n.value {
            Some(v) => s.push_str(&format!("{:016x};", v.to_bits())),
            None => s.push_str("-;"),
        }
    }
    s.push_str(&format!("R{}:", rows.len()));
    for r in rows {
        field(&mut s, &r.label);
        s.push_str(&format!(
            "{}:{}:{:016x}:{:016x};",
            r.u,
            r.v,
            r.gu.to_bits(),
            r.gv.to_bits()
        ));
    }
    s
}

/// Split a coordinate sheaf into its blocks (connected components), each in canonical local order, keyed.
/// `salt` binds keys to the schema and policy digests.
pub fn blocks(cs: &CoordSheaf, salt: &str) -> Vec<Block> {
    let comp = cs.components();
    let mut groups: BTreeMap<usize, (Vec<usize>, Vec<usize>)> = BTreeMap::new();
    for (i, &c) in comp.iter().enumerate() {
        groups.entry(c).or_default().0.push(i);
    }
    for (j, r) in cs.rows.iter().enumerate() {
        groups.entry(comp[r.u]).or_default().1.push(j);
    }
    let mut out: Vec<Block> = groups
        .into_values()
        .collect::<Vec<_>>()
        .into_par_iter()
        .map(|(mut ns, mut rs)| {
            ns.sort_by(|&a, &b| cs.nodes[a].id.cmp(&cs.nodes[b].id));
            rs.sort_by(|&a, &b| cs.rows[a].label.cmp(&cs.rows[b].label));
            let local: BTreeMap<usize, usize> =
                ns.iter().enumerate().map(|(k, &i)| (i, k)).collect();
            let nodes: Vec<CoordNode> = ns.iter().map(|&i| cs.nodes[i].clone()).collect();
            let rows: Vec<Row> = rs
                .iter()
                .map(|&j| {
                    let mut r = cs.rows[j].clone();
                    r.u = local[&r.u];
                    r.v = local[&r.v];
                    r
                })
                .collect();
            let key = sheaf_graph::sha256_hex(canonical(&nodes, &rows, salt).as_bytes());
            Block {
                nodes,
                rows,
                global_nodes: ns,
                global_rows: rs,
                key,
            }
        })
        .collect();
    out.sort_by(|a, b| a.key.cmp(&b.key));
    out
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// The free section φ of a block (x_root = 1 propagated along the rows) if its holonomy is trivial, in log-magnitude
/// and sign so long chains neither overflow nor underflow. None ⇒ H⁰ = 0.
pub fn free_section(nodes: usize, rows: &[Row]) -> Option<Vec<(f64, bool)>> {
    if nodes == 0 {
        return None;
    }
    let mut val: Vec<Option<(f64, bool)>> = vec![None; nodes];
    val[0] = Some((0.0, false));
    let mut adj: Vec<Vec<usize>> = vec![vec![]; nodes];
    for (k, r) in rows.iter().enumerate() {
        adj[r.u].push(k);
        adj[r.v].push(k);
    }
    let lg = |g: f64| (g.abs().ln(), g < 0.0);
    let mut stack = vec![0usize];
    while let Some(i) = stack.pop() {
        for &k in &adj[i] {
            let r = &rows[k];
            let (gu, gv) = (lg(r.gu), lg(r.gv));
            match (val[r.u], val[r.v]) {
                (Some((a, sa)), None) => {
                    val[r.v] = Some((gu.0 + a - gv.0, gu.1 ^ sa ^ gv.1));
                    stack.push(r.v);
                }
                (None, Some((b, sb))) => {
                    val[r.u] = Some((gv.0 + b - gu.0, gv.1 ^ sb ^ gu.1));
                    stack.push(r.u);
                }
                _ => {}
            }
        }
    }
    let ok = rows.iter().all(|r| {
        let ((a, sa), (b, sb)) = (val[r.u].unwrap(), val[r.v].unwrap());
        let (gu, gv) = (lg(r.gu), lg(r.gv));
        ((gv.0 + b) - (gu.0 + a)).abs() <= 1e-9 * (1.0 + (gv.0 + b).abs())
            && (gv.1 ^ sb) == (gu.1 ^ sa)
    });
    if ok {
        Some(val.into_iter().map(|v| v.unwrap()).collect())
    } else {
        None
    }
}

/// Solve one block sequentially (D1: every number that reaches a report is computed inside one block, in one order).
pub fn solve(b: &Block) -> BlockResult {
    solve_capped(b, 20 * b.nodes.len() + 200)
}

/// Exact fill on a tree block (rows = coordinates − 1, connected, ≥ 1 recorded value): leaf elimination, O(n). Each
/// free coordinate's optimum is affine in its parent's value; the subtree energy is quadratic in the parent's value.
fn tree_fill(b: &Block, x: &mut [f64], pinned: &[bool]) -> bool {
    let n = b.nodes.len();
    if b.rows.len() + 1 != n {
        return false;
    }
    let root = match (0..n).find(|&i| pinned[i]) {
        Some(r) => r,
        None => return false,
    };
    let mut adj: Vec<Vec<usize>> = vec![vec![]; n];
    for (k, r) in b.rows.iter().enumerate() {
        if r.u == r.v {
            return false;
        }
        adj[r.u].push(k);
        adj[r.v].push(k);
    }
    let (mut parent, mut prow) = (vec![usize::MAX; n], vec![usize::MAX; n]);
    let mut order = Vec::with_capacity(n);
    let mut seen = vec![false; n];
    let mut stack = vec![root];
    seen[root] = true;
    while let Some(u) = stack.pop() {
        order.push(u);
        for &k in &adj[u] {
            let r = &b.rows[k];
            let w = if r.u == u { r.v } else { r.u };
            if !seen[w] {
                seen[w] = true;
                parent[w] = u;
                prow[w] = k;
                stack.push(w);
            }
        }
    }
    if order.len() != n {
        return false;
    }
    // q[u] = (A, B): subtree energy below u, as A·x_u² + B·x_u (+ const), for free and pinned u alike
    let (mut qa, mut qb) = (vec![0.0f64; n], vec![0.0f64; n]);
    let (mut al, mut be) = (vec![0.0f64; n], vec![0.0f64; n]);
    for &c in order.iter().rev() {
        if c == root {
            continue;
        }
        let u = parent[c];
        let r = &b.rows[prow[c]];
        // edge term (g_c·x_c − g_u·x_u)² with the row's orientation
        let (gc, gu) = if r.u == c {
            (-r.gu, -r.gv)
        } else {
            (r.gv, r.gu)
        }; // δ = gv·x_v − gu·x_u; write as gc·x_c − gu·x_u (up to sign)
        if pinned[c] {
            let xc = x[c];
            qa[u] += gu * gu;
            qb[u] += -2.0 * gc * xc * gu;
        } else {
            // minimise A x² + B x + (gc x − gu y)² over x: x = (2 gc gu y − B) / (2A + 2 gc²)
            let den = 2.0 * qa[c] + 2.0 * gc * gc;
            if den <= 0.0 {
                return false;
            }
            al[c] = -qb[c] / den;
            be[c] = 2.0 * gc * gu / den;
            // substitute back: value as quadratic in y
            let (a1, b1) = (al[c], be[c]);
            let ka = qa[c] * b1 * b1 + (gc * b1 - gu) * (gc * b1 - gu);
            let kb = 2.0 * qa[c] * a1 * b1 + qb[c] * b1 + 2.0 * (gc * b1 - gu) * gc * a1;
            qa[u] += ka;
            qb[u] += kb;
        }
    }
    for &c in &order {
        if c != root && !pinned[c] {
            x[c] = al[c] + be[c] * x[parent[c]];
        }
    }
    true
}

/// `solve` with an explicit CG cap (P3): a block not converged at the cap is over budget and publishes no fill.
pub fn solve_capped(b: &Block, cap: usize) -> BlockResult {
    let n = b.nodes.len();
    let pinned: Vec<bool> = b.nodes.iter().map(|c| c.value.is_some()).collect();
    let mut x: Vec<f64> = b.nodes.iter().map(|c| c.value.unwrap_or(0.0)).collect();
    let recorded = pinned.iter().filter(|&&p| p).count();
    let missing = n - recorded;
    let phi = free_section(n, &b.rows);
    let (mut converged, mut iters) = (true, 0usize);
    let tree = recorded > 0 && missing > 0 && tree_fill(b, &mut x, &pinned);
    if recorded > 0 && missing > 0 && !tree {
        // CG on L_II x_I = -L_IB x_B (Jacobi-preconditioned), fixed operation order
        let apply = |v: &[f64], y: &mut [f64]| {
            y.iter_mut().for_each(|t| *t = 0.0);
            for r in &b.rows {
                let d = r.gv * v[r.v] - r.gu * v[r.u];
                y[r.v] += r.gv * d;
                y[r.u] -= r.gu * d;
            }
        };
        let mut diag = vec![0.0; n];
        for r in &b.rows {
            diag[r.u] += r.gu * r.gu;
            diag[r.v] += r.gv * r.gv;
        }
        let mut rhs = vec![0.0; n];
        apply(&x, &mut rhs);
        for i in 0..n {
            rhs[i] = if pinned[i] { 0.0 } else { -rhs[i] };
        }
        let bn = dot(&rhs, &rhs).sqrt();
        if bn > 0.0 {
            let mut xi = vec![0.0; n];
            let mut r = rhs.clone();
            let pre = |r: &[f64], z: &mut [f64]| {
                for i in 0..n {
                    z[i] = if pinned[i] || diag[i] == 0.0 {
                        0.0
                    } else {
                        r[i] / diag[i]
                    }
                }
            };
            let mut z = vec![0.0; n];
            pre(&r, &mut z);
            let mut p = z.clone();
            let mut rz = dot(&r, &z);
            let mut ap = vec![0.0; n];
            converged = false;
            while iters < cap {
                if dot(&r, &r).sqrt() <= 1e-14 * bn {
                    converged = true;
                    break;
                }
                apply(&p, &mut ap);
                for i in 0..n {
                    if pinned[i] {
                        ap[i] = 0.0;
                    }
                }
                let pap = dot(&p, &ap);
                #[allow(clippy::neg_cmp_op_on_partial_ord)]
                // NaN-safe on purpose: a NaN curvature stops the solve
                if !(pap > 0.0) {
                    converged = dot(&r, &r).sqrt() <= 1e-10 * bn;
                    break;
                }
                let al = rz / pap;
                for i in 0..n {
                    xi[i] += al * p[i];
                    r[i] -= al * ap[i];
                }
                pre(&r, &mut z);
                let rz2 = dot(&r, &z);
                let be = rz2 / rz;
                rz = rz2;
                for i in 0..n {
                    p[i] = z[i] + be * p[i];
                }
                iters += 1;
            }
            for i in 0..n {
                if !pinned[i] {
                    x[i] = xi[i];
                }
            }
        }
    }
    // over budget: the fill is not published (missing values reported as 0, status says why)
    if !converged {
        for i in 0..n {
            if !pinned[i] {
                x[i] = 0.0;
            }
        }
    }
    // over budget: discord and energy of an unpublished fill are unknown, never reported (P3); ω and O read only the
    // recorded values and stay exact
    let row_discord: Vec<f64> = if converged {
        b.rows
            .iter()
            .map(|r| {
                let d = r.gv * x[r.v] - r.gu * x[r.u];
                d * d
            })
            .collect()
    } else {
        vec![0.0; b.rows.len()]
    };
    let energy = row_discord.iter().sum::<f64>();
    let h0 = usize::from(phi.is_some());
    let h1 = (b.rows.len() + h0).saturating_sub(n);
    // obstruction: dist² of the recorded vector to the restrictions of global sections
    let xb: Vec<f64> = (0..n).filter(|&i| pinned[i]).map(|i| x[i]).collect();
    let obstruction = match &phi {
        None => dot(&xb, &xb),
        Some(ph) => {
            // φ_B in a common scale: subtract the max log-magnitude over B before exponentiating
            let lb: Vec<(f64, bool)> = (0..n).filter(|&i| pinned[i]).map(|i| ph[i]).collect();
            if lb.is_empty() {
                0.0
            } else {
                let m = lb.iter().map(|v| v.0).fold(f64::NEG_INFINITY, f64::max);
                let pb: Vec<f64> = lb
                    .iter()
                    .map(|(l, s)| {
                        let a = (l - m).exp();
                        if *s {
                            -a
                        } else {
                            a
                        }
                    })
                    .collect();
                let (xp, pp) = (dot(&xb, &pb), dot(&pb, &pb));
                (dot(&xb, &xb) - xp * xp / pp).max(0.0)
            }
        }
    };
    let (omega, witness) = omega_of(b, &x, &pinned, phi.as_deref());
    BlockResult {
        key: b.key.clone(),
        x,
        row_discord,
        h0,
        h1,
        energy,
        obstruction,
        omega,
        witness,
        kind: if phi.is_some() {
            "disagreement"
        } else {
            "holonomy"
        },
        status: if converged { "ok" } else { "over-budget" },
        recorded,
        missing,
        unique: missing == 0 || recorded > 0 || phi.is_none(),
        free_section: phi.is_some(),
        converged,
        iterations: iters,
    }
}

/// ω and its witness pair (OBS-PAIR). Trivial holonomy: with φ_B rescaled so max |φ_B| = 1, w = |φ|, r = x/φ,
/// ω = max_{a,b} |r_a − r_b|·w_a·w_b/(w_a + w_b) (= |x_a − ρ x_b|/(1+|ρ|), ρ = φ_a/φ_b, |ρ| ≤ 1), exact over all pairs
/// up to 4,096 recorded values; above that, the minimax over c of max_b |x_b − c φ_b| by ternary search (stated).
/// Non-trivial holonomy: ω = max_b |x_b|.
fn omega_of(
    b: &Block,
    x: &[f64],
    pinned: &[bool],
    phi: Option<&[(f64, bool)]>,
) -> (f64, Option<(String, String)>) {
    let idx: Vec<usize> = (0..x.len()).filter(|&i| pinned[i]).collect();
    let id = |i: usize| b.nodes[i].id.clone();
    match phi {
        None => idx
            .iter()
            .map(|&i| (x[i].abs(), i))
            .max_by(|a, c| a.0.total_cmp(&c.0).then(c.1.cmp(&a.1)))
            .map(|(w, i)| (w, Some((id(i), id(i)))))
            .unwrap_or((0.0, None)),
        Some(ph) => {
            if idx.len() < 2 {
                return (0.0, None);
            }
            let m = idx
                .iter()
                .map(|&i| ph[i].0)
                .fold(f64::NEG_INFINITY, f64::max);
            let f: Vec<f64> = idx
                .iter()
                .map(|&i| {
                    let a = (ph[i].0 - m).exp();
                    if ph[i].1 {
                        -a
                    } else {
                        a
                    }
                })
                .collect();
            if idx.len() <= 4096 {
                let mut best = (0.0f64, None::<(usize, usize)>);
                for p in 0..idx.len() {
                    for q in p + 1..idx.len() {
                        let d = pair_term(x[idx[p]], ph[idx[p]], x[idx[q]], ph[idx[q]]);
                        let pair = {
                            let (a, c) = (id(idx[p]), id(idx[q]));
                            if a <= c {
                                (p, q)
                            } else {
                                (q, p)
                            }
                        };
                        let better = d > best.0
                            || (d > 0.0
                                && d == best.0
                                && best.1.is_some_and(|bp| {
                                    (id(idx[pair.0]), id(idx[pair.1]))
                                        < (id(idx[bp.0]), id(idx[bp.1]))
                                }));
                        if better {
                            best = (d, Some(pair));
                        }
                    }
                }
                (best.0, best.1.map(|(p, q)| (id(idx[p]), id(idx[q]))))
            } else {
                let g = |c: f64| {
                    idx.iter()
                        .enumerate()
                        .map(|(k, &i)| (x[i] - c * f[k]).abs())
                        .fold(0.0, f64::max)
                };
                let (mut lo, mut hi) = (-1e76f64, 1e76f64);
                let r: Vec<f64> = idx
                    .iter()
                    .enumerate()
                    .filter(|(k, _)| f[*k] != 0.0)
                    .map(|(k, &i)| x[i] / f[k])
                    .collect();
                if !r.is_empty() {
                    lo = r.iter().cloned().fold(f64::INFINITY, f64::min);
                    hi = r.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                }
                for _ in 0..400 {
                    let (m1, m2) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
                    if g(m1) <= g(m2) {
                        hi = m2
                    } else {
                        lo = m1
                    }
                }
                let c = (lo + hi) / 2.0;
                let w = g(c);
                let above = idx
                    .iter()
                    .enumerate()
                    .filter(|(k, &i)| x[i] - c * f[*k] >= 0.0)
                    .max_by(|a, d| (x[*a.1] - c * f[a.0]).total_cmp(&(x[*d.1] - c * f[d.0])))
                    .map(|(_, &i)| i);
                let below = idx
                    .iter()
                    .enumerate()
                    .filter(|(k, &i)| x[i] - c * f[*k] < 0.0)
                    .min_by(|a, d| (x[*a.1] - c * f[a.0]).total_cmp(&(x[*d.1] - c * f[d.0])))
                    .map(|(_, &i)| i);
                let pair = match (above, below) {
                    (Some(a), Some(c2)) => {
                        let (p, q) = (id(a), id(c2));
                        Some(if p <= q { (p, q) } else { (q, p) })
                    }
                    _ => None,
                };
                (w, pair)
            }
        }
    }
}

/// The transported half-disagreement of two recorded values, ω_pq = |x_p − ρ_pq x_q| / (1 + |ρ_pq|), computed from the
/// free section in log-magnitude and sign: with |φ_big| ≥ |φ_small|, ρ = |φ_small|/|φ_big| = exp(l_small − l_big) ≤ 1 and
/// ω_pq = |x_small − ±ρ·x_big| / (1 + ρ). ρ may underflow to 0 (then ω_pq = |x_small|); it never overflows (OBS-PAIR).
pub fn pair_term(xp: f64, lp: (f64, bool), xq: f64, lq: (f64, bool)) -> f64 {
    let ((xb, lb), (xs, ls)) = if lp.0 >= lq.0 {
        ((xp, lp), (xq, lq))
    } else {
        ((xq, lq), (xp, lp))
    };
    let rho = (ls.0 - lb.0).exp();
    let sg = if lb.1 != ls.1 { -1.0 } else { 1.0 };
    (xs - sg * rho * xb).abs() / (1.0 + rho)
}

/// ω of a block split by provenance: `group[i]` names the before-block a recorded coordinate was recorded in (None: new
/// evidence). Returns the largest pair term within each group and across groups (a pair with a new value, or joining
/// two groups, is new disagreement). None when the block's holonomy is non-trivial or it has more than 4,096 recorded
/// values (the caller then judges conservatively). Used by the gate (GAMMA-NOCREDIT).
pub fn omega_split(
    b: &Block,
    x: &[f64],
    group: &[Option<usize>],
) -> Option<(BTreeMap<usize, f64>, f64)> {
    let ph = free_section(b.nodes.len(), &b.rows)?;
    let idx: Vec<usize> = (0..b.nodes.len())
        .filter(|&i| b.nodes[i].value.is_some())
        .collect();
    if idx.len() > 4096 {
        return None;
    }
    let (mut within, mut cross): (BTreeMap<usize, f64>, f64) = (BTreeMap::new(), 0.0);
    for &g in group.iter().flatten() {
        within.entry(g).or_insert(0.0);
    }
    for p in 0..idx.len() {
        for q in p + 1..idx.len() {
            let (i, j) = (idx[p], idx[q]);
            let d = pair_term(x[i], ph[i], x[j], ph[j]);
            match (group[i], group[j]) {
                (Some(a), Some(c)) if a == c => {
                    let e = within.entry(a).or_insert(0.0);
                    *e = e.max(d);
                }
                _ => cross = cross.max(d),
            }
        }
    }
    Some((within, cross))
}

/// Run every block, in parallel across blocks (P1), through the cache (P2/C-KEY). Results come back in key order.
pub fn run(blocks: &[Block], cache: &Cache) -> (Vec<BlockResult>, Work) {
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    let (hits, cg) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let res: Vec<BlockResult> = blocks
        .par_iter()
        .map(|b| {
            if let Some(r) = cache.get(&b.key) {
                hits.fetch_add(1, Relaxed);
                return r;
            }
            let r = match cache.cap {
                Some(c) => solve_capped(b, c),
                None => solve(b),
            };
            cg.fetch_add(r.iterations, Relaxed);
            cache.put(r.clone());
            r
        })
        .collect();
    let h = hits.into_inner();
    let work = Work {
        blocks: blocks.len(),
        solved: blocks.len() - h,
        cache_hits: h,
        over_budget: res.iter().filter(|r| r.status != "ok").count(),
        cg_iterations: cg.into_inner(),
        coords: blocks.iter().map(|b| b.nodes.len()).sum(),
        rows: blocks.iter().map(|b| b.rows.len()).sum(),
    };
    (res, work)
}

/// Serial reference (P1's other side).
pub fn run_serial(blocks: &[Block]) -> Vec<BlockResult> {
    blocks.iter().map(solve).collect()
}

/// DET: folded totals, summed in key order.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Totals {
    pub h0: usize,
    pub h1: usize,
    pub energy: f64,
    pub obstruction: f64,
    pub omega_max: f64,
}
pub fn fold(res: &[BlockResult]) -> Totals {
    let mut t = Totals {
        h0: 0,
        h1: 0,
        energy: 0.0,
        obstruction: 0.0,
        omega_max: 0.0,
    };
    for r in res {
        t.h0 += r.h0;
        t.h1 += r.h1;
        t.energy += r.energy;
        t.obstruction += r.obstruction;
        t.omega_max = t.omega_max.max(r.omega);
    }
    t
}
