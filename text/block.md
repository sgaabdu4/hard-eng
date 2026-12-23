This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it. In the code that you change: fix faults at their cause, merge copies of that code, move code to its owner, one commit each.
A workspace below means a root package.json whose workspaces field finds at least one package. A Dart app means a root pubspec.yaml and no root package.json.
- `hard-eng install`: writes or updates this block at the top of AGENTS.md.
- `hard-eng check --base <commit>`: the turn-end check. In a workspace with installed packages and a tsconfig.json in each package that the change reaches: format, lint, types and added switch-offs. In a Dart app: dart analyze.
- `hard-eng verify --base <commit>`: in a workspace with installed packages: runs the tests of the packages that the change reaches.
- `hard-eng format --base <commit>`: in a workspace: writes the format of the changed JavaScript and TypeScript files.
- `hard-eng plan --base <commit> --file <criteria> --moment <moment>`: judges a criteria file. Moments: plan, verify. verify also runs each regression test on the old code and on the head.
- `hard-eng jobs --base <commit>`: in a workspace or a Dart app: prints the CI jobs that the change needs, as JSON.
- `hard-eng units --base <commit>`: in a workspace with a deploy map (hard-eng.json): prints the deploy units that the change reaches, as JSON.
- `hard-eng impact --base <commit>`: in a workspace with a deploy map: prints the packages that the change reaches, as JSON.
- `hard-eng decide --repo <owner>/<name> --pr <number>`: needs GITHUB_TOKEN. Says if a pull request may merge. Read-only.
- `hard-eng merge --repo <owner>/<name> --pr <number> --method <method>`: needs GITHUB_TOKEN. Runs decide itself and merges only when the answer allows it. Methods: rebase, merge, squash.
- `hard-eng tools install`: installs the pinned tools.
- `hard-eng tools path <name>`: prints the path of a pinned tool.
