"""Domain adapters: encode a domain into a frontier-sheaf/v1 spec and decode the report into domain findings.

Every encoder is pure (records in → Spec out) and is mirrored in ../bend/Sheaf.bend, whose laws prove the structural
invariants (endpoints in range, map shapes match stalk dims, no identity/identity pair where the contract forbids it).
experiments/differential.py checks that the Python and Bend encoders emit the same edges.
"""
from __future__ import annotations
from .sheaf_tool import Spec

G = 4.0  # gain for status/assertiveness coordinates (SPEC v1.18 R-DETECT-19)
STATUS = {"verified": 1.0, "partly verified": 0.75, "search-verified": 0.5, "claimed": 0.25, "unverified": 0.0, "not found": -0.25, "refuted": -0.5}

# ---------------------------------------------------------------------------------------------------------------
# 1. Memory integrity: sources / claims / topics.  Stalk per node = (s, a) in R^2: s = status level, a = assertiveness
#    (claims: 1 assertive, 0 hedged; non-claims: 0). Edge stalk R^1.
#    related/same_slug: discord = g^2 (s_u - s_v)^2            Fu = Fv = [[g, 0]]
#    claim_of (source u -> claim v): discord = g^2 (a_claim - s_source)^2   Fu = [[g,0]], Fv = [[0,g]]
#    about (claim/source u -> topic v): discord = g^2 (s_u - s_topic)^2      Fu = Fv = [[g, 0]]
# ---------------------------------------------------------------------------------------------------------------
def memory_spec(nodes: list[dict], edges: list[dict], seed: int = 1) -> Spec:
    """nodes: {"id","kind": source|claim|topic, "status", "assertive"(claims)}; edges: {"u","v","type"}."""
    sp = Spec(options={"k": 6, "null_reps": 40, "seed": seed, "top": 10})
    x = []
    for n in nodes:
        sp.node(n["id"], 2)
        s = STATUS[n.get("status", "unverified")]
        a = float(n.get("assertive", 0)) if n["kind"] == "claim" else 0.0
        x.append([s, a])
    row_s = [[G, 0.0]]; row_a = [[0.0, G]]
    for e in edges:
        t = e["type"]
        if t in ("related", "same_slug", "about", "logged"):
            sp.edge(e["u"], e["v"], row_s, row_s, label=f"{t}:{e['u']}->{e['v']}")
        elif t == "claim_of":
            sp.edge(e["u"], e["v"], row_s, row_a, label=f"claim_of:{e['u']}->{e['v']}")
        else:
            raise ValueError(f"unknown edge type {t}")
    sp.x = x
    return sp

def memory_fill_spec(nodes: list[dict], edges: list[dict], seed: int = 1) -> Spec:
    """Same sheaf as memory_spec, but topics get a 1-dim stalk (s only): a topic has no assertiveness, so with dim 2 the
    `a` coordinate would be a free section and the extension's uniqueness certificate would be vacuous. Used only for
    the status fill; flagging uses memory_spec (the shape LAWS.bend proves)."""
    sp = Spec(options={"k": 6, "null_reps": 10, "seed": seed, "top": 10})
    dims = {}; x = []
    for n in nodes:
        d = 1 if n["kind"] == "topic" else 2; dims[n["id"]] = d; sp.node(n["id"], d)
        s = STATUS[n.get("status", "unverified")]; a = float(n.get("assertive", 0)) if n["kind"] == "claim" else 0.0
        x.append([s] if d == 1 else [s, a])
    row_s = lambda d: [[G, 0.0]] if d == 2 else [[G]]
    row_a = [[0.0, G]]
    for e in edges:
        t = e["type"]
        if t == "claim_of": sp.edge(e["u"], e["v"], row_s(dims[e["u"]]), row_a, label=f"{t}:{e['u']}->{e['v']}")
        else: sp.edge(e["u"], e["v"], row_s(dims[e["u"]]), row_s(dims[e["v"]]), label=f"{t}:{e['u']}->{e['v']}")
    sp.x = x
    return sp

def memory_findings(rep: dict, threshold: float = 0.5) -> list[dict]:
    """Flag edges whose discord exceeds the contract threshold (g^2 (Δs)^2 > 0.5 ⇔ statuses differ)."""
    return [{"edge": e["label"], "discord": e["discord"], "flag": e["discord"] > threshold} for e in rep["edges_by_discord"]]

# ---------------------------------------------------------------------------------------------------------------
# 2. Reconciliation: one record per (system, entity); stalk = the numeric fields; an edge per shared entity across two
#    systems with a conversion map per field (unit / currency scale). Edge stalk = the shared fields in the canonical unit.
# ---------------------------------------------------------------------------------------------------------------
def reconciliation_spec(records: dict[str, dict[str, float]], links: list[dict], seed: int = 1) -> Spec:
    """records: {"crm:acme": {"amount": 1200, "qty": 3}, ...}; links: {"u","v","fields":[...],"scale_u":[..],"scale_v":[..]}
    (δx)_e = diag(scale_v) x_v|fields - diag(scale_u) x_u|fields : both sides expressed in the canonical unit."""
    sp = Spec(options={"k": 6, "null_reps": 40, "seed": seed, "top": 10})
    fields: dict[str, list[str]] = {}
    x = []
    for rid, rec in records.items():
        fs = list(rec.keys()); fields[rid] = fs
        sp.node(rid, len(fs)); x.append([float(rec[f]) for f in fs])
    for l in links:
        fu, fv = fields[l["u"]], fields[l["v"]]
        shared = l["fields"]; de = len(shared)
        Fu = [[(l["scale_u"][i] if fu[j] == f else 0.0) for j in range(len(fu))] for i, f in enumerate(shared)]
        Fv = [[(l["scale_v"][i] if fv[j] == f else 0.0) for j in range(len(fv))] for i, f in enumerate(shared)]
        sp.edge(l["u"], l["v"], Fu, Fv, label=l.get("label", f"{l['u']}~{l['v']}"), de=de)
    sp.x = x
    return sp

# ---------------------------------------------------------------------------------------------------------------
# 3. Multi-agent consensus: agents hold a latent score vector; what is OBSERVED are pairwise relative claims on edges
#    (agent A reports "I am +d vs B" on each shared criterion). w = those deltas; the Hodge split tells whether the
#    claims are explainable by one global score (exact) or circular (harmonic). Maps = identity on the shared criteria.
# ---------------------------------------------------------------------------------------------------------------
def agents_spec(agents: list[str], dim: int, claims: list[dict], seed: int = 1) -> Spec:
    """claims: {"u","v","delta":[d1..d_dim]} meaning reported x_v - x_u."""
    sp = Spec(options={"k": 6, "null_reps": 40, "seed": seed, "top": 10})
    for a in agents: sp.node(a, dim)
    w = []
    for c in claims:
        sp.edge(c["u"], c["v"], label=f"{c['u']}~{c['v']}"); w.append([float(d) for d in c["delta"]])
    sp.w = w
    return sp

# ---------------------------------------------------------------------------------------------------------------
# 5. Schema / ontology mapping validator: nodes = schemas (field vectors), edges = linear field mappings.
#    A cycle of mappings whose composition is not the identity kills H0 (holonomy); a propagated record shows WHERE.
# ---------------------------------------------------------------------------------------------------------------
def schema_spec(schemas: dict[str, int], mappings: list[dict], record: dict[str, list[float]], seed: int = 1) -> Spec:
    """mappings: {"u","v","M": matrix dim_v x dim_u} meaning v-fields = M · u-fields. Encoded as Fu = M, Fv = I."""
    sp = Spec(options={"k": 6, "null_reps": 20, "seed": seed, "top": 10})
    ids = list(schemas)
    for s in ids: sp.node(s, schemas[s])
    for m in mappings:
        dv = schemas[m["v"]]
        I = [[1.0 if i == j else 0.0 for j in range(dv)] for i in range(dv)]
        sp.edge(m["u"], m["v"], m["M"], I, label=m.get("label", f"{m['u']}=>{m['v']}"), de=dv)
    sp.x = [record[s] for s in ids]
    return sp

# ---------------------------------------------------------------------------------------------------------------
# 6. Translation loop: languages as nodes, expected round-trip maps = identity, observed per-hop drift as w.
# ---------------------------------------------------------------------------------------------------------------
def translation_spec(langs: list[str], dim: int, hops: list[dict], seed: int = 1) -> Spec:
    sp = Spec(options={"k": 6, "null_reps": 40, "seed": seed, "top": 10})
    for l in langs: sp.node(l, dim)
    sp.w = []
    for h in hops:
        sp.edge(h["u"], h["v"], label=f"{h['u']}->{h['v']}"); sp.w.append([float(d) for d in h["drift"]])
    return sp
