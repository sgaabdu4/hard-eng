This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it. In the code that you change: fix faults at their cause, merge copies of that code, move code to its owner, one commit each.
A workspace is a root package.json whose workspaces field finds a package. A Dart app is a root pubspec.yaml and no root package.json.
- `hard-eng install`: writes or updates this block at the top of AGENTS.md.
- `hard-eng check --base <commit>`: the turn-end check. In a workspace with installed packages and a tsconfig.json in each package the change reaches: format, lint, types and added switch-offs. In a Dart app: dart analyze.
- `hard-eng verify --base <commit>`: in a workspace with installed packages: runs the tests of the reached packages.
- `hard-eng format --base <commit>`: in a workspace: formats the changed JavaScript and TypeScript files.
- `hard-eng plan --base <commit> --file <criteria> --moment <moment>`: judges a criteria file. Moments: plan, verify. verify also runs each regression test on the old code and the head.
- `hard-eng jobs --base <commit>`: in a workspace or a Dart app: prints the needed CI jobs as JSON.
- `hard-eng units --base <commit>`: in a workspace with a deploy map (hard-eng.json): prints the reached deploy units as JSON.
- `hard-eng impact --base <commit>`: in a workspace with a deploy map: prints the reached packages as JSON.
- `hard-eng decide --repo <owner>/<name> --pr <number>`: needs GITHUB_TOKEN. Says if a pull request may merge. Read-only.
- `hard-eng merge --repo <owner>/<name> --pr <number> --method <method>`: needs GITHUB_TOKEN. Merges only if its decide allows it. Methods: rebase, merge, squash.
- `hard-eng batch --repo <owner>/<name> --pr <number> --pr <number>`: needs GITHUB_TOKEN. In a workspace: judges approved pull requests as one tree. Never merges.
- `hard-eng tools install`: installs the pinned tools.
- `hard-eng tools path <name>`: prints the path of a pinned tool.
