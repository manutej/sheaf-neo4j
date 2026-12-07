# sheaf-chrono: advice for "real product engineering level"

Basis: read src/{fact,gate,main,lib}.rs in full or near-full, signatures of the rest, SPEC hole list, REVIEW-v2 headings and builder response. Ran `cargo clippy --release --all-targets` (about 25 warnings, no errors). Did not run the test suite.

## 1. Verdict

The mathematics and the law coverage are ahead of the engineering shell. Today this is a verified library kernel plus a demo CLI, not a product. Concretely:

- **Durability: absent.** `main.rs::save_log` rewrites the whole JSONL (`write` to `.tmp`, `rename`) on every commit with no `fsync` of the file or directory, so a power loss can lose an acknowledged commit, and commit cost is O(log). The lock is a `create_new` file that a crashed writer leaves behind ("remove it by hand").
- **API surface: unsealed (HOLE-API).** `Log::append(batch, wall, quarantined)` is public, so any caller bypasses the gate or forges the quarantine flag. `Certificate` has all-public fields and `gate::commit` trusts whatever it is handed; it never compares `cert.schema_sha256` with a schema. Callers thread `(log, schema, schema_text, cache, wall)` through every call (`recall` takes 9 arguments); there is no owning type.
- **Errors: stringly.** `Result<_, Vec<String>>` and `Result<_, String>` everywhere; exit codes are chosen in `main.rs` by call site, and "Stale" is detectable only by substring. 13 `unwrap/expect` in library code (e.g. `Fact::stamp()` panics on an unstamped fact, `Cache` mutex unwraps).
- **Observability: one struct.** `engine::Work` is the only telemetry and it is `#[serde(skip)]` on the certificate. No logging, no timing, no decision ledger (HOLE-LEDGER: an ADMIT leaves no record).
- **Packaging/CI: none.** No `.github/`, no `rust-toolchain.toml`, no crate README, `publish = false`. The dev-dependency `sheaf-cli` points at `../../../sheaf-core`, outside the repo, so a clean clone cannot even resolve the manifest. Clippy is not clean; the code is not rustfmt-formatted (103 lines over 160 columns).
- **Performance: bookkeeping-bound.** Every CLI call re-reads the full log and `Log::from_facts` re-hashes every fact; every gate compiles the whole region twice per cell (HOLE-COMPILE); giant block is single-core (HOLE-GIANT). The cache dies with the process.
- **Security/authz: declared holes.** Principal is an argument (HOLE-AUTHN); plaintext content ids block erasure (HOLE-ERASE).
- **Ops: none.** No service surface, config, versioned on-disk format header, migration, backup or compaction story.

## 2. Do now (35 min, in this order; cut from the bottom)

**1. `Store` facade + durable append-only log (new `src/store.rs`, edit `lib.rs`, `main.rs`) — 13 min.** Highest leverage: fixes durability, the lock, and the arg-threading at once.
- `pub struct Store { path: PathBuf, log: Log, schema: Schema, schema_text: String, schema_sha: String, cache: Cache }`
- `Store::open(log_path, schema_path) -> Result<Store, Error>`, `Store::create(...)`, `audit(&self, v, view)`, `recall(&self, subject, attr, v, &Trust)`, `gate(&self, delta: &[Fact], wall) -> Result<Certificate, Error>`, `commit(&mut self, delta: Vec<Fact>, wall) -> Result<(Certificate, Vec<String>), Error>` (lock, re-read tail, gate, `gate::commit`, append, fsync, unlock), `import(&mut self, facts, wall)` allowed only on an empty log.
- On-disk rule: a commit appends its fact lines then one marker line `{"commit":{"n":N,"head":<Stamp>,"digest":<Log::digest(head)>}}` in a single `write_all`, then `File::sync_data`; on file creation also fsync the parent directory. Open the file with `OpenOptions::append(true)`; never rewrite.
- Recovery rule (state it in the README): on open, everything after the last valid marker is an uncommitted tail and is truncated (`set_len`) and reported; an unparsable line or digest mismatch before the last marker is corruption and a hard error (exit 3), never repaired. A legacy file with no marker is accepted whole iff every line parses and it ends in a newline; the first commit writes a marker.
- Lock: replace `create_new` with an OS advisory lock on `<log>.lock` (`std::fs::File::try_lock`, stable since Rust 1.89 as far as I recall; verify, and bump `rust-version` from 1.85.1; fallback: keep `create_new` but write the pid and say so in the error). An OS lock is released when a crashed writer dies.
- `main.rs`: delete `load_log`/`save_log`/the inline lock; every subcommand goes through `Store`. `import` keeps its `--out`.
- Accept: new `tests/store.rs` with (a) commit, reopen, `Log` equal; (b) append garbage half-line after the last marker, reopen succeeds, tail gone, digest unchanged; (c) flip a byte before the last marker, open returns `Error::CorruptLog`; (d) file length after second commit is first length plus delta (no rewrite); (e) second `Store::commit` while the lock is held returns `Error::Locked`.

**2. Seal HOLE-API (`fact.rs`, `gate.rs`, `Cargo.toml`) — 7 min.**
- Certificate: add a private field `#[serde(skip)] seal: String` set at the end of `gate::gate` to `sha256_hex(body())`; first line of `gate::commit` rejects when `cert.seal != sha256_hex(cert.body())`. A private field makes struct-literal construction outside the crate impossible, and any mutation of the public fields (`cert.verdict = Admit`) invalidates the seal. `Certificate` is `Serialize` only; keep it that way (never add `Deserialize`). No existing test constructs or mutates a certificate, so nothing breaks.
- Schema binding: `Store::commit` checks `cert.schema_sha256 == self.schema_sha`; add `gate::commit_bound(log, delta, cert, schema_text, wall)` that does the same check and have `commit` document that it is the unbound form.
- Quarantine append: rename the body of `Log::append` to `pub(crate) fn append_raw(&mut self, batch, wall, quarantined)`; keep `pub fn append` with the current signature only under `#[cfg(feature = "unsealed")]`. Add `[features] unsealed = []` and the self dev-dependency `sheaf-chrono = { path = ".", features = ["unsealed"] }` so the 39 existing test call sites (2 of them pass `true`: spec_engine.rs:435, spec_time.rs:226) compile unchanged. Fallback if cargo objects: `required-features = ["unsealed"]` on the test targets and `cargo test --features unsealed`. `gate::commit` and `Store::import` call `append_raw`.
- Accept: a `compile_fail` doctest in `gate.rs` building `Certificate { .. }` literally; a test that mutates `verdict` on a gated certificate and gets a commit error; a test that commits under a different schema text and is refused; `cargo build` (no features) exposes no public `append`. Then move HOLE-API in `spec.json`/`SPEC.md` from hole to a law (e.g. API-SEAL) naming those tests, and re-run `spec-check` (hole count 19 to 18).

**3. Typed error at the boundary (new `src/error.rs`) — 5 min.**
- `pub enum Error { Io(std::io::Error), Locked(PathBuf), CorruptLog { line: usize, reason: String }, InvalidInput(Vec<String>), Schema(Vec<String>), MixedPrincipals(Vec<String>), DeltaMismatch, Stale(String), SchemaMismatch { expected: String, got: String }, ForgedCertificate }` with `Display`, `std::error::Error`, `From<std::io::Error>`, and `pub fn exit_code(&self) -> i32` (3 invalid/corrupt, 2 stale/locked, matching today's CLI contract).
- Scope discipline: only `Store` and `main.rs` use it this session. Leave the inner `Vec<String>` signatures of `gate::gate`, `audit::audit`, `recall::recall`, `Log::stage` alone (the 82 tests assert on them); make `gate::commit` return a small `CommitError` enum whose `Display` reproduces today's exact strings only if a grep shows tests use `.unwrap_err()` as `String` in a way `to_string()` cannot satisfy; otherwise defer.
- Accept: `main.rs` has one `match err.exit_code()`; no `die(2|3, ..)` chosen ad hoc in the commit path.

**4. Clippy clean + CI (`.github/workflows/sheaf-chrono.yml` at repo root, `rust/sheaf-chrono/rust-toolchain.toml`) — 5 min.**
- About 25 warnings, mostly machine-fixable (`map_or` x7, redundant closure, `get().is_none()`); `cargo clippy --fix --all-targets --allow-dirty`, then hand-fix the rest; the 9-argument `recall::recall` gets `#[allow(clippy::too_many_arguments)]` with a comment pointing at `Store::recall`.
- Blocker to resolve first: the `sheaf-cli` dev-dependency lives outside the repo, so CI must check out sheaf-core as a sibling at the same relative path (second `actions/checkout` with `path:`), if it is a repo the workflow can read. If it is not, CI can only run where that tree exists; say so in the README rather than shipping a red workflow.
- Jobs: `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release`, `sheaf-chrono spec-check ../../neo4j/v2/spec.json <ledger> tests <sheaf-core>`.
- rustfmt: do NOT gate on `cargo fmt --check` this session. The crate is written in a dense one-line style; formatting rewrites every file and buries the real diff. If wanted, do it as one final commit containing nothing else.
- Accept: clippy exits 0 with `-D warnings`; workflow file parses (`actionlint` if available).

**5. Crate README (`rust/sheaf-chrono/README.md`) — 4 min.** Quickstart (import, commit, audit, recall with real output and exit codes), the five-line `Store` example, a Guarantees table (append-only, content ids, CAS, quarantine never silently released, certificate unforgeable through the API, crash-recovery rule) and a Non-guarantees table copied honestly from the holes (HOLE-AUTHN, HOLE-RESOLVE, HOLE-ERASE, HOLE-COMPILE, HOLE-GIANT, HOLE-FLOAT), plus the on-disk format and build line with `CARGO_TARGET_DIR`. Accept: the quickstart commands run verbatim against a fixture.

**6. Only if time remains: decision ledger (HOLE-LEDGER) — 3 min.** `Store::commit` appends `Certificate::body()` plus outcome (`committed | stale | refused`) as one line to `<log>.ledger.jsonl`, fsynced after the log. Accept: an ADMIT, a QUARANTINE and a stale commit each leave one ledger line.

Final check for the whole batch: `cargo test --release` shows 82 plus the new tests passing; `spec-check` still prints "K1-K9 hold".

## 3. Roadmap (ranked)

1. **Incremental snapshot/compile** (HOLE-COMPILE; ledger SCALE-03): persistent per-subject index and region-local compile so gate bookkeeping follows the write; persist the block cache on disk keyed by the existing content key; snapshot checkpoints so `open` does not re-hash the log.
2. **Service surface: MCP first, HTTP second** over `Store` (single-writer actor, readers on snapshots). This is where agents actually attach; makes item 3 meaningful.
3. **Authn/authz for agents** (HOLE-AUTHN; ADV-17/19): per-agent keys, signed deltas, principal taken from the credential and never from the payload; authority roles to unlock arbitration (HOLE-RESOLVE, RS1) and the echo-freeze of P2-9.
4. **Deep typed errors and panic-free library**: replace inner `Vec<String>` with enums carrying law ids (Q1-Q7), remove the 13 `unwrap/expect`, `#![deny(clippy::unwrap_used)]` in `src/`.
5. **Observability**: `tracing` spans per gate/audit, `Work` exported as metrics (blocks, solved, cache hits, CG iterations, over-budget), ledger queries (completes HOLE-LEDGER).
6. **Neo4j CDC connector**: tailing reader that turns change events into single-principal deltas with idempotent re-send (TIME-04 is already law-covered; this is plumbing plus HOLE-REASSERT nonce).
7. **Erasure and payload encryption** (HOLE-ERASE): must land before real personal data is stored; crypto-shredding per subject.
8. **Giant-block parallelism** (HOLE-GIANT; SCALE-05/13): interior blocks, separators, Schur gluing.
9. **Numerics** (HOLE-FLOAT, HOLE-FRAGILE, HOLE-TOL): two-sided residual certificates, three-valued uniqueness, per-coordinate tolerance.
10. **Format and release hygiene**: versioned file header and migration tool, compaction/archival, fuzzing of the log parser, `cargo deny`, benchmarks in CI (HOLE-BENCH), Bend/Haskell cross-checks actually executed (HOLE-BH).

## Caveats
- `File::try_lock` stabilization version is from memory; verify before bumping `rust-version`.
- The self dev-dependency feature trick is a known cargo pattern but I did not test it in this workspace; the `required-features` fallback is given.
- Whether sheaf-core is reachable from GitHub Actions was not checked.
- Environment note said the directory is not a git repo; it is (branch history present, remote origin set).
