# Hard Eng

Hard Eng is one program that coding agents run inside a project. It decides which checks run, runs each one time, and keeps the proof.

## First steps

In the top folder of a Git repository on GitHub. The machine needs `git`, `curl`, `gzip` and `sha256sum` or `shasum`. A project with an older Hard Eng starts with [Move from the old version](#move-from-the-old-version).

First install the project's own packages, for example with `bun install`. A script of the project such as `prepare` can set the folder of the Git hooks (`core.hooksPath`), and `install` writes the push hook into the folder that is set at that moment. When a project sets such a folder in the repository, such as `.githooks`, commit the `pre-push` in it. Else a push in each other clone runs no check.

```sh
from=https://github.com/sgaabdu4/hard-eng/releases/latest/download
mkdir -p .he && curl -fsSL "$from/hard-eng.lock" -o .he/hard-eng.lock && curl -fsSL "$from/fetch.sh" -o /tmp/fetch.sh
sh /tmp/fetch.sh .he/hard-eng.lock /tmp/hard-eng-first/hard-eng   # gets the program and compares its SHA-256
git fetch origin && git remote set-head origin --auto             # Git then knows the default branch
git switch -c hard-eng                                            # the default branch changes only through a pull request
/tmp/hard-eng-first/hard-eng install                              # writes .he/, the hooks, the workflow and a block in AGENTS.md
.he/hard-eng tools install                                        # gets the pinned tools, about a minute
git add -A && git commit -m "Hard Eng"
.he/hard-eng setup                                                # once: makes the project fit for the checks, and commits that
.he/hard-eng check --base main                                    # format, lint, types, rules: no test
.he/hard-eng verify --base main                                   # the tests that the change reaches
git push -u origin HEAD                                           # the push hook asks for both proofs, then open a pull request
```

`main` stands for the base branch of the project. Each command names its next step when something is missing. Then open a pull request: its checks `stage`, `check` and `verify` come from the workflow. A project with findings from before writes them down one time (`whole`, then `old start`), so that only new ones stop a change. Where this file writes `hard-eng <command>`, start it as `.he/hard-eng <command>`.

## Move from the old version

A project has the old version when `.hooks/hard-eng.py` is there. With no open change:

1. Do the [first steps](#first-steps) up to `install`, the project's own packages first, and give it one more word: `/tmp/hard-eng-first/hard-eng install --replace-old`. It takes the old version out, puts this one in, and lists what it took. It leaves each file and each line that is your own. When it cannot install, it puts everything back.
2. Repair what it lists as left for you, by file and line. See that something still runs each command of yours that it names: `check` and `verify` run the tests, types and lint of each package, and not your own scripts. A script folder with tests needs a `package.json` with a name, listed in `workspaces`, or no job runs them.
3. Give `hard-eng.json` what its last lines ask for, such as the exact Dart or Flutter version, and run `.he/hard-eng install` again, which then writes the workflow.
4. Go on with the first steps, from `tools install` through `setup`.
5. Repair the type findings that `setup` told you to repair first, and commit. Only then write down the findings of today: a type finding of `setup` in these counts makes the host refuse the request. From then on only new ones stop a change, but for the two things after this list. `whole` ends with exit 1 when it finds something:

   ```sh
   .he/hard-eng packages refresh
   .he/hard-eng whole
   .he/hard-eng old start
   git add hard-eng.old.json && git commit -m "Old findings"
   ```

6. Run `check`, `verify` and the push of the first steps, and open the pull request. In the rules of the branch on the host, ask for the checks `stage`, `check` and `verify` in place of `hard-eng`.

Two things stop the push of this request also after `old start`, so repair them in it: findings in a workflow of your own that got a new name, because Git sees a new file; and a package whose tests run less than 70% of its lines, when `setup` changed a file of it.

In each other clone, run `.he/hard-eng install` once after the pull: it puts the new hook of Git in place of the old ones. A branch or worktree that still holds the old version can be pushed at all times, because the hook then starts that version.

The agent rules in `.claude/rules/` and `.agents/models.json` came with the old version too and stay. Delete them when you do not use them. `PRODUCT.md` and `DESIGN.md` are your own text and stay.

To go back, revert the merge of this request and put the old check into the branch rules again.

## Settings

`hard-eng.json` is optional, but `hard-eng units` and `hard-eng impact` need it, with `deploy_units`. When it is there, it needs `schema_version`. Each wrong entry is named with what it takes.

```json
{
  "schema_version": 1,
  "base_branch": "develop",
  "environments": ["local", "staging", "production"],
  "screens": {
    "pages": ["apps/web/app"],
    "library": ["packages/ui/src"],
    "apps": [{ "app": "apps/web", "words": ["--start", "bun run start"] }]
  },
  "prepare": ["bun run generate"],
  "prepare_variables": ["API_URL"],
  "flutter": "3.47.9",
  "xcode_settings": ["CODE_SIGNING_ALLOWED=NO"],
  "delivery": [{ "name": "site", "command": ["bun", "run", "live-commit"], "branch": "main" }],
  "deploy_units": [{ "name": "site", "path": "apps/web" }]
}
```

- `environments`: each has its settings that are not secret in `environments/<name>.json`.
- `prepare`: runs on the hosted machine after the packages are installed. `prepare_variables` are repository variables of the host that it gets, never secrets.
- `flutter` or `dart`: the one SDK version of the hosted machine.
- `delivery`: a command that prints `{"status": "passed", "revision": "<full ID of the live commit>"}`, for `hard-eng delivered`.
- `screens.apps`: `"none": "<why>"` in place of `words` for an app with no screen check. While its pages are measured, the browser calls only this machine; `"--open", "api.example.com"` in `words` lets the pages call that host too. The server of the app itself is not held back, so give it test settings.

## A new version

```sh
.he/hard-eng pin move <hard-eng.lock of the release> --into <new folder>   # a worktree with the new version
.he/hard-eng pin --base origin/main                                        # there: what it finds new
```

`.he/hard-eng pin --base origin/main --write` writes down what may count as old. Repair the rest, then commit and open a pull request.

## Everything else

`hard-eng help` lists the commands, `hard-eng read` the guides for agents. What a check stops and lets through stands in the folder `tests/` of this repository, one name for each case. On GitLab, `hard-eng pipeline --write` writes the pipeline.
