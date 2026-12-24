This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it. In the code that you change: fix faults at their cause, merge copies of that code, move code to its owner, one commit each.
A workspace is a root package.json whose workspaces field finds a package, or with source and no such field. A Dart app is a root pubspec.yaml without package.json. decide, merge and batch need GITHUB_TOKEN.
No `hard-eng` on PATH? Use `.he/hard-eng`.

- `hard-eng install`: writes this and hooks.
- `hard-eng check --base <commit>`: in a workspace with installed packages and a tsconfig.json in each TypeScript package reached: format, lint, types, switch-offs, rules, dead code. In a Dart app: dart analyze. Else: rules.
- `hard-eng verify --base <commit>`: in a workspace with installed packages: tests reached packages.
- `hard-eng faults --base <commit>`: in a workspace: faults no test sees.
- `hard-eng format --base <commit>`: in a workspace: formats changed JS/TS.
- `hard-eng plan --base <commit> --file <criteria> --moment <moment>`: judges criteria. Moments: plan, verify (with regression tests).
- `hard-eng jobs --base <commit>`: in a workspace or a Dart app: CI jobs, JSON.
- `hard-eng units --base <commit>`: in a workspace with a deploy map: reached units, JSON.
- `hard-eng impact --base <commit>`: in a workspace with a deploy map: reached packages, JSON.
- `hard-eng decide --repo <owner>/<name> --pr <number>`: may it merge?
- `hard-eng merge --repo <owner>/<name> --pr <number> --method <method>`: merges if decide allows: rebase, merge, squash.
- `hard-eng batch --repo <owner>/<name> --pr <number> --pr <number>`: in a workspace: judges requests as one tree.
- `hard-eng review --base <commit>`: in any Git repository: a brief; `--reply <file>` takes the reply.
- `hard-eng tools install` gets tools; `hard-eng tools path <name>`: its path; `hard-eng packages refresh`: package faults; `hard-eng parts <job>`: design parts.
