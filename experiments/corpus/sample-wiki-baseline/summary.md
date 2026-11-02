# Memory integrity audit

- corpus sha256 `f8bb90344475…` · 10 nodes · 13 edges
- global sections H0 = 7
- verdict: **local** · flags: **7**
- rule: flag iff discord > 0.5 (LAWS.bend L8–L10: iff statuses differ / iff level(source) != assert_level(claim))
- certified residual; numerical policy, not a proof

| edge | discord |
| --- | --- |
| claim_of:blog-post-sheaf-memory->c3-blog-overclaim | 9 |
| claim_of:cobb-gebhart-2023->c4-hedged-on-partly | 9 |
| related:blog-post-sheaf-memory->hansen-ghrist-2019 | 9 |
| about:c3-blog-overclaim->cellular-sheaves | 4 |
| about:c1-laplacian-psd->cellular-sheaves | 1 |
| related:hansen-ghrist-2019->cellular-sheaves | 1 |
| same_slug:blog-post-sheaf-memory-mirror->blog-post-sheaf-memory | 1 |

## Status fill (harmonic extension) — unique: True (H0 relative 0), energy 34.67

- cellular-sheaves: s = 0.75 → nearest partly verified
- hodge-split: s = 0.916667 → nearest verified


Locally inconsistent: 100% of the disagreement is explained by one assignment per node; fix the suspect nodes.
Suspect nodes (by |potential|): c4-hedged-on-partly, blog-post-sheaf-memory-mirror, c3-blog-overclaim, blog-post-sheaf-memory, c1-laplacian-psd
Nodes with most incident discord: blog-post-sheaf-memory, c3-blog-overclaim, hansen-ghrist-2019, c4-hedged-on-partly, cobb-gebhart-2023
Global sections: H0 = 7
certified residual; numerical policy, not a proof