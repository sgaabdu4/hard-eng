---
name: he-security-review
description: Review code, settings or a design for holes in sign-in, rights, data exposure, injection, secrets, packages and AI tool use. Use when asked for a security review, or when a change touches sign-in, permissions, keys, payments, uploads or personal data.
---

# Security review

A review finds and proves holes; it gives no right to fix them or to try them on a live system. Facts about packages and advisories come from their primary source, newest, with the date.

- Trace = the asset + who calls with what input + the right it needs → the place that really enforces it → the read or write. A hidden button or a check in the caller proves nothing on the server.
- Scope = a focused change → its path and the callers next to it; a broad review → the real entry points and assets, then the rows below that apply. Name what you could not see.

| Area | Find out |
|---|---|
| Sign-in and sessions | Can the caller pick the user, role or tenant? Sign-in, recovery, expiry and sign-out at each boundary. |
| Data and rights | Actor and tenant checked for each object, field, list, export and write, also on other entry points. |
| Input and files | Query, markup, address, path, upload, archive → how it is cleaned and what reads, fetches, stores or runs it. A path built from input before a delete or overwrite stays inside its folder. |
| Secrets | Source, logs, the app bundle, built settings and packaged output: read the real output. An inner address alone is no secret. A live secret that leaked → revoke it first; rewriting history alone is no fix. |
| Personal data | Collected → stored, logged, counted, exported, backed up → kept how long and deleted how. Each copy has an owner and a way to delete it. |
| AI and tools | Text from outside steering a privileged action; rights and checked arguments outside the model; a person's yes at the action itself. |
| Packages | The resolved version (lock file, image), the scan the project already runs, how it is used (live, build, dev, through another), and the advisory's version range. A range in the manifest is not the resolved version. A vulnerable version is not yet a proven attack, but an unknown path to it never waives a check the project requires. |

- Finding = entry point + what the actor needs + the missing or present control + the asset + the real harm. Test the other explanations in the source and with allowed probes; an attack path not proven stays "unknown".
- Secret = kind + place + how it leaks; never print the value.
- Keep findings, optional hardening and open questions apart.
- A fix you were asked for = the smallest control that meets the need; prove the attack path is now refused and the right access still works, at the real boundary, then run the project's checks (`hard-eng check` where Hard Eng is installed).
- Result = the areas read, the findings, the gaps. A clean scan proves only what it scanned; never call the whole app safe.
