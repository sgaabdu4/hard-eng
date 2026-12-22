# Result store limits

## Open work

| Platform | Work and required proof |
|---|---|
| macOS | Implement a memory reader and prove the machine and process readings, group survival and concurrent starts on a Mac. The owner must approve a waiting outcome first. The Mac currently has no test queue, lock or load check. |

## Limits

- If the input digest cannot be computed, jobs that need it stay owed until the reported cause is fixed, for example by moving the records folder outside the project.

- The key reads a linked `package.json`, `tsconfig.json`, `jsconfig.json`, `bunfig.toml` or `.env*` file when the link ends in a regular file of the repository. A linked `tsconfig.json` or `jsconfig.json` that has an `extends` counts as a settings fault. Use a regular file there.

- The key and the type job follow `extends` with the same code. Both accept only one relative path to a regular project file outside `.git`. When a folder or link has the same name as the settings file, write `.json`. A project that takes its compiler settings from a package must name the file by a relative path, also into `node_modules`. With a package path the type job fails and the jobs stay owed. An installed settings file that a package names in its `extends` and that itself extends a package is refused too, and the printed step then applies to that installed file. A later version may ask the compiler for the effective settings in place of a model.

- A settings fault refuses all jobs of a run when it is in the `tsconfig.json` of a picked package, in the `extends` chain of that file, or in the `package.json` of the project root, of a picked package or of a workspace dependency of one. The next two points name more refusals. A fault in any other `tsconfig.json`, `jsconfig.json` or `package.json` makes the test and coverage jobs run again in each `verify`. That includes a file in a test fixture or in a folder inside a package, the `tsconfig.json` of the project root, and the `tsconfig.json` of a package that is not picked. An installed `package.json` is not judged. A settings file that a picked package names in `references` is judged by the type job, and a fault there fails that job. The pass line names the file and the step when the result store is on. An installed file cannot be repaired for long, so its package must change.

- The package graph reads the `package.json` of the project root and of each workspace package as strict JSON. So a comment, a trailing comma or any syntax fault there refuses all jobs, also in a package that is not picked. A name that stands two times, U+2028 and U+2029 are no syntax fault for that reader, so the point above decides them. A dependency value that is a path must end in a workspace package. Any other path value, and each value that itself starts with `/` or `~/`, refuses all jobs, also in a package that is not picked. The program reads a dependency value as a path after `file:` or `link:`, and also when the value, or the rest of it after `workspace:`, starts with `.`, `/` or `~/`. Spaces before the value do not count.

- A `package.json` or `bunfig.toml` that is not a regular file, such as a folder or a link to one, refuses all jobs when it lies in or above the folder of a changed JavaScript or TypeScript file, of a package whose tests run, or of a workspace dependency of that package. That holds also in a test fixture.

- The package graph follows a dependency by its name, by a path value, by an `npm:` alias, and by a `workspace:` value that holds a name and an `@`. It also reads the `catalog`, `catalogs`, `overrides` and `resolutions` fields of the project root. It compares no versions, so it can pick a package that uses the registry version.

- A catalog value that a dependency uses is judged like a value in that dependency, but its path starts at the project root. A dependency whose `catalog:` value has no entry gets no link and no refusal by that value, because the package tool decides that case. An entry with a plain path after `workspace:`, such as `workspace:packages/shared`, refuses all jobs when a dependency uses it, but the pinned Bun links it.

- A change in a workspace package that an `overrides` or `resolutions` entry of the project root names, by its key or by its value, picks every workspace package. An entry adds nothing only when its key and its value are both in this closed list. The key is a package name of lower case letters, digits, `-`, `_` and `.`, with or without a scope, that is no workspace package and no second name of one. Parents before it end with `/` or `>`, `**/` counts as a parent, and a name can have `@` and a range after it. The value is a range, a tag of letters, digits, `-` and `_` that starts with a letter, or `npm:` with such a package name, and `@` with a range or a tag can follow it. A tag that is the name of a workspace package is not in the list. A `$name` or a `catalog:` value counts as the value that it stands for. With each other entry, a change in any workspace package picks every workspace package.

- A range in that list has at most three parts of digits, `*` or `x`, and can have a sign before it and a label such as `-beta.1` after it. One space or ` || ` stands between two of them. Any other form, such as `1.0.0 - 2.0.0`, is not in the list.

- A path in `overrides` or `resolutions`, and all the text after `workspace:` there, starts at the project root. It names a workspace package only when no step goes above the root, the place exists, and it lies in a workspace package or in a folder above one. Each other path is not in the list above, also a path to a folder with no workspace package.

- A package can import a dependency that only the `package.json` of the project root states. The package graph gives no link for such a dependency, also when it is a workspace package.

- The package graph does not read the `package.json` of an installed package, so it does not see a workspace package that an installed package depends on.

- No test changes a settings file that Git ignores during a run that a settings fault refuses.

- The compiler also reads a `package.json` in a folder inside a package when the package compiles a file in that folder. The type job then uses what the compiler reads, also when that file is not in the plain form. The key holds the file, so a change of it runs the type job again.

- A settings file must be plain JSON: double quotes, standard escapes and numbers, and no name two times in one object. Comments and trailing commas are accepted in a `tsconfig.json`, in a `jsconfig.json`, in a file of an `extends` chain, and in a `package.json` that is neither at the project root nor of a workspace package. The characters U+2028 and U+2029 are not accepted in it, because the tools end a line comment there and the parser of the program does not. Bun accepts more forms. The program refuses those, because the tools can read them in different ways.

- Each text in a `tsconfig.json` or `jsconfig.json` of the repository, and in each file of its `extends` chain, must be a path inside the repository and outside `.git`, except for the names in the table of `src/tsc.rs`. So a text that is no path but looks like one, such as a value that starts with `/`, is a fault too. In an installed settings file this rule holds only for `baseUrl` and `paths`. No path in a `package.json` is judged.

- The key promises the files of the repository and the pinned tools. A file outside the repository or in `.git` is state of the machine, like the clock or the network. A stored result of the test or type job, or a kept record of the type job, can still be used after such a file is added or changed, by any route. The routes found are a `baseUrl` with a bare import that holds `..`, a `paths` target with `*` and an import that holds `..`, a path field of a `package.json` such as `main` or `module`, and code that opens a file by its path. A run in CI uses no stored test result.

- The program judges a settings file by its exact name. A disk that ignores letter case can also open `Tsconfig.json`. That is not checked, and a job on macOS must show it.

- The package graph refuses a package behind a folder link, so the program takes no package settings through such a link. Only the shapes on Linux were tried.

- Each run reads every installed `tsconfig.json` and `jsconfig.json` one time. With 1,000 of them in 50,000 installed files, a settled `check` or `verify` of a debug build took 20 to 60 ms longer.

- If a run stops after both the test and coverage jobs fail, the end line counts coverage as failed where a normal run reports `needs-job js-test`.

- A file, path or test name containing the word `pass` or `allow` can put that word in a finding or command while jobs are still owed.

- If Bun writes invalid JUnit XML, the test record says failure even though the run needs to be repeated.

- The debug gate checks data folder lookups in the program and its tool children. It cannot detect direct file access, lookups by the test helper `bun_dir()`, or lookups by a program that a test starts with a cleared environment.

- Tree hashing requires advisory file locks in the temporary folder. If the filesystem does not support them, the hash fails. After 10,000 guard losses in one attempt to hash a tree, the program stops and reports the last cause. Each hash locks a guard file beside its temporary Git index. Git can replace the index while the guard stays locked. On return or error the program removes the index, Git lock and guard. On Linux, hang-up, interrupt and termination signals ignored at startup stay ignored when the program can read their mask from `/proc/self/status`. A missing or invalid mask leaves forwarding on for all three. On macOS the program replaces even inherited ignores for hang-up, interrupt and termination. It installs the handlers at the first tree hash or the first booked tool start, whichever comes first. For signals it handles, the program forwards the signal to running Git commands and finishes cleanup before taking the default action. A forced kill can leave files behind. The first hash in the next process scans the same temporary folder once and removes a copy only if it can lock its guard. This works across PID namespaces on filesystems with shared advisory locks. Cleanup is best effort and leaves older copies without guards alone.

- Linux verification at 50,000 installed files varied with load. On eight CPUs the initial one-minute load averages across builds ranged from 6.91 to 13.44. Four workers at load 8.36 took 87.785 ms median and 123.168 ms worst. Eight workers at load 6.91 took 89.456 ms median and 119.458 ms worst. Both medians met 100 ms. In the interleaved repeat at load 15.32 to 14.86, four workers took 140.557 ms median and 167.199 ms worst. Eight took 104.212 ms median and 160.979 ms worst. Neither measure met 100 ms on that repeat. The [parallel directory trial](proofs/step-1b.md#parallel-directory-trial) met both targets at load 9.42 in the standard 50,000-file fixture. Its 200,000-file runs all exceeded 100 ms. The same timing under heavier load remains unproven.

- The inspection graph keeps whole package jobs. A runtime reader of another package must declare that dependency. An imported file can also be read through a worker, preload or file operation that leaves no import edge.
- The production readers require a run for each discovered test file and coverage records for changed sources with code. They cannot detect an omitted case inside a file when all declared counts still match, or an omitted record for an unchanged source. SARIF has no production consumer.

- A new test can use more memory than any previous run. Its tree can pass its reservation before the next sample. The sampler waits 2 ms between reads. Scheduling, reading process data and writing the table can delay a correction, and a short peak between reads can go unseen.

- Storage stays off for files under a nested `pubspec.yaml` or `.dart_tool/package_config.json` inside the app or an external root. This includes workspace members, nested path dependencies and even excluded Dart files under the app. The app and nested package can resolve the same name differently. A package beside the app in the same repository can be stored and reused. Editing it invalidates the pass.

- A mixed app with `package.json` follows the TypeScript rules. A linked package root, options above the repository, an unresolved or circular include, merged settings or an active analyzer plugin prevents reuse. The analyzer resolves plugin dependencies in a separate package under its analysis cache. The app key does not cover that package. Before saving a report the program follows directives from app Dart sources through package and relative references regardless of the target's extension. A path outside the named roots or a directive the parser cannot read prevents storage. The separate inspection graph chooses files to parse by extension and can miss a further import inside a file with another extension. CI must provide the SDK and resolved packages. The repository workflow currently exercises the TypeScript fixture.

- Digest reuse assumes the filesystem updates change time on writes, with clock resolution of one second or finer. A zero change time forces a full read. A filesystem reporting a fixed positive change time or a coarser clock could hide a same-size edit with restored modification time. The tests cover the one-second boundary, a missing change time and edits that restore modification time on Linux.
- A writer with access to the store can forge both an entry and its manifest. Digests detect damage but provide no proof of who wrote them.
- A test or build macro can read data outside the repository without listing it as a coverage source. Those reads, Git metadata, the network, the clock and randomness remain outside the key. A reported source outside the named files prevents storage.
- Case-insensitive filesystems are unverified. The Linux probes use distinct path names and do not exercise names that resolve to the same file when case is ignored.
- Host locale changes are unverified. The probes ran under one locale and the key has no separate host locale field.
- Timing can change a test result for the same key. Three UI cases each passed all 20 isolated file runs. In 10 full runs, automatic opening failed 0 times, opening a selected row failed once and displaying marks failed twice. Eight full runs passed. Delaying a lazy import by 45 ms reproduced the original missing file-read assertion in each case. A hit skips execution, so the program can observe a conflicting result for a stored pass only on a forced run.
- A subfolder project pays for checking sibling folders in the same repository. A sibling virtual environment linking `tools/.venv/bin/python` to the system interpreter disables test reuse. A sibling hoisted install linking `web/node_modules/.bin/tool` into its packages can reuse results because the repository walk covers the target. The record names the link even when the test never uses that sibling. Narrowing the set of files requires proof of which files the tests can read.
- If the declared workspace directory itself is a symlink, package discovery can fail to identify the dependency. In that case tests run without storage. An installed link to a regular workspace directory inside the repository can still hit.
- LCOV has a terminator per source and no whole-stream footer. A caller without an expected source list cannot detect removal of an entire final record from LCOV alone. Changed-line cover treats an unlisted changed source as unloaded. A build can prove it has no code only for the ordinary rule. Files with a lone CR, U+2028 or U+2029 always need line data.
- A run that calls a workflow by a branch or a tag does not cover; the job runs again.
- For a job that depends on the tree alone, a run on the same tree can cover when a matching open request is present and both scopes hold the job scope, also when it ran for a closed request with another base branch or base commit. A job that depends on the diff refuses.
- A whole older review history that carries its own digest reads as valid, because the stored form does not name the commit that it belongs to; the code that stores a history must bind it to its head.
- The digest of a stored review history shows damage but does not prove who wrote it, so a writer can store another valid history with a new digest.
- A direct `serde_json::from_str` of a review value returns the library's error type, and for text after the JSON value it gives the library's own message, so a reader must use `from_json`.
- `BadShape`, `BadPath`, `BadText` and `HistoryDamaged` each mean that a stored review history cannot be used, so a reader that handles only `HistoryDamaged` misses the other three.
- `BadShape` does not name the field that is wrong, and `BadPath` does not name the file.
- The stored review history has no version, so a later change of a stored field makes each older stored history unreadable.
- A review file name with a character outside the closed path set is refused, and one such name among the changed files stops the whole decision, until a reader encodes the name; no code does that yet.
- A claim, a trigger, a remedy or a reason with no ASCII letter or digit is refused, so a finding written only in another script cannot be recorded.
- The review decision trusts the file states and the changed lines that its caller gives; a file wrongly marked as left is not counted as a repeated file, and its findings with a line count as base.
- A row with a source that is not known and a fix path that never changed does not report `FixNeverChanged`. It shows in the next run, after the source is known.
- The same holds behind a commit with another parent or more than one parent, and for an old test of a new row, which reports `TestNotNew` first.
- A test whose name holds a character outside printable ASCII cannot be named in a regression row. Rename the test.
- An old test whose body is rewritten in place, with an unchanged row, is still `Settled`.
- The `Debug` text of a criteria `Proof` and the accessors of `Header` and `Row` give told text. The slice that prints decides what it shows.
- When a key of a criteria file is repeated (`proof`, `fixes`, `same_cause`, `id`), two faults can carry the same index. A printer never keys a fault by its place alone.
- One rule removal in `src/criteria.rs` is caught by no test: the return guard of `Walk::text`. The guard has no reachable effect, because each fault that it guards already makes the row faulty or takes the header away. 36,504 generated files read the same with and without it.
- The reverse property test of `%` in `tests/forms.rs` does not mix `%` with `.` or `/` in one text. Separate tests cover them.
- `src/git.rs` and `src/tools.rs` check tool output and the tool lock with forms of their own, which are not the same as the owner in `src/forms.rs`.
- `is_key` in `src/store.rs` is a copy of the digest form in `src/forms.rs`. A later slice moves it.
- No command calls the batch decision in `src/batch.rs` or its reader in `src/batch_git.rs` yet. The reader makes the joins. The program that calls it must check each joined tree, store the results and answer for the pass of each member.
- In the batch decision, a job name such as `test (ubuntu)` does not follow the name form, so the reader must give a job a name in that form.
- The joins of a batch need Git 2.45 or later. With an older Git the reader refuses the first join.
- The reads and joins of a batch use no setting or attribute file of the clone, the person or the machine. A merge driver that only the clone has does not run, so a file that needs it can be a conflict in the batch and none in the clone.
- A `.gitattributes` file inside the tree that a member joins takes part in the join, with the built-in merge drivers of Git only, as on the host.
- To find the objects of the clone, the batch reader lets Git read the settings of the clone, the person and the machine. When Git refuses the repository there, the reader refuses the batch with one fault, and it does not give the reason of Git.
- When one branch moved a file and both branches changed its text, Git names the conflict only by the new name. If the other branch lists only the old name, the batch answer is `OneOf` for every possible cause. The same is true for each path that Git names and no other member or base move lists, so the answer can also name a member that has no part in the conflict.
- The reader of a batch tells every fault of the given commits at once, but a join that Git cannot make stops it at that join.
- A member with more than one merge base with the base commit is refused. In a clone without the whole history, a member is refused with "git cannot read every commit and tree" when Git must read a commit that the clone does not have. This is also so when the history of the clone ends at the merge base. Fetch the whole history and run again.
- Each join of a batch writes its new trees and files as loose objects into the store of the clone. Git removes them later when nothing names them.
- For each member in the proved cause of a conflict, the reader needs one more join: the member set aside onto the base with that member alone. When that member started from an older base, a second join makes this tree. The reader does not make a join again that it has.
- A proved cause of a conflict stands only when each named cause has a reported path of its own, and each reported path is of a named cause. The paths of a member are those in conflict in the join above, without those in conflict with the base alone. The paths of the base are those in conflict in the join of the member set aside onto the base alone. Else the answer is `OneOf` every earlier member that stays in the batch, and the base when it is a possible cause. The answer does not tell which of them are the cause.
- The base as a proved cause of a conflict needs no join more. No known input gives the base as a wrong cause of a path: the decision proves the base for a path only when the join of the member onto the base alone has that path in conflict.
- A proved cause of a failed job comes from the failed check, not from a join.
- In six states of the name `.git` in the folder of a batch, Git 2.53 opens the repository above it, and Git 2.56 opens none: a pipe, a socket, a link to itself, a link to `/dev/null`, a link into a folder without the right to enter it, and a link to a name that is too long. The reader then gives a fault only with the later version.
- Git does not look for a repository above the file system of the folder. When there is one only above it, the fault says that Git refuses the repository, and `git status` shows the reason. When `GIT_DISCOVERY_ACROSS_FILESYSTEM` is set, `git status` opens that repository and shows no reason, because the reader does not give that variable to Git.
- For a bare repository that Git trusts only through an environment variable, `git status` does not show the reason why the reader refuses it.
- When a tree already holds a file with the name `<path>~<tree id>`, Git adds a counter such as `_0` to the name of the conflict, and the reader keeps that ending. The answer is then `OneOf`, and it can name a member that has no part in the conflict.
- For a member in conflict the reader also joins it onto each earlier tree of the present walk, so the number of joins can grow with the square of the number of members.
- The batch decision checks only the whole joined tree. A member that fails before a later join takes the failure back stays in the batch, because the whole tree passes.
- A `OneOf` answer is possible and not proved, and it can miss the change that started the conflict. An example: two sources touch the path, and an unrelated change came between an earlier tree with no conflict and an earlier tree with the conflict. The answer then names only the two sources.
- When the base moved and no passed check of the member alone on this base is known, a `OneOf` answer can name the base and miss an earlier member. With that passed check the answer can name this member, so it is not a part of the answer without the check.
- When one conflict path has one source and another path has two or more, the batch answer is `OneOf` for all of them. It does not name the proved one apart.
- When two or more members on ways back that cross touch a conflict path, the batch answer is `OneOf` for these members only. It does not name a member on the other way that does not list the path.
- With a recorded join onto an earlier tree, a `OneOf` answer can name more sources than the true cause. It can also be a list of one source.
- When some but not all sources that touch a path stand in an earlier tree with a conflict in a folder of the path, or in a path below it, that join changes nothing. Two or more sources touch the path then, so the answer is `OneOf` these sources.
- The batch decision does not read a recorded join of the member onto a tree that is not on the walk.
- The second refusal while the batch sets a member aside is never reached. With no other possible cause the member stands on this base's own tree, and the first check of the facts has refused that failure. No test covers the line.
- A blocked record with only a runner cause does not check that the working provider is approved. The reader checks approval before it runs a model job.
- For a blocked record that asks for a provider, an empty approved list and a badly formed working provider give only the name fault. The provider fault shows on the next call.
- While `causes` or `left` of a blocked record, or the type or kind of a cause, or the flag of a left job cannot be read, only the form of `next` is checked. A difference from the causes shows on the next call.
- While a provider name in the causes of a blocked record has a bad form, the order of the causes is not checked. While the approved list or the job list of now has a bad name, no name is looked up in that list.
- Ten of the 100 removals of the last repair of `src/blocked.rs` are caught by no test. None of them can change a result, because the form fault already gives the same word or, in a build, the typed list can always be read.
- The review decision counts a finding with a line in a file of `RoundLines::unknown` as base, because no code gives it that list yet.
- `git::merge_base` and `git::added_between` check only the form of an id, so an id of a tag or a tree passes; the caller checks that it names a commit, as `round_lines` does.
- Among equal lines, the compare of the merge base with the newest read head picks which line is the first change: in 102,829 lines of 11 real pairs of read heads, 45 lines of the first change showed as base and 70 base lines showed as first change. No repair line was lost by this.
- Which one of two equal lines next to each other is the repair is the choice of the compare; the count is right.
- After a rebase or a join of a newer base between the first and the newest read head, every branch line counts as a repair line, in that round and in each later round. So those counts show no first change, and a late finding on a line of the first change has full weight. The class changes only the counts: `decide` gives a finding the same step in each class. `RoundLines::rebased` tells the rebase.
- After such a rebase or join, a line that a repair put back as on the base is no branch line, so it counts as base. Among equal lines, the compare of the merge base with the newest read head picks the branch lines, so a line of the base can count as a repair line and a line that the branch wrote can count as base.
- Without a rebase, a file that was a link or a submodule at the first read head and is text at the newest one has only repair lines.
- A file that a repair put back completely as on the base has left the change, so a finding with a line in it counts as base.
- `git::merge_base` reads exit 1 with no text as no merge base and does not look at the error text, because Git also writes a hint about the graft file there; a lost or damaged commit ends with another exit code.
- On a push to the base branch, the stage step only prints. No real reply yet shows that a push run can read the record archive of the merged request. The skip stays off until one real push shows that read.
- The stage job has `continue-on-error`, so it cannot make a push run red while it only prints. Slice 3c must remove that key when it gives the job a reader.
- Not checked on the host: that a step time limit ends as a failed step which the job's `continue-on-error` takes, and that the upload step then runs. The GitHub documentation says that a job time limit cancels the job, and it does not say that `continue-on-error` covers a cancelled job. A cancelled run from outside is not covered.
- The `next` column reads a `Link` header that is badly formed, or that holds a byte outside ASCII, as `next no`. So `next no` is never proof that a list is whole, and a later reader must not take it as that.
- No test checks the `loopback` argument at the `Host::download` call on an `https` API host, because the test server has no trusted certificate. With `true` in its place, a host that is not on loopback makes a second call to a loopback `http` redirect, and `index.tsv` gets a second row.
