This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it. In the code that you change: fix faults at their cause, merge copies of that code, move code to its owner, one commit each.
- `hard-eng check --base <commit>`: the turn-end check: format, lint, types and added switch-offs. It runs no test.
- `hard-eng verify --base <commit>`: runs the tests of the packages that the change reaches.
- `hard-eng format --base <commit>`: writes the format of the files that `check` judges.
- `hard-eng jobs --base <commit>`: prints the CI jobs that the change needs, as JSON.
- `hard-eng units --base <commit>`: prints the deploy units that the change reaches, as JSON.
- `hard-eng impact --base <commit>`: prints the packages that the change reaches, as JSON. For inspection only.
- `hard-eng decide --repo <owner>/<name> --pr <number>`: says if a pull request may merge. It changes nothing on the host.
- `hard-eng tools install`: installs the pinned tools.
- `hard-eng tools path <name>`: prints the path of a pinned tool.
