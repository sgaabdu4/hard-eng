# Hard Eng

Hard Eng is one program that coding agents run inside a project. It decides which checks run, runs each one time, and keeps the proof.

This branch is the from-scratch rebuild. It starts empty. The version that projects use today is on `develop` and `main` until the switch.

## Build and check

```sh
./gate.sh
```

The gate runs the format check, the lints as errors, the switch-off scan and the tests. CI runs the same file.

## Commands

`hard-eng check --base <commit>` is the turn-end check: format, lint, types and added switch-offs. It never runs a test.

`hard-eng verify --base <commit>` runs the tests of the picked packages with the pinned Bun. The program sets the flags and Bun writes a JUnit report and an LCOV report. The result comes only from those reports.

- A test file of a picked package that has no test case in the JUnit report makes the run invalid. This holds when a project setting hides the file, and when the file cannot load.
- A run that exits 0 with no report is invalid. The reports of an earlier run are deleted before Bun starts.
- The package that the change does not reach is not run.
- The packages come from the `workspaces` field. A pattern may hold only literal folders, `*` and `**`; any other glob form, or a `node_modules` segment, is refused with the pattern named. A folder that cannot be read during the walk is refused with the folder named. The workspace root is never a package. A `file:` or `link:` dependency is mapped through the real file system, and one that maps to no package widens the pick with the dependency named. An absolute path in a base manifest always widens the pick, because the base has no files to resolve it against. A package whose manifest is deleted while tracked files that no package owns stay in its folder is refused with the folder named.
- A picked package that had test files at the base and has none now is a finding of `js-test`, named by package. The command and the job list use one rule for this. The test files of a package are the ones it owns: a file of a nested package belongs to the nested package, not to its parent. Bun may still run a nested package's tests when it runs the parent folder.
- A skipped or todo case in the JUnit report is a finding of `js-test`, with its file, line and test name. The switch-off scan also refuses the conditional forms `.skipIf(`, `.todoIf(`, `test.if(`, `it.if(` and `describe.if(`. A skip that the scan misses is still a finding, because the JUnit report lists it as a skipped case.
- One record is written for the job `js-test`. Its evidence is the JUnit report.

The same run gives a second record, for the job `changed-lines-covered`.

- Changed lines are the lines that git shows as added, from the base to the working tree, in source files of the picked packages. Test files (`*.test.*`, `*.spec.*`, `*_test.*`, `*_spec.*` with a `js`, `jsx`, `ts` or `tsx` extension) and files that are not source are left out.
- A changed line that the LCOV report lists as executable with 0 hits is a finding, with its file and line.
- A changed file that the LCOV report does not list is a finding at its first changed line. The one exception is a file with no executable line: Bun's own transpiler (`bun build --no-bundle`) prints nothing for it, for example a file of types only.
- There is no percentage. A setting that hides a file from the report makes the file a finding.
- A test setup file is test code, and the review stage reads test code. A change to any `bunfig.toml`, or to a file that a `preload` setting names, widens the pick to every package, so every test runs and the change is in the reviewed diff. A `preload` setting has one supported form: a relative path that starts with `./` or `../`, with its extension written, to a regular file inside the project, with no symbolic link in any part of the path. Every other value (a bare name, a package name, a missing extension, a folder, a missing file, a link anywhere on the way, an absolute path, a path that leaves the project) and a setting that cannot be read in full widen the pick to every package for every change. The program does not guess what Bun would resolve.
- An LCOV record with no line data counts as a file that the report does not list, so the rule for an unlisted file decides. Hits from several records of one file add up, so a line that any test reaches is reached.
- A report that is empty, cut off or not consistent is invalid, and so is the job when the test run itself is invalid.
- Limit: Bun lists no function for a line. A function that fits on one line and is bound at load, such as `export const f = () => 1;`, counts as hit when the file loads. A function with a body on its own lines gets 0 hits when no test calls it.

`hard-eng jobs --base <commit>` prints, as JSON, the (workflow, job) pairs that CI must report for the change. The program computes the list from its own rules and the pick. It never reads a workflow file, so a change that removes a job from a workflow cannot shorten it. The workflow is the constant `.github/workflows/ci.yml`, the file path that the host gives for a run.

- `switch-offs-added` and `js-types` are expected for every change that has a file.
- `js-format` and `js-lint` are expected when a source file is added or edited. A `js-format` finding names the file only, with no line, because the formatter lists files and not places. A `js-lint` finding names the file, the line and the rule.
- `js-test` is expected when a picked package has a test file at the base or at the head, so a change that deletes the tests cannot remove it.
- `changed-lines-covered` is expected when a source line of a picked package is added or edited.
- A job that its command would record as skipped is not expected, because the merge decision accepts only a success.

`hard-eng units --base <commit>` prints, as JSON, the deploy units of `hard-eng.json` that the change reaches: a unit whose path is a picked package. A widened pick gives every unit. The command chooses only and deploys nothing.

## The merge decision

`hard-eng decide --repo <owner>/<name> --pr <number> [--root <dir>] [--wait <seconds>]` says whether a pull request may merge. It prints `allow` and exits 0, or prints one line for each refusal, each starting with a reason word, and exits 1. It changes nothing on the host.

One form is supported: GitHub Actions on github.com, and a pull request whose head branch is in the same repository as its base. A fork, another host, another event or a host address that is not `https://api.github.com` is refused by name.

- The host is the witness. A check job counts only when the host's own records say that the job of the workflow `.github/workflows/ci.yml`, in the newest attempt of the run for the pull request's head commit, ended in `success`. A record file's own claim about its writer is never proof.
- The job list is the program's own: `hard-eng jobs` rules, applied to the base commit and the changed paths. The program reads the head commit as data (git writes its files to a scratch folder, nothing runs there) and never starts code of the pull request.
- A record is evidence for the subject and the findings only. Its artifact is `records-<host job>-<attempt>` of that run, and only the file named `<job>.json` in it is read. An artifact of an earlier attempt is ignored, and a re-run must run every job, because a job that the newest attempt carries over from an earlier one is `older-attempt`. The record must name this run and attempt as its writer, its tree must be the head commit's tree, its base must be the pull request's base commit, and its result must be success.
- The expected job `<job>` is judged by its host job (see Workflows). A change to any file in `.github/workflows` is left to a person: `workflow-changed`, with the files named.
- The program reads the pull request twice, at the start and the end. A head or base that changed between the reads is refused.
- A pull request that reaches no project file has its own result: `no check job is expected for these paths`, exit 0. It is not a pass of any check and not a failure of the pull request. The slice judges the project only, so this repository's own `gate` job is outside the expected list. A moved head or base, a fork and a changed workflow file are still refused first.
- To compute the expected list the program makes a scratch git worktree of the head commit, with hooks and the user's and system's git settings off. It reads from it the file names, the `package.json` and `bunfig.toml` files, the workspace folders and the diff against the base, and it starts nothing in it. The worktree is removed at the end.
- Only the newest run of the trusted workflow for the head commit counts. A job that the newest attempt does not list is `job-missing`, so a re-run must run every job.
- A run that has not ended is refused with `run-not-finished`, unless `--wait` is given. `--wait <seconds>` asks again every 10 seconds until the run ends or the time is over.
- `--root` may be a folder inside the repository; the project is that folder. The repository must hold the head commit (`git fetch origin refs/pull/<number>/head`).

The host is read through its REST API over https, with `GITHUB_TOKEN` (rights: `actions: read`, `pull-requests: read`). The program uses its own https client and not the `gh` program. A person who is not the owner, a CI job and a developer machine all work the same way, with a token, and the tests use a fake host on a loopback port. `GITHUB_API_URL` is read only when `GITHUB_ACTIONS` is `true`, and only the value `https://api.github.com` or `http://127.0.0.1:<port>` is accepted; every other value is refused. The artifact download is a redirect to another host: the token goes to the first host only, and the program builds the first address itself and does not follow the address that a record or an answer names.

The paths read are `GET /repos/{repo}/pulls/{pr}`, `GET /repos/{repo}/actions/runs?head_sha=<head>&event=pull_request`, `GET /repos/{repo}/actions/runs/{run}/attempts/{attempt}/jobs`, `GET /repos/{repo}/actions/runs/{run}/artifacts` and `GET /repos/{repo}/actions/artifacts/{id}/zip`. A list that the host cuts into pages is refused, not read in part.

`check` and `verify` write `CiRun { workflow, run_id, attempt }` as the writer of a record when `GITHUB_ACTIONS` is `true` and `GITHUB_WORKFLOW_REF`, `GITHUB_RUN_ID`, `GITHUB_RUN_ATTEMPT` and `GITHUB_SHA` are well formed, and `DeveloperMachine` when `GITHUB_ACTIONS` is not set or is `false`. A half-set environment is refused by variable name. Each variable has one form: `GITHUB_WORKFLOW_REF` is `<owner>/<name>/.github/workflows/ci.yml@<ref>` with a ref that is not empty, the host's run path is compared with `.github/workflows/ci.yml` as it stands, and a number (`--pr`, `--wait`, a run id, an attempt) is a whole number in plain decimal spelling, with no sign and no leading zero. A value that is not valid UTF-8 is refused by name. Started tools never see these variables.

What this stops, and what it does not. With one login for the person and the agents, this stops a pull request from changing its own judge, and it stops mistakes: a stale run, a moved head, a record from another run. It does not stop an agent that acts with the owner's account, because that account can change the workflow on the default branch, the repository settings and the token's rights.

## Workflows

`.github/workflows/ci.yml` runs on a pull request into `rebuild/**`. The job `gate` is this repository's own gate. The two host jobs `check` and `verify` run the command of that name once each. The project is `tests/fixtures/ts-workspace`. Each job checks out the pull request's head commit, installs the pinned tools, installs the project's locked packages with the pinned Bun and `--ignore-scripts`, runs the command, and keeps all its records as the artifact `records-check-<attempt>` or `records-verify-<attempt>`.

The program's rules own the map from an expected job to the host job that makes its record, in `jobs::host_job`: `js-format`, `js-lint`, `switch-offs-added` and `js-types` come from `check`; `js-test` and `changed-lines-covered` come from `verify`. The decision reads this map. An expected job passes only when the host gives `success` for its host job in the newest attempt and the record of the expected job is in that host job's artifact, with the right writer, tree and base. A record of one host job found in the other's artifact does not count. A skipped or failed host job refuses every expected job that it makes.

The decision runs from a workflow with the event `pull_request_target`. GitHub's documents say that this event always uses the workflow file and the commit of the default branch, whatever the pull request's base branch is (the events page, and the changelog entry of 7 Nov 2025 that took effect on 8 Dec 2025). So a decide workflow runs only when it is on the default branch of the repository. This repository's default branch is `main`, and the rebuild's base is `rebuild/from-scratch`, so no decide workflow is shipped on this branch. A draft is kept outside the repository.

## Trust rule

1. No project-controlled program runs before format, lint, the switch-off scan and types. Tests run last, because tests are project code.
2. A tool is trusted only by its content. The program hashes what it is about to start against the lock, in every run. A marker file proves nothing.
3. The compiler is a program tool, like the formatter and the linter. Nothing in the project decides which compiler runs.

## Limits

- One function, `git::is_project_file`, decides which project files the program opens or gives to a tool: a regular file, judged without following a link. A symbolic link, tracked or untracked, is never opened by the program, never put on a command line of Oxlint, Oxfmt or Bun, and never read for a package list, a test setup file or a record identity (a test setup file that is a link widens the pick). Its changed lines stay unknown. The compiler is different: it finds the files of a package by the `include` setting of the generated configuration and follows imports by itself, so it may still open a link that sits inside a package folder or is imported. The program does not give it that link and does not count it as a source file.
- A project attribute cannot hide a change: the diff is forced to text. A file that git still calls binary has unknown changed lines, and the cover job and the switch-off scan refuse it by name. A symbolic link or a submodule, tracked or untracked, has unknown changed lines in the same way: the program never reads through a link, so a link to a file, to a folder or to nothing cannot refuse the project or supply lines. A path that is not valid UTF-8 is refused by name, with its bytes escaped, in every command that lists changes.
- Git runs with a cleared environment, with the user and system settings switched off, with fixed diff options, with project hooks switched off, and with the checked folder as its safe directory only when git itself accepts it. One probe call, `git rev-parse --show-toplevel`, runs with the user's real global and system settings and with hooks and the file system monitor switched off. It only finds the repository and prints its work tree path, so it reads no index and runs no filter, hook or pager. If the probe succeeds, every sealed call gets `-c safe.directory=<that path>`. If it fails, the program refuses with git's own text and the command that adds the folder, whatever the reason: a wildcard that a later empty value resets, an included file and a folder below the repository top are all judged by git. The program never reads `safe.directory` itself. Clean and smudge filters of a checkout that the user owns stay on, as git's own trust model allows, because large-file tools need them. The program finds `git` once on `PATH`. A `git` that sits inside the project folder, found by its path or by where a link leads, is refused with its path, because project files could then choose what runs. A machine that controls `PATH` still controls every program, so trust comes from the CI origin of a record, not from the local machine. A CI job must run the program directly and never through a package script, because a package script puts the project's own `.bin` folder first on `PATH`.
- `tools.lock.json` holds, for each tool and platform, an https address, the SHA-256 of the archive, the `root` folder inside the archive, the `binary` under that root and a content hash. `hard-eng tools install` checks the archive hash, installs every regular file under the root (a link, a path with `..` or a second copy of a name is refused), then checks the content hash of the installed folder. There is no install marker: every command that starts a tool hashes the installed folder first and refuses a mismatch, a link inside it, or a link in the tool folder or a parent of it in the data folder, with the repair command. The content hash is the SHA-256 of, for each file in byte order of its relative path, the name length (8 bytes, little endian), the name, the size (8 bytes, little endian) and the bytes.
- Oxlint and Oxfmt are program tools, like Bun. `tools.lock.json` pins each as a native binary from the publisher's release archive, and `hard-eng tools install` installs them. `check` starts these copies directly, with the same cleared environment as Bun. A copy in the project's `node_modules`, or a project dependency on either tool, is never started and never needed. A tool that is not installed is refused with `hard-eng tools install`.
- `check` compiles with the program's pinned TypeScript: the native binary of the compiler's platform package, started directly with no Bun and no JavaScript launcher, with the fixed tool environment. Nothing in the project decides which compiler runs, and the project's own `typescript` dependency and lock entry are never read. A project keeps the same version for its editor. Its type packages (`@types/*`) are still read from its `node_modules`. Oxlint and Oxfmt are the native binaries too, and a native binary cannot run JavaScript: a JavaScript or TypeScript config file stops with the tool's own message ("JS runtime not available", "not supported in pure Rust CLI"), and a `jsPlugins` setting in a JSON config loads nothing. The program writes the settings file, passes it with `-c`, and switches off nested config, so no project config is read. Project files that these tools may still read are the changed source files, `tsconfig.json` (for import resolution) and the ignore files that the program does not switch off.
- An index that hides working files from a check is refused. Any tracked file that git marks assume-unchanged or skip-worktree (this includes a sparse checkout and `core.ignoreStat` marks) makes every command refuse, naming the first file, the count and the `git update-index` command that clears the mark.
- A tool report is trusted because the program deletes any old report, starts the pinned tool itself and reads only the report of that run. The program does not check a report record against the size of the source file, because the tool cannot write one that the program did not start.
- The compiler report is read as diagnostics, then one or more statistics blocks. In each block `Files` comes once, then `Total time` once; a repeat, a reversed order or a diagnostic inside a block makes the run invalid. Other statistic lines may appear in a block, in strict number form, and the program does not use them. The program checks the shape of the compiler's text, not its meaning.
- Open point: a statistics line outside a complete block is accepted.
- `skipLibCheck` in a project hides errors in the project's own `.d.ts` files. The program does not refuse it yet: the project test measures the effect before a rule is chosen.
