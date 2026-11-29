# Ownership + public contracts

## Priority + entropy rules

Apply in strict order: **Delete > Simplify > Optimize > Automate**.

| Principle                                          | Rule                                                                                                                                                                                                                                                                          |
| -------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Single Source of Truth                             | Every business rule, config, schema, parser, policy and state has one authoritative owner; callers consume it instead of copying logic.                                                                                                                                       |
| Canonical Implementation                           | When replacing a design, migrate callers and delete the old version, fallback or compatibility shim in the same change. If a staged rollout requires brief coexistence (such as a schema migration), plan and finish the removal step so old and new never coexist long-term. |
| Deep Modules                                       | Prefer deep modules with a small, stable interface that hides substantial complexity. Never split a cohesive module horizontally into mutually coupled shallow splinter files just to dodge a line cap.                                                                       |
| High Cohesion, Low Coupling + Acyclic Dependencies | Group code that changes for the same reason behind narrow contracts with one clear dependency direction. Never mask a circular dependency with function-local imports.                                                                                                        |
| Locality of Change                                 | One business concept changes in one place. A routine change that forces synchronized edits across many unrelated files (shotgun surgery) signals broken ownership.                                                                                                            |
| The Deletion Test                                  | Ask: if this wrapper, helper or layer is deleted, does complexity vanish or spill into callers? Keep only abstractions that genuinely hide complexity; delete pass-throughs and production code called only by tests.                                                         |

## Design + proof

- Evidence = accepted behavior + actual owner, callers and dependencies. Identify knowledge leaking into callers: policy, storage shape, ordering, state, errors or repeated coordination.
- Change = remove unnecessary concepts, consolidate behavior or deepen the existing owner's interface. An internal test shortcut alone never justifies a new public seam.
- Contract = meaningful entry points, inputs/results, invariants, errors + side effects. Show a real caller before/after; name what callers no longer need to know.
- Alternatives = compare materially different contracts only when the trade-off matters. Judge caller simplicity, hidden policy, coupling + migration cost; do not manufacture options for a settled local change.
- Proof = trace affected callers, stored data, keys/caches, routes + integration boundaries. Verify preserved public behavior and the failure the old structure permitted. Report the selected owner, removed complexity + unresolved trade-offs.
