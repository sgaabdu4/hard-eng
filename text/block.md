This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it. In the code that you change: fix faults at their cause, merge copies of that code, move code to its owner, one commit each.
A workspace is a root package.json whose workspaces field finds a package, or with source and no such field. A Dart app is a root pubspec.yaml without package.json. decide, merge and batch need GITHUB_TOKEN.

- `hard-eng install`: writes this block and hooks.
- `hard-eng check --base <commit>`: turn-end check. In a workspace with installed packages and a tsconfig.json in each TypeScript package reached: format, lint, types, switch-offs, rules, dead code. In a Dart app: dart analyze. Else: rules.
- `hard-eng verify --base <commit>`: in a workspace with installed packages: tests the reached packages.
- `hard-eng faults --base <commit>`: in a workspace: lists faults no test sees.
- `hard-eng format --base <commit>`: in a workspace: formats changed JS/TS.
- `hard-eng plan --base <commit> --file <criteria> --moment <moment>`: judges a criteria file. Moments: plan, verify (with regression tests).
- `hard-eng jobs --base <commit>`: in a workspace or a Dart app: needed CI jobs, JSON.
- `hard-eng units --base <commit>`: in a workspace with a deploy map: reached units, JSON.
- `hard-eng impact --base <commit>`: in a workspace with a deploy map: reached packages, JSON.
- `hard-eng decide --repo <owner>/<name> --pr <number>`: says if a pull request may merge. Read-only.
- `hard-eng merge --repo <owner>/<name> --pr <number> --method <method>`: merges if decide allows. Methods: rebase, merge, squash.
- `hard-eng batch --repo <owner>/<name> --pr <number> --pr <number>`: in a workspace: judges approved requests as one tree. Never merges.
- `hard-eng review --base <commit>`: in any Git repository: prints a brief; `--reply <file>` takes the reply.
- `hard-eng tools install` gets pinned tools; `hard-eng tools path <name>` prints its path; `hard-eng packages refresh` gets package faults. `hard-eng parts <job>`: design parts.
