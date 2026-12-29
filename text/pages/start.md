# Start

An empty folder, or a project for GitHub with no commit yet: run `hard-eng new`, and nothing else of this page. "Install" means the whole start there, and the page of Hard Eng tells the person so: a **private** repository on GitHub with one commit of Hard Eng's own files, and the rules of its branch where the plan of the person has them. It needs `gh`, signed in. Nothing is public, and no file of the person leaves the machine. Take `hard-eng new --local` only when the person said that they want no GitHub.

Else, for a project on GitHub or GitLab, in its top folder, with no open change. A project with `.hooks/hard-eng.py` has the older version: read `hard-eng read move` first.

1. Install the packages of the project first, for example with `bun install`. A script such as `prepare` can set the folder of the Git hooks, and `install` writes the push hook into the folder that is set at that moment.

2. Put Hard Eng in, on a branch of its own:

   ```sh
   git fetch origin && git remote set-head origin --auto   # Git then knows the default branch
   git switch -c hard-eng
   hard-eng install                                        # .he/, the hooks, the workflow, a block in AGENTS.md
   .he/hard-eng tools install                              # the pinned tools, about a minute
   git add .he <each file that install lists> && git commit -m "Hard Eng"
   .he/hard-eng setup                                      # a commit of its own, when the project needs one
   ```

   `.git/hooks/pre-push` cannot be committed: each other clone runs `.he/hard-eng install` once. When the hook folder is part of the repository, such as `.githooks`, commit the `pre-push` in it. Else a push from another clone runs no check.

3. Has the project code from before? Repair the type findings that `setup` names, and commit. Then write the rest down one time, so that only new findings stop a change. `whole` ends with exit 1 when it finds something. When nothing is old, `old start` says so and writes no file:

   ```sh
   .he/hard-eng packages refresh
   .he/hard-eng whole
   .he/hard-eng old start
   git add hard-eng.old.json && git commit -m "Old findings"
   ```

   Two things stop a push also after `old start`, so repair them:
   - findings in a workflow of your own that you rename, because Git sees a new file;
   - a package whose tests run less than 70% of its lines, when `setup` changed a file of it.

   A Flutter version or the start command of a web app goes into `hard-eng.json`: read `hard-eng read settings`. Then run `.he/hard-eng install` again, and commit.

4. Check, test and push. `origin/main` stands for the base branch of the project:

   ```sh
   .he/hard-eng check --base origin/main
   .he/hard-eng verify --base origin/main
   git push -u origin HEAD
   ```

5. Open a pull request. Its checks `stage`, `check` and `verify` come from the workflow. `.he/hard-eng branch-rules --repo <owner>/<name>` says how GitHub asks for them before a merge.

When something is missing, the command names its next step.

On GitLab `install` writes `.he/gitlab-ci.yml`, and your own `.gitlab-ci.yml` includes it: `install` names the lines. When the address of the project does not say GitLab, put an empty `.gitlab-ci.yml` there first. A project that changes its host takes out what `install` wrote for the old one first: `.github/workflows/ci.yml`, or `.gitlab-ci.yml`, `.he/gitlab-ci.yml` and `.he/gitlab.sh`. A pipeline that you start by hand or on a schedule, as to deploy again, judges what came after the last commit of the branch that passed. There is no `stage`, and `branch-rules`, `decide` and `merge` take `--gitlab <address>` and the token in `GITLAB_TOKEN`.
