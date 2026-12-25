# Commands

`<commit>` is the base: `origin/<base branch>`. Exit 0 is a pass; a job owed or not judged did not pass.

While you work:
- `hard-eng check --base <commit>`: at turn end: format, lint, types, switch-offs, rules, secrets, packages, dead code, React, design, workflows, shell, styles. JavaScript, TypeScript, Deno, Python, Dart. Design: screens in hard-eng.json. A workspace needs installed packages and a tsconfig.json in each TypeScript package reached.
- `hard-eng verify --base <commit>`: runs the tests that the change reaches (JavaScript, TypeScript, Deno, Python, Dart); names untested changed lines and what it cannot run. A workspace needs installed packages.
- `hard-eng faults --base <commit>`: in a workspace: plants small faults in changed JavaScript and TypeScript lines, names those no test notices.
- `hard-eng scripts --base <commit>`: slow: the project's build and browser scripts.
- `hard-eng format --base <commit>`: formats the changed JavaScript, TypeScript, Python and Dart files.
- `hard-eng plan --base <commit> --file <criteria> --moment <moment>`: judges the criteria file; `plan` its form, `verify` its tests.
- `hard-eng service --base <commit> --file <criteria> --row <id>`: runs a row's script against the real service.
- `hard-eng stack [-- <program>]`: starts the local backend in Docker; `--stop` ends it.
- `hard-eng read [<guide>]`: a guide, or the list. `hard-eng read web <words>`: web platform guides. `hard-eng read makers <words>`: Supabase, Appwrite.
- `hard-eng eval --base <commit>|--feature <name>`: judges, or measures with `--marks <file>`, the record of an AI feature.

Screens:
- `hard-eng apps --base <commit> --start <words> -- <program>`: runs base and change side by side.
- `hard-eng screen --base <address> --head <address> --route <path> --width <pixels>`: captures and measures both.
- `hard-eng look --base <commit>`: of finished, committed screens: a brief with pictures for a separate reader. `--reply <file>` stores the answer, `--decline <point> --reason <text>` closes a wrong point.
- `hard-eng parts <job>`: parts and templates for a job in plain words.

Questions and answers:
- `hard-eng ask < <record>`: stores a question and prints it. The record is JSON: `act`, `scope`, `question`, `options` (with `label` and `consequence`), `recommended` (from 1) and `kind`, `act` or `choice`. In an act, option 1 starts with "Yes". Only the person can answer.
- `hard-eng answers --find <words>`: what the person decided before.

Failures that came again:
- `hard-eng learn`: the causes of this branch and their answers.
- `hard-eng learn --cause <id> --assumed <text> --seen <text> --result <text>`: stores the answer.
- `hard-eng learn --escaped --rule <job or rule> --file <path> --missed-by <job> --now-by <test file or rule>`: records a fault of the base branch.

Shipping:
- `hard-eng review --base <commit>`: in any Git repository: a brief for a separate reviewer. `--reply` and `--decline` as for `look`.
- `hard-eng fold --base <commit>`: in any Git repository: joins commits of a long branch.
- `hard-eng request write|check --base <branch> [--file <body>]`: `write` prints a body, `check` judges one.
- `hard-eng request closes <pull request address>`: closing lines of a release.
- `hard-eng decide --repo <owner>/<name> --pr <number>`: says what the merge still lacks.
- `hard-eng merge --repo <owner>/<name> --pr <number> --method <method>`: merges when decide allows it. Methods: rebase, merge, squash.
- `hard-eng delivered --repo <owner>/<name> --pr <number>`: says if the base passed after the merge and is live when `delivery` is set.
- `hard-eng batch --repo <owner>/<name> --pr <number> --pr <number>`: in a workspace: judges requests as one tree; never merges.
What asks the host needs GITHUB_TOKEN; with `--gitlab <url>`, for decide and merge, GITLAB_TOKEN.
- `hard-eng tidy`: removes finished worktrees, branches and containers; `--dry-run` names them.
- `hard-eng branch-rules --repo <owner>/<name>`: says whether the host holds the rules.
- `hard-eng pipeline`: judges `.gitlab-ci.yml`; `--write` writes one where none is.

Live data:
- `hard-eng rows --ids <file> --before <file> [--after <file>]`: names rows that a data change touched outside the list.
- `hard-eng live --script <path> --rows <count> --backup <file>`: stores its trial and backup.
- `hard-eng live --script <path> --reads`: stores that it only reads.

The project:
- `hard-eng install`: writes the AGENTS.md block and the hooks.
- `hard-eng setup`: once, makes a project fit for the checks.
- `hard-eng whole`: judges all files.
- `hard-eng tools install`: gets the pinned tools. `hard-eng tools path <name>`: its place
- `hard-eng packages refresh`: gets known package faults.
- `hard-eng push <remote> <url>`: only for the Git hook.

For CI and scripts, as JSON:
- `hard-eng jobs --base <commit>`: the jobs that the change needs.
- `hard-eng units --base <commit>`: in a workspace with a deploy map: the deploy units reached.
- `hard-eng impact --base <commit>`: in a workspace with a deploy map: the packages reached.
- `hard-eng stage --root <project> --base <commit> --base-branch <name>`: the jobs of one CI run.

A workspace is a root package.json whose `workspaces` field finds a package, or one with source and no such field.
