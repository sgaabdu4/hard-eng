# Requirements

Each Hard Eng rule is defined once here, under a stable ID. Code, tests, skills and docs name the ID instead of restating the rule. `python3 .hooks/hard-eng.py check` fails on a repeated, unknown or retired ID, a `Proof: check` rule without an enforcing source and a test that name it, a `Proof: guidance` rule without a skill or `AGENTS.md` link, and a definition sentence copied into other Markdown.

A project may add its own rules as `REQ-` IDs in `docs/requirements.md`, in the same format. An ID is a prefix and parts joined by hyphens; each part holds only capital letters and digits. An `HE-` ID has one or more parts, and a `REQ-` ID has two or more. A test names an ID in its name string (JavaScript, Dart) or the first line of its docstring (Python). Never reuse an ID; a retired entry keeps its heading and holds only `Status: Retired — use <ID>`.

## HE-REQUIREMENT-REGISTRY

Every rule has one definition in a requirement registry, under an ID that is never reused. Other files name the ID instead of repeating the rule.

Proof: check

## HE-COVERAGE-MIN

A language package's tests cover at least 70% of its executable lines. The tests gate fails when its coverage report shows less.

Proof: check

## HE-FILE-LENGTH

A handwritten source or test file holds at most 1000 physical lines. A larger file needs an exact, reviewed file-size exception with a reason and evidence.

Proof: check

## HE-PERFORMANCE-SUITE

Each language package runs a performance suite with a real workload, a time budget and a native report. A package without a meaningful workload records a nonblank, reviewed `performance_exception` instead.

Proof: check

## HE-DEBT-SHRINK-ONLY

The install change runs `python3 .hooks/hard-eng.py adopt` to record existing findings in `hard-eng.debt.json`. Before an update's push, `update-pr` runs `adopt --update`: it records rule findings and new lines of gates whose entry, tool pin or named config changed, in a new schedule. CI rescans the update PR and fails any difference. A waiting mark on the base (older `update-pr`) fails the next PR before any gate until it runs `adopt`, owing nothing. Each later PR runs `adopt` and keeps at most each schedule's lines less a tenth per PR since it started, so each batch is gone after 10 PRs; the empty file is deleted until a later install or update. A finding beyond the record, on a line the change adds or edits, or a listed line that is gone fails. Tests, lockfiles, secrets and switched-off checks never carry debt.

Proof: check

## HE-COMMENT-LINES

A source file holds no comment block longer than one line, and no comment holds a `TODO`, `FIXME`, `HACK` or `XXX` marker (the same words inside a string do not count). The changed-file check judges every changed source file. The full check judges every tracked source file and every new one that Git does not ignore, old code too, and the change that installs Hard Eng gets no exemption. Only generated output and `.agents/` are exempt. Fix each case at its cause, then remove the comment; never suppress it.

Proof: check

## HE-NO-SWITCH-OFF

Switch-offs of a check: [switch-offs.md](switch-offs.md).

Proof: check

## HE-NAMED-MARKDOWN

The full check fails a Markdown file that no other file names, old files too. It reads tracked files and new files that Git does not ignore. A file names it when its text holds the file name. The folders that Hard Eng installs are exempt. Some other files need no link, because tools and people open them by a fixed name or path; that list lives only in the `NEEDS_NO_LINK` and `NEEDS_NO_LINK_FOLDERS` constants of `.hooks/whole_project.py`. Name the file where a reader opens it, or delete it. Review, not the check, refuses an excuse for a shortcut inside a named document.

Proof: check

## HE-LIVING-DOCS

The full check fails a core doc for a dead link, a removed name or a starter README. Fix the doc at the cause; there is no waiver.

- Lists = the lists live only in `.hooks/doc_checks.py`: `CORE_NAMES` holds the core doc names, `PLAN_FOLDERS` the plan folders at the repository root, `HISTORY_FOLDERS` the handover, decision record and changelog folders.
- Dead link = the doc links a file the project lacks; links that this branch did not change count too. A listed file is one that Git tracks, or an untracked file that Git does not ignore. A link passes when it leads to:
  - a listed file that is still on disk, or a folder that holds such files at any depth;
  - a submodule, or a symbolic link whose target exists inside the repository;
  - a path that Git ignores.
- Link base = a link that starts with a slash is read from the repository root. A link that leaves the repository fails. A rule file has its own link check (HE-LEAN-RULE-FILES).
- Removed name = the doc names a path that the branch deleted or renamed, as a whole path or a bare file name in backticks. A link counts by the path it leads to from the folder of its doc.
- Not a removed name = a markdown file; a path in a plan folder or dot-folder; a path still on disk; a path that Git ignores; a bare name in backticks for a root file when another folder's file still has that name.
- Git calls = the check reads the changes that the full check already holds. Its only git calls are `git check-ignore`, at most one for each pass: the removed-name pass after a doc names a removed file, the dead-link pass after a link misses.
- Starter README = a README at the repository root, or beside a package manifest, that keeps two or more different lines copied word for word from a starter README. Generic lines (`generic:` in the data) count only when the same README also keeps a line of that starter's own. The lines and the starter versions live only in `.hooks/doc_starters.txt`; a maintainer refreshes the file by hand from the starter packages, and the check needs no network.
- `--new` = a new project drops the README that its starter wrote:
  - the repository held no README of its own: drop it only if it keeps starter lines;
  - the repository held a README of any extension: always drop it, and the project's own README stays.
- Not read = no doc check reads a plan, an ADR, a changelog, a handover or a file in a dot-folder; the Copilot rule file is the one exception.

Proof: check

## HE-UI-SOURCE

The quick check fails a change when its added lines in UI source hold an all-property transition (`transition`/`transition-property: all` or `transition-all`, not `transition: 0.3s`), a colour literal outside a theme/token file (Tailwind arbitrary hex/`rgb`/`hsl`/`oklch` without `var(`; Dart `Color(0x`/`Color.from*`/`Colors.*` except `transparent`; Swift `Color`/`UIColor`/`NSColor` with `red:` or `#colorLiteral(`), an undefined Tailwind v4 `@theme` colour utility (`text-`/`bg-`/`border-`/`ring-`/`fill-`/`stroke-` in markup, class helpers or `@apply` for packages with `@theme` and no `tailwind.config.*`/`@config`/colour `@plugin`), an added `@import` of an existing CSS file outside the app's folder, or an old one that causes an undefined-token or `DESIGN.md` weight finding (one finding at the import replaces them; keep the app's tokens inside the app), a duplicate sibling React `key`, or a `DESIGN.md` `fontWeight` mismatch against `@theme` and loaded `@font-face` weights. UI source = `.css`, `.scss`, `.less`, `.html`, `.vue`, `.svelte`, `.astro`, `.jsx`, `.tsx`, `.js`, `.ts`, `.dart`, `.swift`. Theme/token file = `tailwind.config.*`, a folder named `theme`/`token`/`color`/`colour`/`palette` (singular/plural), or a stem ending in one (`+`-parts checked individually). Tests, generated files, comments and `.hooks/`/`.agents/`/`.claude/` are exempt; the quick check does not flag lines that existed before the change or against the empty tree.

The full check also judges the whole project, old lines included, for UI files inside `ui_paths` in `hard-eng.gates.json`: typed colour, spacing, size, radius or font size (Dart `Color.new(0x`/`Color(0X`, Swift system colour names, stylesheet values, CSS colour names, `@apply`, `style` numbers, Tailwind arbitrary values or undefined Tailwind default palette classes); a base element (`<button`, `<input`, `<select`, `<textarea`, `<dialog` or `createElement`) outside `ui_library`; a component file or stylesheet outside `ui_paths`; a missing, empty, unmatched, outside or all-encompassing `ui_library`; two library parts sharing a fixed-control or layout role (password field, search field, empty state, error message, destructive confirm, page frame, card, list card, form card, list with side panel, detail dialog); a page-made box (background with border-radius, border or box-shadow) or page width limit (`max-width`) outside `ui_library`, or two box definitions with the same painted look anywhere; screen styling outside `ui_library` (a non-token stylesheet or CSS module import, utility classes not defined in stylesheets inside `ui_library`, a `style` prop, or direct Flutter/SwiftUI padding, decoration, shadow or text-style calls); two library parts sharing a root element or role whose set of Tailwind utility classes and lowercase `property:value` declarations from co-located CSS have Jaccard similarity >= 0.6 (intersection over union, minimum 3 tokens each; merge into one part with a variant); a lower atomic layer in `ui_library` importing a higher layer (`atom` < `molecule` < `organism` < `template`); a stale `UI-LIBRARY.md` or empty use line (`python3 .hooks/hard-eng.py ui-library --write`); and `DESIGN.md` front matter missing required groups (`spacing`, `rounded`, `layout` with `content_max`, `list`, `detail`, `form`) or, for Dart or web UI only, differing from token-file colours, lengths and font families (custom-property-only stylesheets, theme/token files and `tailwind.config.*`; never components). Exemptions follow repository facts: generated/vendored files (`.gitattributes`), tests, PDF builders (real PDF import used in code) for raw values and base elements, email templates (`@react-email/`/`mjml` or `email(s)`/`mail(s)` HTML) for base elements, and standalone pages (`<!doctype html` in `.ts`/`.js`) for values matching a token by value (28px = 1.75rem). With empty `ui_paths`, any non-exempt UI file fails with one line; with none, whole-project UI rules skip while quick rules still run. There is no waiver setting.

Proof: check

## HE-NO-TEXT-WALLS

On-screen text comes in short blocks: at most 25 words and 3 sentences in a block, and at most 20 words in a sentence. A project may change these three numbers, and limit the checked folders with `paths` (globs ending in `/**`), in the `text_walls` setting of `hard-eng.gates.json`; no setting names one file. Dates, times, names, amounts and counts stand on their own labelled lines, not inside a sentence; review judges this rule, not the check. A stored free-text field, such as a body or a description, renders only inside the `UserContent` component, or in an element clamped to 2 lines or fewer inside a control that opens the full text. The check sees the clamp and a tap target; review judges that the tap opens the full text. `UserContent` takes expressions only, never literal text. The check reads TSX and JSX files and, for each Flutter package listed in `hard-eng.gates.json`, the Dart files under its `lib/` and its template ARB file. An expression or placeholder counts as one word. A change is judged only on blocks it adds or edits; it is never judged on older blocks it leaves alone. Script (also the `Script` component), style, code and pre elements and structured data (`@context` or `@type`) are not judged; tests, stories, generated files and paths under `.hooks/`, `.agents/` and `.claude/` are exempt. `python3 .hooks/hard-eng.py text-walls` lists every current hit; `text-walls --stdin` judges server-built strings, one JSON string per line, against the three limits. Server-built screen text has a test that pipes it through `text-walls --stdin`.

Proof: check

## HE-UNTRUSTED-JSON

In JavaScript, TypeScript and Deno, parsed JSON has the type `unknown` until code validates it. TypeScript (`tsconfig.json`) and Deno (`deno.json` / `deno.jsonc`) configurations must load the Hard Eng declarations that set this type.

Proof: check

## HE-ADR-SCOPE

A changed, unsuperseded decision record names the paths it governs on an `Applies to:` line. A change that removes the last file under such a path must update or supersede the record.

Proof: check

## HE-OUTPUT-PLAIN

Agent replies, reports, PR texts and other text for people use plain, simplified technical English: one idea per sentence, active voice and common words. Reports state changes, proof and gaps. Text for agents (skills, AGENTS.md, briefs) keeps the Writing Great Skills style.

Proof: guidance

## HE-NO-FOREGROUND-POLL

An agent starts a long job in the background and reads the host's exit notice when the notice comes. While the job runs, the agent does other work that is ready, and it never ends its turn only to wait when other work is ready. No hook checks those two sentences. The agent never waits in a foreground sleep loop or a long foreground sleep, and in Claude Code and Antigravity a hook enforces that part. The hook denies a foreground shell command of the main session that holds a `while` or `until` loop and a sleep of at least 1 second, or sleeps that add up to at least 30 seconds. The hook ignores comments. It also ignores text in quotes and heredoc bodies, with three exceptions: the text counts when `sh`, `bash`, `zsh`, `python`, `perl`, `ruby`, `node` or `ssh` runs it, when `eval` runs quoted text, or when double-quoted text holds a command substitution. A subagent may wait in the foreground, because nothing watches its background job after its turn ends. Codex has no such hook: it returns a long command early and waits on that command's session, not on a sleep loop.

Proof: check

## HE-REAL-APP-PREVIEW

A proposed change to a screen that exists is shown as before and after captures of the real app, rendered in an isolated checkout, never as a hand-made mock. In Claude Code, a hook adds this note to every Artifact publish or quickstart call; the call always proceeds, because an artifact can be the right way to show other things. Codex has no Artifact tool.

Proof: check

## HE-HOT-PATH

Code must not build a constant regex inside a function (outside `LazyLock` or `OnceLock` in Rust), allocate an array of booleans, read whole rows or entities (`SELECT *`, an ORM query without a column list), add an in-process cache, await inside a loop, await independent calls in sequence, parse the same URL on each loop pass, build a set or map from the same input on each loop pass, use a JSON column (Postgres `auth.jwt()` reads are excluded), call bare `auth.uid()`, `auth.jwt()` or `auth.role()` inside a Postgres `CREATE POLICY` without `(SELECT ...)` caching, or defer work to the next tick or frame. The deferral rule refuses JavaScript and TypeScript `setTimeout` with no delay or under 17 ms, `setImmediate`, `requestAnimationFrame`, `requestIdleCallback`, `queueMicrotask`, `process.nextTick`, `Promise.resolve().then(…)`, `await Promise.resolve()` and `await null`, and Dart `scheduleMicrotask`, `Timer.run`, the `Future(…)` constructor, `Future.microtask`, `await null`, and `Timer` or `Future.delayed` with a delay under 17 ms; fix the order of events at its cause. Flutter frame calls (`addPostFrameCallback` and its kin) fail in the `avoid_frame_deferral` rule of the flutter_skill_lints plugin, which every Flutter package must list in its `analysis_options.yaml`; that finding is never debt either. Every Semgrep `security` gate runs these rules on the whole repository, so old code fails too; only an install or Hard Eng update can record them as debt, except the deferral findings, which are never debt. Each rule skips the shapes that need the slow form, such as calls on one database session, async streams, worker loops and loops that stop early; generated and vendored files are not scanned. When Semgrep can parse only part of a file, the gate scans the parsed part and prints the lines it skipped, and it fails when the text around a skipped part holds a deferral call; every other scan error fails. `python3 .hooks/hard-eng.py hot-paths` lists the findings.

Proof: check

## HE-YAGNI

Add a file, dependency, abstraction, configuration or stored state only for a current agreed requirement that existing code or a direct command cannot meet. Content that operators own and will change or repeat (message text, dates, send windows, prices, audiences) is a current requirement for stored data, not code; when unclear, ask whether the task is one-time.

Proof: guidance

## HE-PR-COMMITS

A PR holds at most 100 commits; GitHub can refuse to rebase a longer one. `ship` refuses a PR above the cap, and every `check` except `--quick` warns from 80. Above the cap, move the oldest finished commits to a branch and PR of their own. Merge it, then rebase the rest onto the base. Or join neighbour commits on the same base commit; `git diff <old head> <new head>` must then print nothing. Push the joined branch with `--force-with-lease`, and never pull the old commits back in. Only `ship` applies the cap: the Hard Eng update PR and a PR into a branch other than `shipping.base` never reach it.

Proof: check

## HE-SOURCE-COVERAGE

A plan may use material that the user gave, such as a call record, documents or sheets. Material from another party that the user pastes into the chat is a source too. The client is the party that the work is for, when that party is not the user. The `Sources:` line names each source. For each source that you read in full, write "read in full". If you cannot read a part, name that part in the entry of its source on the `Sources:` line. Also name it in Blockers and set `Handoff: Clarification`. After the user excludes the part, add `excluded by the user`, then the user's own sentence that excludes it, copied exactly, in double quotes, from the user's message in the current session. For a short answer such as `yes`, write your question too: `excluded by the user, asked "<your question>", the user said "yes"`. When the user decided it in another place, ask the user to confirm it in the current session first. A coordinator that runs builders may exclude a part, or put a row off, under the person's standing words: write `excluded by the coordinator — Authority: "<the words>" (<place>)`, or `Later — coordinator — Authority: "<the words>" (<place>)`. Copy the words exactly from `AGENTS.md`, `AGENTS.override.md` or a decision record in `docs/adr/`. The `Sources + coverage` section has one row for each item that the sources name. An item is a person or role, team, screen, rule or requested outcome. Build the rows from the sources themselves, not from your notes or summaries of them.

Each row has one of four statuses. An `In scope` row copies exact words from one line of Acceptance + steps. That line names the item and proves its behavior. A `Later` row names who decided and the place of that decision. Write the word `client` or `user`, then a comma and the place. The name of the person can follow the word in brackets. For a `Later` row, the client decides, or the user when the work is for the user. A coordinator that puts a row off under the person's standing words uses the `Later — coordinator — Authority:` form above. A `Proposal` row holds a rule, a limit or an exclusion that no source decides. It is your idea, or a choice that the user makes for the work of a client. It needs a yes from the user or the client. After the yes, add who answered and the place of the answer. An `Open` row holds a question for the client or the user. Write each open question and each proposal with no answer in Blockers, in the words of its row, and ask the user. The plan is not Ready before the answers. A proposal with a yes stays a `Proposal` row. After a no, or after the answer to an open question, give the row the status that the answer decides.

An acceptance line built on a rule names, in its own text, the place in the sources that states the rule. If no source states it, the rule is a `Proposal` row, and the acceptance line names the item of that row. Never show your own rule as a rule of the client.

A second reader is required before Ready for more than one source, and for one large source such as a call record or a long document. Start a reader and give it only the sources and the plan, not your notes and not this conversation. It lists each item that the plan lacks, each row with a wrong status and each acceptance line whose rule no source states. Repair each one. Then write what the reader found on the `Reviewer:` line. If no reader can start, set `Reviewer: Pending`, write that in Blockers and set `Handoff: Clarification`. Do not write `N/A` then, and do not write a result that no reader gave.

The `Deliverables:` line names each thing that you make for the client outside the repository, such as a walkthrough video, or `None`. Do not make one while a row is `Open` or a `Proposal` has no answer.

Do not tell the user that the plan covers the sources while a row is `Open`, a `Proposal` has no answer or a required second reader has not run. The Participation rules of the [workflow](workflow.md#participation) say what follows when such a claim is later shown false.

When the request is the only source, write `Sources: N/A — reason`, with no `Reviewer:` line and no rows. The `Deliverables:` line can stay. The check reads only the form. It cannot prove that the rows are complete or true.

Proof: check

## HE-REAL-SERVICE-RUN

An outside service is a separate program outside the project's code, reached over a network or through a client program such as a vendor CLI. Examples are a hosted database, payment provider, message service, public data API and the project's own hosted backend. Local file tools (compiler, test runner, local Git) are not outside services. A local database server that tests start is a test copy, not the real service: run against the deployed app's test or staging project. Fakes can share the code's wrong assumption, so tests pass while the real service fails.

A change can add or change a call to an outside service, or the code that builds its request or reads its reply. Before the plan is Complete, run the journey through each changed call one time against the real service. Do the run with a one-time command or by hand. Do not add it to the test suite. Run a write as the code runs it: the same order, and the same transaction if the code uses one. Compare the reply with the fake, for each field that the project's code reads. A field also counts as read when other code of the project reads it after the reply is passed on. If the project's code stores the reply whole, or sends it whole to a place outside the project, each field counts as read. Among the fields that are read, find the ones that the service sets by itself, the ones that are empty in the reply, and the ones that the fake has and the reply lacks. If the reply differs from the fake in a field that is read, correct the fake in the same change. A field that no code of the project reads can stay out of the fake.

The changed code can also handle a refusal that it tells apart by its error, such as a duplicate record or a missing record. Cause each such refusal one time in the real run, with test records only. Compare which call the service refuses, and its error, with the fake: a service can accept a wrong write and refuse later, when the transaction commits. If they differ, correct the fake in the same change. Do not cause a refusal that can harm other users of the account, such as a rate limit.

Use only a test account, a sandbox or a staging project that the user or the project's rules name for tests. A key in a file outside `environments/` is not an approval. A test project that a file in `environments/` names counts as approved, with the keys in that file. The files `local.json`, `production.json`, `prod.json` and `live.json`, and any file that points at production, give no approval. Never run a changed call against a production account or production data. Send a write only to test records and test recipients. Run a payment only in the test mode of the provider. A call that only reads public data, such as a currency rate, needs no test account. After the run, delete the records that the run made, unless the user said to keep them.

The Verification section of the plan has one `Real service:` line, in one of three forms:

- `Required — <service>: <the calls that will run>` is valid until Complete.
- `Passed — <service>: <what ran and what the service returned>` records the run. Say there if the reply matched the fake in the fields that count as read. Name each refusal that you caused. Name each handled refusal that you did not cause, with the reason.
- `N/A — <reason>` is for a change that calls no outside service, or for a skip that the user decided, as below.

A run on a fake, a mock, a stub, a test double or an in-memory copy is not a real run. Such a run is not a reason for `N/A`. A run after the release is too late. Do not plan the real run for after a merge, deploy or release. If you have no approved test account, keep the line `Required`, set the plan to Draft with that blocker and ask the user. Only the user can decide to skip the real run: write `N/A — user, this session: <reason>, "<the user's own sentence from the current session that decides the skip>"`. For a short answer such as `yes`, write your question too: `N/A — user, this session: <reason>, asked "<your question>", the user said "yes"`. When the user decided it in another place, ask the user to confirm it in the current session first. The user cannot skip a service that has a test project in `environments/`.

Names in `environments/` show that a test project exists. Each `.json` file there is a test project file, except `local`, `production`, `prod`, `live`, `schema` and `*.schema`. In a test project file, each top-level key that holds an object with at least one non-empty value is a name, such as the service key `supabase`. The file's own name, such as `staging`, is not a name. Run the calls in the test project that such a file names. The check treats `production.json`, `prod.json` and `live.json` as production files, not test projects. Never run the calls against production. If another file in `environments/` points at production, rename it to `production.json`. If `production.json` exists, merge the file into it. Update each place that reads the old file name. The full `check` and `ship` refuse an `N/A — user` line whose text holds one of these names, in upper or lower case, also inside the user's quoted sentence. The full `check` reads only the plan files that the change adds or edits. The quick check does not read these names. The check matches whole words only: `supabase-db` and `supabase_db` do not match the name `supabase`. Never remove a name to skip a service that has a test project.

An `N/A — user` reason that puts the run off is also wrong. The plan check does not catch it, but `ship` refuses it after the merge. Examples are "after the deploy", "post-deploy", "once it is live" and "later". `ship` reads the plan on the base branch at `--stage delivered`, at the end of `--stage merge` and at `--stage cleanup`. If `ship` refuses, run the calls now in an approved test project. If you have none, ask the user. Never use production. After the run, change the line to `Passed — <service>: <what ran and what the service returned>`. If the user skips it again, write the `N/A — user, this session:` line above, with the user's own sentence; the reason must not put the run off. Merge that plan change into the base branch through a PR. After the plan PR merges, run `ship` again for the PR it refused. If `--stage merge` refused, the merge is already done: use `--stage delivered`. Otherwise run the stage that refused.

The checks read only the line's form, the test project names and the reason words. They cannot prove that the run happened or that no outside service is called. A small change has no plan, so it has no `Real service:` line. The rule still applies: run the journey through each changed call one time against the real service, and tell the user what it returned.

Proof: check

## HE-SEND-LIMIT

Unattended code is code that can run again without a person starting each run: a timed job, queue worker, webhook handler, alarm or retry that continues after the person's request ends. A send is a message to a person (email, SMS, chat, push, page or new issue) or a call the provider bills or counts against a quota.

Unattended code that can send has a limit: a maximum number of sends for each period. A send that answers one outside event, such as one receipt for each payment, can use one send for each event ID instead of the maximum. This is allowed only when the ID stays the same each time the code runs again for the same event. The count lives outside the run, so the limit holds also when each run fails. An alarm sends one time for a fault, not one time for each failed run. It sends again only after the fault clears or after a set wait, and never more than the maximum for each period. For a change to unattended code or to what starts it, follow the failure path to each send, also to a send in code that the change did not touch.

Test data and staging data cause no real send through an account that a production app uses. They never reach a real person whom the user or the project's rules did not name as a test recipient. Use the capture mode or the sandbox mode of the provider, or an account that no production app shares. A message to a made-up address still counts against the limit of the account that sends it.

An agent that sends messages itself, not through unattended code, also stays under the send limit of the project and of the provider. Send a message to more than one person only through the project's own send path, never through a desktop or personal message app. A live row is a row in a deployed project that real users or other people use. Test records that your own run made in a test project are not live rows. Change more than one live row only with `python3 .hooks/hard-eng.py live-change --ids <file> --snapshot <command> --apply <command>`. The ID file has one row ID on each line. The snapshot command prints, as JSON, every row that the change could reach, not only the listed rows: a list of rows, or an object keyed by ID. In a list, the ID field is `$id` or `id`; for another name, pass `--key`. Each command runs with no shell, so put pipes, redirects and variables in a script file. First run it without `--yes`: it takes the snapshot, prints the listed rows and the command, and does not apply the change. Check the listed rows. Then run it again with `--yes`: it applies the change and takes a second snapshot, even if the apply command fails. It fails if the apply command failed or a row outside the list changed. On a failure, it prints the old value of each changed row and exits 1. A row outside the list can be changed by your command or by a person. Check each one against your command. Put back each outside row that your command changed. Use `live-change` again to do it. The `--yes` run takes its own snapshot before it applies the change. If the second snapshot fails, it prints the path of the first snapshot from the `--yes` run. Put the rows back from that file, not from the dry-run file. Never change live rows with a script that clicks through a screen.

Proof: guidance

## HE-SLOWNESS-BUG

Slowness is a bug. Stop a dragging build, test, check or script instead of waiting it out. Inspect logs and timings, isolate the bottleneck and fix it before rerunning. Record reusable findings in the existing plan, ADR or rule owner, never a new notes file.

Proof: guidance

## HE-TEST-SETUP-ONCE

Tests set up a costly thing once for the whole run and share it: a tool install, a browser download, a build, a container or a seeded database. A test function that needs its own copy has a name that says why, such as `test_each_run_starts_from_an_empty_database`.

Hard Eng measures the disk space that the tests leave in their temporary folders. It does this on a tests gate whose command has the exact word `pytest`, such as `uv run pytest` or `python -m pytest`; a path such as `.venv/bin/pytest` is not measured. It reads no test names, and a container or a database outside the temporary folder is not measured. It adds `--basetemp` with a folder that the gate owns. A command that already names its own `--basetemp` folder keeps it, and that folder is not measured. After the tests pass, the gate measures its folder once. Each run of the gate, and each part of a gate split into parts, has its own folder and its own limit. Over 2048 MB, the gate fails and names up to 5 large folders. The list of names leaves out a folder when one child folder holds 90% or more of its size, so the list names the copy itself, not only its parents; the size of that folder still counts in the total. A tests gate may set a smaller limit with the whole number `temp_budget_mb` (1 to 2048): the gate then fails above that number of MB. Check refuses the key on any other gate. Other test runners are not measured.

`ship --stage cleanup` also removes old pytest run folders: each `pytest-of-<account>/pytest-*` folder in the system temporary folder whose `.lock` file is gone or names a finished process. The account is the name pytest uses (`getpass.getuser()`). Cleanup also reads `pytest-of-unknown`, which pytest uses when it cannot read the name or cannot make its own folder. A lock it cannot read counts as a live run. Cleanup makes a read-only part of an old folder writable to remove it, and reports only the folders that are gone.

Proof: check

## HE-ENV-CONFIG

Declared per-environment config: [env-config.md](env-config.md).

Proof: check

## HE-LEAN-RULE-FILES

A rule file is an `AGENTS.md`, `AGENTS.override.md` or `CLAUDE.md` in any folder outside the folders that Hard Eng installs. Agents load it whole into every session, so it holds the rules for every task and one route for each topic: when to read it, and a link to the file that holds the detail. Sizes are the bytes on disk. A rule file that is a symbolic link counts the bytes of the file it leads to, and fails when it leads to no file that Git lists. A link to a folder of the repository that holds a rule file fails, because that file loads through the link and nothing measures it there. The full check fails a rule file whose own text holds more than 8,000 bytes. The one block between the `hard-eng` markers that Hard Eng writes at the start of the root `AGENTS.md` or `AGENTS.override.md` does not count; no other block counts out, and a block over 8,000 bytes fails. It fails the files that Codex loads together for a folder when they hold more than 32,768 bytes, because Codex drops the rest without a message: for each folder from the root down, that is the `AGENTS.override.md` when there is one and else the `AGENTS.md`, each counted whole with that block. It fails a link in the own text, or a reference definition line, that starts with `/` (also as `//`, or percent-encoded) or is a `file:` link, or whose real path is outside the repository, or leads to no tracked file, no new file that Git does not ignore and no folder of one; the repository folder itself passes. A label may hold one level of square brackets or an image, and the destination of both counts. A fence may be indented by any number of spaces. A path that is not found as written is tried once more percent-decoded. URL schemes match in any letter case. Review, not the check, judges whether an inline rule applies to every task, and how large a linked file may be. How to write and split one: [rule-file.md](../../writing-great-skills/references/rule-file.md).

Proof: check
