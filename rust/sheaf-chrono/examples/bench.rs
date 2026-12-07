//! Scaling bench: cold audit, warm incremental audit after a one-fact write, and gate latency, at 1 and 2 threads.
//! `cargo run --release --example bench -- <components> <size> <missing>`; prints one JSON line per measurement.
use serde_json::json;
use sheaf_chrono::{
    audit::audit,
    engine::Cache,
    fact::{self, Log, FOREVER},
    gate::gate,
    view::{as_of, View},
};
use std::time::Instant;
struct Rng(u64);
impl Rng {
    fn u(&mut self) -> u64 {
        let mut s = self.0;
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        self.0 = s;
        s
    }
    fn f(&mut self) -> f64 {
        (self.u() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn below(&mut self, k: usize) -> usize {
        (self.u() % k as u64) as usize
    }
}
fn rss() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find(|l| l.starts_with("VmHWM"))
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|x| x.parse().ok())
        .unwrap_or(0)
}
fn main() {
    let a: Vec<usize> = std::env::args()
        .skip(1)
        .take(2)
        .map(|x| x.parse().unwrap())
        .collect();
    let miss: f64 = std::env::args()
        .nth(3)
        .map(|x| x.parse().unwrap())
        .unwrap_or(0.3);
    let chords = std::env::args().nth(4).as_deref() == Some("cycles"); // cycles send blocks down the CG route
    let (k, m) = (a[0], a[1]);
    let st = json!({"format":"sheaf-schema/v1","labels":{"N":{"x":{"prop":"x"}}},"relations":{"T":{"from":"N","to":"N","agree":[{"u":"x","v":"x"}]}}}).to_string();
    let s = sheaf_graph::schema::load(&st).unwrap();
    let mut r = Rng(42);
    let mut f = vec![];
    for c in 0..k {
        for i in 0..m {
            let id = format!("c{c}v{i}");
            f.push(fact::node(&id, &["N"], 0, "S"));
            if r.f() >= miss {
                f.push(fact::assert(
                    &id,
                    "x",
                    json!((r.f() * 10.0).round()),
                    0,
                    FOREVER,
                    "S",
                    "b",
                ));
            }
        }
        for i in 1..m {
            let j = r.below(i);
            f.push(fact::rel(
                &format!("c{c}e{i}"),
                "T",
                &format!("c{c}v{j}"),
                &format!("c{c}v{i}"),
                0,
                "S",
            ));
        }
        if chords {
            for i in (7..m).step_by(7) {
                f.push(fact::rel(
                    &format!("c{c}k{i}"),
                    "T",
                    &format!("c{c}v{}", i - 7),
                    &format!("c{c}v{i}"),
                    0,
                    "S",
                ));
            }
        }
    }
    let mut log = Log::new();
    log.append(f, 1, false).unwrap();
    for threads in [1usize, 2] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        pool.install(|| {
            let cache = Cache::new();
            let t = Instant::now(); let snap = as_of(&log, 0, log.head(), View::Accepted); let t_view = t.elapsed().as_secs_f64() * 1e3;
            let t = Instant::now(); let cold = audit(&snap, &s, &st, &cache).unwrap(); let t_cold = t.elapsed().as_secs_f64() * 1e3;
            let mut l2 = log.clone(); l2.append(vec![fact::assert("c0v1", "x", json!(77.0), 0, FOREVER, "S", "w")], 2, false).unwrap();
            let snap2 = as_of(&l2, 0, l2.head(), View::Accepted);
            let t = Instant::now(); let warm = audit(&snap2, &s, &st, &cache).unwrap(); let t_warm = t.elapsed().as_secs_f64() * 1e3;
            let t = Instant::now(); let g = gate(&log, &[fact::assert("c1v1", "x", json!(3.0), 0, FOREVER, "S", "w")], &s, &st, &cache, 3).unwrap(); let t_gate = t.elapsed().as_secs_f64() * 1e3;
            let t = Instant::now(); let rc = sheaf_chrono::recall::recall(&l2, &s, &st, "c0v1", "x", 0, None, &Default::default(), &cache).unwrap(); let t_recall = t.elapsed().as_secs_f64() * 1e3; let _ = rc;
            println!("{}", json!({"recall_ms": (t_recall * 10.0).round() / 10.0, "cycles": chords, "components": k, "size": m, "coords": cold.work.coords, "missing": miss, "threads": threads,
                "as_of_ms": (t_view*10.0).round()/10.0, "audit_cold_ms": (t_cold*10.0).round()/10.0, "audit_warm_ms": (t_warm*10.0).round()/10.0,
                "warm_solved": warm.work.solved, "warm_hits": warm.work.cache_hits, "gate_ms": (t_gate*10.0).round()/10.0, "gate_verdict": g.verdict,
                "gate_solved": g.work.solved, "cg_iters_cold": cold.work.cg_iterations, "peak_rss_mb": rss() / 1024}));
        });
    }
}
