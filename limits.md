# Result store limits

## Limits

- If the input digest cannot be computed, jobs that need it stay owed until the reported cause is fixed, for example by moving the records folder outside the project.

- The key reads a linked `package.json`, `tsconfig.json`, `jsconfig.json`, `bunfig.toml` or `.env*` file when the link ends in a regular file of the repository. A linked `tsconfig.json` or `jsconfig.json` that has an `extends` counts as a settings fault. Use a regular file there.

- The key and the type job follow `extends` with the same code. Both accept only one relative path to a regular project file outside `.git`. When a folder or link has the same name as the settings file, write `.json`. A project that takes its compiler settings from a package must name the file by a relative path, also into `node_modules`. With a package path the type job fails and the jobs stay owed. An installed settings file that a package names in its `extends` and that itself extends a package is refused too, and the printed step then applies to that installed file. A later version may ask the compiler for the effective settings in place of a model.

- A settings fault refuses all jobs of a run when it is in the `tsconfig.json` of a picked package, in the `extends` chain of that file, or in the `package.json` of the project root, of a picked package or of a workspace dependency of one. The next two points name more refusals. A fault in any other `tsconfig.json`, `jsconfig.json` or `package.json` makes the test and coverage jobs run again in each `verify`. That includes a file in a test fixture or in a folder inside a package, the `tsconfig.json` of the project root, and the `tsconfig.json` of a package that is not picked. An installed `package.json` is not judged. A settings file that a picked package names in `references` is judged by the type job, and a fault there fails that job. The pass line names the file and the step when the result store is on. An installed file cannot be repaired for long, so its package must change.

- The package graph reads the `package.json` of the project root and of each workspace package as strict JSON. So a comment, a trailing comma or any syntax fault there refuses all jobs, also in a package that is not picked. A name that stands two times, U+2028 and U+2029 are no syntax fault for that reader, so the point above decides them. A dependency value that is a path must end in a workspace package. Any other path value, and each value that itself starts with `/` or `~/`, refuses all jobs, also in a package that is not picked. The program reads a dependency value as a path after `file:` or `link:`, and also when the value, or the rest of it after `workspace:`, starts with `.`, `/` or `~/`. A value that has no `:` and ends with `.tgz` or `.tar.gz` is also read as a path. Spaces before the value do not count.

- A `package.json` or `bunfig.toml` that is not a regular file, such as a folder or a link to one, refuses all jobs when it lies in or above the folder of a changed JavaScript or TypeScript file, of a package whose tests run, or of a workspace dependency of that package. That holds also in a test fixture.

- The package graph follows a dependency by its name, by a path value, by an `npm:` alias, and by a `workspace:` value that holds a name and an `@`. It also reads the `catalog`, `catalogs`, `overrides` and `resolutions` fields of the project root. It compares no versions, so it can pick a package that uses the registry version.

- A catalog value that a dependency uses is judged like a value in that dependency, but its path starts at the project root. A dependency whose `catalog:` value has no entry gets no link and no refusal by that value, because the package tool decides that case. An entry with a plain path after `workspace:`, such as `workspace:packages/shared`, refuses all jobs when a dependency uses it whose name is not the name of a workspace package, but the pinned Bun links it.

- An `overrides` or `resolutions` entry of the project root has one of three results. It adds nothing when its key and its value are both in the closed list below. It is a link when its key, its value or both name a workspace package and the other part, if it names none, is in that list. A change in a named package then picks every workspace package. With each other entry, a change in any workspace package picks every workspace package. A field that is no object, such as `null`, a list or a text, counts as such an entry, and a field with an empty object adds nothing. If a dependency of the root has a value that is no text, each entry is such an entry.

- The keys of the closed list are package names that are no workspace package and no second name of one. A second name is the name of a dependency that links to a workspace package. A name, and its scope if it has one, starts with a lower case letter or a digit. Lower case letters, digits, `-`, `_` and `.` can follow. Parents can stand before the name, each with `/` or `>` after it. A parent is such a name, or `**` with `/`. An object below a name makes that name a parent, and `.` in it stands for the name. A name can have `@` and a range after it, but the range of a parent holds no `>`. A key of this form names a workspace package when its name is the name of one, or when a workspace package is a parent with a range, in the key or as an object. Bun 1.5.0 does not read an entry of `resolutions` that is an object, and installs as if the entry were absent, but the program reads it like the same parent in the key, so it can run more tests than Bun needs. When the `overrides` field is an object, also an empty one, Bun 1.5.0 reads no entry of `resolutions`, but the program reads both fields, so it can run more tests than Bun needs.

- The values of the closed list are a range, a tag, and `npm:` with a package name of the same form that is no workspace package. That name can have `@` and a range or a tag after it, and it can be a second name of a workspace package. A tag starts with a letter and holds only letters, digits, `-` and `_`, and it is not the name of a workspace package. A `$name` value stands for that dependency of the root and of each workspace package, and a `catalog:` value for the catalog entry of the name that the key overrides. An entry of the catalog for a parent with a range counts too, but only beside that entry. An entry counts as if it held each of those values. If the dependency named after `$`, or the catalog entry of the name that the key overrides, is missing, or if the `$name` or `catalog:` value holds white space, the entry is of the third kind.

- A range in that list has at most three parts with `.` between them. A part is digits, `*`, `x` or `X`. One of the signs `^`, `~`, `>`, `<`, `>=`, `<=` and `=` can stand before it. A label can follow after `-`: letters, digits and `-`, then parts of digits, as in `-beta.1`. One space or ` || ` stands between two ranges. Any other form, such as `1.0.0 - 2.0.0`, is not in the list.

- A value in these two fields names a workspace package by `npm:` with its name, or by a path. A path, and all the text after `workspace:`, starts at the project root or is absolute, and one that starts with `~/` names no package. Any other names a package only when no step goes above the root, the place exists before and after the change, and it lies in a workspace package or in a folder above one. White space around a value that names a package does not count.

- In these two fields, `workspace:` with only `*`, `^`, `~` or a range of that list names no package by itself, so the key decides. White space around it does not count. Beside a key that names a workspace package, it counts as a value of the closed list. So `{"@scope/name": "workspace:*"}` is a link to that package only. Beside another key, the entry is of the third kind, unless that text is also a path that names a package. Such a path names its package beside each key. `workspace:` with a package name after it, such as `workspace:@scope/name@^1.0.0`, names that package only when the whole text after `workspace:` is also a path that names a package.

- A dependency of the project root counts for every workspace package, because each of them can import it. When its name, an `npm:` alias, its `catalog:` entry or a path reaches a workspace package, a change in that package picks every workspace package. When a path ends at any other place inside the project or above it, or when a `workspace:` value reaches no package, a change in any workspace package picks every workspace package. A path to a place outside the project gives no link.

- Open gap: with the hoisted linker of Bun 1.5.0, a package can import a workspace package that no `package.json` states. The package graph gives no link for such an import, so a change in that workspace package does not pick the package that imports it. A run can then pass although a test of that package fails. No check refuses such an import yet.

- The package graph takes the dependencies of the installed packages from the `bun.lock` of the project root. When one of them names a workspace package, by its name or by an `npm:` alias, a change in that workspace package picks every workspace package. The same holds when the lock gives an installed package a place in or below the folder of a workspace package. When the lock gives it any other place inside the project or above it, or says that it is the project root, a change in any workspace package picks every workspace package. No versions are compared. When the program cannot read the file, or when there is no `bun.lock` but a `bun.lockb` or a `node_modules` folder in the project root, a change in any workspace package picks every workspace package. With none of the three, the graph gives no link of this kind. That is an open gap when the packages are installed in a folder above the project root, because `verify` accepts such a folder and Bun 1.5.0 does not refuse `--frozen-lockfile` with no lock. It reads a regular file in the plain JSON form, also with comments and trailing commas, with version 1, 2 or 3. The lock does not state the dependencies of a `link:` package. So a `link:` in the root or in the lock to a place inside the project that is no workspace package picks every workspace package for each change in one. When that package lies outside the project, the graph does not see its dependencies.

- The `workspaces` part of `bun.lock` must state the same workspace packages, with the same names and the same dependencies, as the `package.json` files of the project root and of the packages. A difference stops `check`, `verify`, `units` and `impact` with exit 1 before any job, with no record, and the message names the first file that differs. Run `bun install` to bring the lock up to date. An empty section counts as none, and the order does not count. A name that `peerDependenciesMeta` marks as optional and `peerDependencies` does not hold counts as a peer dependency with the value `*`, because Bun 1.5.0 writes it so in the lock. The compare is stricter than `--frozen-lockfile` of Bun 1.5.0, which accepts a changed range that the locked version still fits. It does not see a changed `overrides`, `resolutions` or catalog entry, with which that install can fail. The graph does not compare the lock with the installed files.

- Probes with Bun 1.5.0 on one Linux machine, with a local registry and `bun install --frozen-lockfile --ignore-scripts`: with no lock, the install ended with exit 0 in 3 of 3 cases (no dependency, only a workspace dependency, an outside dependency). With only a `bun.lockb` it ended with exit 0. With a lock older than a `package.json` it ended with exit 1 in 11 of 11 cases (a new dependency in each of the four sections, in the root and in a package; a range that the locked version does not fit; a dropped dependency that no other package uses; a new override). The `check` and `verify` jobs in CI start with that install, and the test `every_job_but_the_stage_job_is_the_base_job_in_every_key` pins it. So CI fails with such a lock, and a local run refuses.

- No test changes a settings file that Git ignores during a run that a settings fault refuses.

- The compiler also reads a `package.json` in a folder inside a package when the package compiles a file in that folder. The type job then uses what the compiler reads, also when that file is not in the plain form. The key holds the file, so a change of it runs the type job again.

- A settings file must be plain JSON: double quotes, standard escapes and numbers, and no name two times in one object. Comments and trailing commas are accepted in a `tsconfig.json`, in a `jsconfig.json`, in a file of an `extends` chain, and in a `package.json` that is neither at the project root nor of a workspace package. The characters U+2028 and U+2029 are not accepted in it, because the tools end a line comment there and the parser of the program does not. Bun accepts more forms. The program refuses those, because the tools can read them in different ways.

- Each text in a `tsconfig.json` or `jsconfig.json` of the repository, and in each file of its `extends` chain, must be a path inside the repository and outside `.git`, except for the names in the table of `src/tsc.rs`. So a text that is no path but looks like one, such as a value that starts with `/`, is a fault too. In an installed settings file this rule holds only for `baseUrl` and `paths`. No path in a `package.json` is judged.

- The key promises the files of the repository and the pinned tools. A file outside the repository or in `.git` is state of the machine, like the clock or the network. The packages outside the repository that the package list of a Dart package names are an exception: a record of a Dart job ends with a change in one of them. A stored result of the test or type job, or a kept record of the type job, can still be used after such a file is added or changed, by any route. The routes found are a `baseUrl` with a bare import that holds `..`, a `paths` target with `*` and an import that holds `..`, a path field of a `package.json` such as `main` or `module`, and code that opens a file by its path. A run in CI uses no stored test result.

- The program judges a settings file by its exact name. A disk that ignores letter case can also open `Tsconfig.json`. That is not checked, and a job on macOS must show it.

- The package graph refuses a package behind a folder link, so the program takes no package settings through such a link. Only the shapes on Linux were tried.

- Each run reads every installed `tsconfig.json` and `jsconfig.json` one time. With 1,000 of them in 50,000 installed files, a settled `check` or `verify` of a debug build took 20 to 60 ms longer.

- On a changed run with tests, `check` also reads the settings of those tests. The cost grows with the changed files and not with the installed ones. A release build on Linux, with 50,000 installed files and a stored result for each job that stores one, opened 11 more files and took about 0.2 ms more for one changed source file. For 500 changed source files and 500 changed test files it opened 510 more files and took about 4 ms of a run of about 200 ms.

- If a run stops after both the test and coverage jobs fail, the end line counts coverage as failed where a normal run reports `needs-job js-test`.

- A file, path or test name containing the word `pass` or `allow` can put that word in a finding or command while jobs are still owed.

- If Bun writes invalid JUnit XML, the test record says failure even though the run needs to be repeated.

- The debug gate checks data folder lookups in the program and its tool children. It cannot detect direct file access, lookups by the test helper `bun_dir()`, or lookups by a program that a test starts with a cleared environment.
- The gate removes the scratch folder of a test run whose process is gone. It cannot see a run of another user, so two users need two target folders.

- Tree hashing requires advisory file locks in the temporary folder. If the filesystem does not support them, the hash fails. After 10,000 guard losses in one attempt to hash a tree, the program stops and reports the last cause. Each hash locks a guard file beside its temporary Git index. Git can replace the index while the guard stays locked. On return or error the program removes the index, Git lock and guard. On Linux, hang-up, interrupt and termination signals ignored at startup stay ignored when the program can read their mask from `/proc/self/status`. A missing or invalid mask leaves forwarding on for all three. On macOS the program replaces even inherited ignores for hang-up, interrupt and termination. It installs the handlers at the first tree hash or the first booked tool start, whichever comes first. For signals it handles, the program forwards the signal to running Git commands and finishes cleanup before taking the default action. A forced kill can leave files behind. The first hash in the next process scans the same temporary folder once and removes a copy only if it can lock its guard. This works across PID namespaces on filesystems with shared advisory locks. Cleanup is best effort and leaves older copies without guards alone.

- Linux verification at 50,000 installed files varied with load. On eight CPUs the initial one-minute load averages across builds ranged from 6.91 to 13.44. Four workers at load 8.36 took 87.785 ms median and 123.168 ms worst. Eight workers at load 6.91 took 89.456 ms median and 119.458 ms worst. Both medians met 100 ms. In the interleaved repeat at load 15.32 to 14.86, four workers took 140.557 ms median and 167.199 ms worst. Eight took 104.212 ms median and 160.979 ms worst. Neither measure met 100 ms on that repeat. The [parallel directory trial](proofs/step-1b.md#parallel-directory-trial) met both targets at load 9.42 in the standard 50,000-file fixture. Its 200,000-file runs all exceeded 100 ms. The same timing under heavier load remains unproven.

- The inspection graph keeps whole package jobs. A runtime reader of another package must declare that dependency. An imported file can also be read through a worker, preload or file operation that leaves no import edge.
- The production readers require a run for each discovered test file and coverage records for changed sources with code. They cannot detect an omitted case inside a file when all declared counts still match, or an omitted record for an unchanged source. SARIF has no production consumer.

- A new test can use more memory than any previous run. Its tree can pass its reservation before the next sample. The sampler waits 2 ms between reads. Scheduling, reading process data and writing the table can delay a correction, and a short peak between reads can go unseen.

- The limits of a stored Dart result are in "Reuse of a Dart result".

- Digest reuse assumes the filesystem updates change time on writes, with clock resolution of one second or finer. A zero change time forces a full read. A filesystem reporting a fixed positive change time or a coarser clock could hide a same-size edit with restored modification time. The tests cover the one-second boundary, a missing change time and edits that restore modification time on Linux.
- A writer with access to the store can forge both an entry and its manifest. Digests detect damage but provide no proof of who wrote them.
- A test or build macro can read data outside the repository without listing it as a coverage source. Those reads, Git metadata, the network, the clock and randomness remain outside the key. A reported source outside the named files prevents storage.
- Case-insensitive filesystems are unverified. The Linux probes use distinct path names and do not exercise names that resolve to the same file when case is ignored.
- Host locale changes are unverified. The probes ran under one locale and the key has no separate host locale field.
- Timing can change a test result for the same key. Three UI cases each passed all 20 isolated file runs. In 10 full runs, automatic opening failed 0 times, opening a selected row failed once and displaying marks failed twice. Eight full runs passed. Delaying a lazy import by 45 ms reproduced the original missing file-read assertion in each case. A hit skips execution, so the program can observe a conflicting result for a stored pass only on a forced run.
- A run that reads the `.git` of a nested repository, or a file of another working tree of the same repository in a dot folder of the project, is not seen to depend on it. That holds also for a link into such a tree and for a `tsconfig.json` whose `include` names it.
- A subfolder project pays for checking sibling folders in the same repository. A link that leaves the repository gives no result, with one exception: `bin/python*` of a Python virtual environment, a folder with a `pyvenv.cfg`. The place, size, mode, inode and times of the interpreter name it, not its content, and the library of that Python is in no key. A sibling hoisted install linking `web/node_modules/.bin/tool` into its packages can reuse results because the repository walk covers the target. The record names the link even when the test never uses that sibling. Narrowing the set of files requires proof of which files the tests can read.
- In a worktree inside its main checkout, a package that only the main checkout has installed is found by its name. A name that is put together at run time, and an installed package that uses another one with no word in its manifest, still take it from the main checkout.
- A package that reads a file of another package by a path that it puts together at run time, by a `paths` entry with the name `*` or by `baseUrl` alone, does not count as one that depends on it. State the dependency in its `package.json`.
- If a declared workspace directory is a symlink, or lies behind one, and `bun.lock` names it, `check`, `verify`, `units` and `impact` stop with exit 1 before any job and name the folder. With no `bun.lock`, package discovery can fail to identify the dependency, and then tests run without storage. An installed link to a regular workspace directory inside the repository can still hit.
- LCOV has a terminator per source and no whole-stream footer. A caller without an expected source list cannot detect removal of an entire final record from LCOV alone. Changed-line cover treats an unlisted changed source as unloaded. A build can prove it has no code only for the ordinary rule. Files with a lone CR, U+2028 or U+2029 always need line data.
- A run that calls a workflow by a branch or a tag does not cover; the job runs again.
- For a job that depends on the tree alone, a run on the same tree can cover when a matching open request is present and both scopes hold the job scope, also when it ran for a closed request with another base branch or base commit. A job that depends on the diff refuses.
- An older whole copy of a stored review file, put back in its place, reads as valid. A result in it counts only for the exact head and diff start that it names, but the rounds and declines after it are lost.
- The digest of a stored review history shows damage but does not prove who wrote it, so a writer can store another valid history with a new digest.
- A direct `serde_json::from_str` of a review value returns the library's error type, and for text after the JSON value it gives the library's own message, so a reader must use `from_json`.
- `BadShape`, `BadPath`, `BadText` and `HistoryDamaged` each mean that a stored review history cannot be used, so a reader that handles only `HistoryDamaged` misses the other three.
- `BadShape` does not name the field that is wrong, and `BadPath` does not name the file.
- The review brief and the changed files of a round give each file name in the closed path form, with `%XX` for a byte outside it. A reply that names a file in another spelling is refused, and the refusal names the finding.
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
- A tool download reads its trusted certificates from `SSL_CERT_FILE` or from the built-in roots, and from nowhere else: not from `SSL_CERT_DIR`, the system trust store or the macOS keychain. The file replaces the built-in roots, so a file that holds only the certificate of a proxy does not trust a server that the download reaches without that proxy. In the file, text outside the PEM blocks and a PEM block of another kind, such as a `TRUSTED CERTIFICATE` or a plain key, is left out. A key that the PEM library cannot decode, such as an old encrypted key with `Proc-Type` lines, refuses the whole file. A `BEGIN` line that does not start its line, for example behind a byte order mark, is text outside a block. The dates of a certificate in the file are not checked, so an expired root is still trusted. No test proves that the built-in roots are left out when the file is set. The file is read only when a download starts, so a run that finds every tool installed does not judge it.
- `is_key` in `src/store.rs` is a copy of the digest form in `src/forms.rs`. A later slice moves it.
- `hard-eng batch` calls the batch decision in `src/batch.rs` through its reader in `src/batch_git.rs`. The reader makes the joins. The command checks each joined tree and answers for the pass of each member (see the batch command limits).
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
- The review decision counts a finding with a line in a file of `RoundLines::unknown` as base. The review command says so for each open must-fix point in such a file.
- `git::merge_base` and `git::added_between` check only the form of an id, so an id of a tag or a tree passes; the caller checks that it names a commit, as `round_lines` does.
- Among equal lines, the compare of the merge base with the newest read head picks which line is the first change: in 102,829 lines of 11 real pairs of read heads, 45 lines of the first change showed as base and 70 base lines showed as first change. No repair line was lost by this.
- Which one of two equal lines next to each other is the repair is the choice of the compare; the count is right.
- After a rebase or a join of a newer base between the first and the newest read head, every branch line counts as a repair line, in that round and in each later round. So those counts show no first change, and a late finding on a line of the first change has full weight. The class changes only the counts: `decide` gives a finding the same step in each class. `RoundLines::rebased` tells the rebase.
- After such a rebase or join, a line that a repair put back as on the base is no branch line, so it counts as base. Among equal lines, the compare of the merge base with the newest read head picks the branch lines, so a line of the base can count as a repair line and a line that the branch wrote can count as base.
- Without a rebase, a file that was a link or a submodule at the first read head and is text at the newest one has only repair lines.
- A file that a repair put back completely as on the base has left the change, so a finding with a line in it counts as base.
- `git::merge_base` reads exit 1 with no text as no merge base and does not look at the error text, because Git also writes a hint about the graft file there; a lost or damaged commit ends with another exit code.
- On a push to the base branch, the host jobs `check` and `verify` wait for the stage job. One of them is left out only when the stage job passed and its output for that part is `covered` or `nothing`. A part is `covered` only when it has a job and every job in it is covered. An unread job list, a gap, a host limit, an error, a new branch, a forced push, a request head that did not hold the last base, or an output file that cannot be written lets a part with jobs run.
- A part is `nothing` when its job list was read to its end from the pushed tree, against the `before` of the event, and holds no job. This needs no request, no record and no first parent, because the host job would read the same list from the same tree and base. It would then pass: with no changed file, `check` and `verify` say so and write no record; with no test and no changed source, `verify` starts no test and writes two records of skipped jobs, which a push run now lacks. A list with a name that no host job runs counts as not read, for both parts. `verify` fails for a project that the analyzer checks and for a project with no installed packages, so its part never says `nothing` there.
- The stage job is not free: on a push that does not change the project it takes the place of two host jobs, and it installs the tools and the packages before it reads the list.
- When `before` of a push is all zeros or is no longer in the repository, `check` and `verify` run and fail, because there is no base to compare with.
- A push has a concurrency group of its own, because a group also cancels a run that only waits. The [documentation](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/control-workflow-concurrency) of GitHub says that a new run replaces a waiting one of its group, also with no `cancel-in-progress`. Two pushes shortly after one another run at the same time.
- The stage step prints one line that starts with `proof:` for a part that has a job and is not covered, though the merged request held the last base and its newest run passed. The line fails nothing. The lines above it name the cause: a key line for a key that is not equal, and a verdict or `gap` line for a host fact, such as a skipped step, that did not hold though the keys are equal.
- A stage job that fails makes the push run red, and both parts run.
- Not checked on the host: that the last line of one name in the step output counts, and that a job starts when the stage job was stopped by its time limit.
- A `Link` header is read by one grammar, matched in full: links joined by commas, each an address in angle brackets with parameters after semicolons, and each parameter value an RFC 7230 token or a quoted text of printable ASCII with no backslash. Outside a quoted value, spaces and tabs may stand only around a comma or a semicolon. The header reads as `next unread` when it is empty, does not match in full or holds a byte outside ASCII, when a link has more than one `rel`, or when a link has `next` in its `rel` and also an `anchor`. It reads as `next yes` when a `rel`, split at spaces, holds `next`, and as `next no` in all other cases. The names `rel` and `anchor` and the word `next` match in any letter case. One unread header makes the whole reply unread.
- A list reply is whole only when no `Link` header is unread or names a next page, and its item count holds. When the stage step asks for one of its four lists and the host reader gives an error, it prints the line of that list (`requests of the pushed commit`, `runs of the request head`, `jobs of run <id> attempt <n>` or `archives of run <id>`), then `: not read, ` and the error text of the host reader. A failed call, a status other than 200 or a body of another shape gives its own text, whatever the `Link` header. For a reply of status 200 in a known shape, the text says that the `Link` header of the host cannot be read when a header is unread, that the host names a next page when a next page is named, and that the host gave a full page when the requests fill a page with no next page named.
- No test checks the `loopback` argument at the `Host::download` call on an `https` API host, because the test server has no trusted certificate. With `true` in its place, a host that is not on loopback makes a second call to a loopback `http` redirect, and `index.tsv` gets a second row.

- The walk below the pushed commits starts one Git process for each commit, up to 1,001. One Git process for the whole walk needs a change in `src/git.rs`, which is not a stage file.
- The stage reader needs a compare of `before` and the request head that is ahead and not behind, also for a tree job. So a tree job of a request head that is behind `before` runs again, though its tree is equal.
- From the compare reply, the stage reader takes only the base commit, the merge base, the count of commits behind and the status, so the list of commits in that reply, which the call cuts at one, is not read.
- The pushed commit has one reply of requests. When that reply cannot be read, fills a page, names a next page or has a `Link` header that cannot be read, no candidate of the push gets a witness, and the print names none of its requests.
- Only the stage step checks that a request is merged. The reader takes the request with the head of the candidate and does not read its merge time again.
- An archive is read whole or not at all, and only in the plain form. The program proves that form with its own walk before it reads an entry: the last 22 bytes are an end record on one disk with no comment, no count, size or place in it is marked for zip64, the file list ends where the end record starts, and a walk of the list ends there with exactly the stated count of headers. The archive is also not read when two entries have one name as the zip reader decodes it, it has more than 512 entries, the sizes in its file list add to more than 64 MiB, or an entry is encrypted in the file list, has a packing method in the file list other than stored or deflate, or has a local header that does not start with the local signature. The decoded name is also the name that ends in `.json` or not. These entry checks cover every entry, not only JSON entries.
- Every entry with a name that ends in `.json` counts, whatever its file type, not only the record of the job. Each such entry is read to its end, so the zip reader checks its check sum and stops it at its stated size with an error. One such entry that states more than 8 MiB, holds more bytes than it states, does not read to its end or is not text makes the archive unreadable for every job. Only an entry of the file type can be a record.
- Bytes before the file list that no header of the list names are not read. An entry with a local header and no header in the list is no entry.
- The fields of the file list count. Of a local header only the signature is checked. No other field of a local header is compared with the file list: the version, the flags, the packing method, the time and date, the check sum, the two sizes, the name, the extra field and the lengths of the name and the extra field. The zip library adds those two local lengths to find the start of the data. When their sum is wrong, a JSON entry that holds bytes does not read to its end, and an empty stored one still reads as empty.
- An archive whose end record has a comment, a field marked for zip64 or a disk number other than 0 is unreadable. The program has no rule of its own for the zip64 fields or the disk number of one entry in the file list. The zip library reads the zip64 field of an entry. It reads only the two sizes and the header place, each only when the file list marks it, and skips the rest, so it never reads a disk number there. A field too short for the marked values, or one that states more bytes than its extra block holds, makes the archive `not a zip archive`. A longer field is read. A marked header place where no local header starts makes the archive unreadable.
- The stage print gives one key line for each check job and each verify job of the list, after the verdict lines. The verdict uses the same key: a job whose key is not equal, or is not computed, runs. The owner key comes from the work tree of the stage job, through the code of `check` and `verify`. When that tree is not the pushed tree, when the owner makes no key for the job, or when the project has no installed packages, the line says `not computed` and the cause.
- The key of `changed-lines-covered` covers the bytes of the coverage reports. The stage job starts no test, so it takes the bytes that the request run stored in its record archive. An equal key shows that the project, the tools and those reports are the same. Nobody proves that a new test run would write the same report. A report that the archive does not hold counts as absent, so the key is equal only when the run had none either.
- When no test starts, the key of `js-test` holds only the names and bytes of the test files and the changed files, not the base and not the whole tree. So the stage step compares the tree, and for a Diff job the base, of the record before it compares the key.
- When no test starts, `verify` makes no coverage key, and the stage print says so. A request that changes only source with no executable line in a package with no test then has a record that no key can match.
- A coverage report in the archive is read by its exact name, `<tree>/js-test.coverage/lcov.info` or `<tree>/js-test.<n>.coverage/lcov.info`. It has no size limit of its own; the limits of 512 entries and 64 MiB for the whole archive hold. A report that does not read to its end makes the archive unreadable for every job.
- The key of each job covers every file of the checkout but `.git`, ignored files too. So the workflow builds in `/home/runner/target`, outside the checkout. A step that leaves another file in the checkout of only one of the two host jobs makes every key unequal, and the job runs again.
- A record counts only when no step of its host job was skipped. So every step of `check` and `verify` runs in a passed run, and the clean-up step tests the cache hit in its own command.
- With an equal cache key, the stage job builds only this program. With no cache entry it builds every package: the same step took 91 to 129 seconds in 10 host jobs, so its limit is 4 minutes.
- The Git of the tests (`tests/sealed/mod.rs`) runs with a fixed time zone (`TZ=UTC0`), a fixed protocol agent and its own identity as config entries. A trace of the five test targets that use it (Linux, glibc, Git 2.53.0) shows no read of `/etc/localtime`, `/etc/mailname` or `/etc/passwd` and no `uname` call by that Git. The C library still looks up `/usr/share/zoneinfo/UTC0` when a Git process needs the local time; the file is absent, and the C library reads `UTC0` as UTC. macOS is not traced. The Git that the program itself starts is not sealed this way.

## Own rule limits

- An old finding in a file that the change does not touch is neither read nor counted.
- The project cannot name its screen folders yet. So `ui-atomic-layers`, `ui-base-elements-in-library`, `ui-disclosure-part`, `ui-screen-styling` and `ui-typed-values` read nothing, and `ui-loading-states` too. The evidence file names all six.
- Three rules leave out the places where they were mostly wrong in a run over 34 projects. `hot-path-sequential-awaits` is off in Dart, because 4 of 5 findings that a person read were waits in an order that the code needs. `ui-loading-states` is off in `.arb` files, because a translated text does not tell how the screen shows it. `hot-path-regex-in-function` names a constructor such as `new RegExp("a+")` in JavaScript and no literal such as `/a+/`: with the pinned Bun a literal in a function took 8 to 15 ns for each call, as long as a shared one, and a constructor 65 to 90 ns. A literal on a line that also holds the word `RegExp` is still named. The evidence file names the first two under `rules_not_read`.
- `real-clock-tests` is off in tests of the whole product: in a folder `integration_test`, `e2e` or with a name that starts with `e2e-`, and in files such as `flow.e2e.ts` and `flow_e2e_test.dart`. A deadline, a unique name and a measured time need the real clock there. `fixed-waits-tests` leaves out a wait inside a `while` or `for` loop whose head stands at most three lines above it and asks for a condition such as `!ready()`, in JavaScript, TypeScript and Dart. It reads the indentation of the lines and not the syntax. A person read 25 findings of each rule from real projects: 10 clock findings and 15 waits were right. These two changes remove 11 and 2 of the wrong ones and no right one. A recording or a retry pause of a fixed length is still named.
- After a step on a page a write whose reply's body the test asserts is left out, also when the test never uses what the page did.
- A side of a race that waits anywhere, also in a function of the same file that does other work first, counts as a pause, so the timer beside it is named. A wait in a method, as in `h.nap(500)`, is not followed. A timer that only rejects passes when the other function is used in any way, also as `void ok`.
- `hot-path-json-column` follows 64 steps into an SQL text; a claims value nested deeper is named.
- Some correct forms of these rules are still named. A clock value in an object that the test gives to a function or renders is named, because the result can show the time; so is a Dart value whose test reads a getter or a field without a named argument. A write to this machine after a step on a page is named unless its address has a part `test` with a part below it, because the app under test often runs on this machine too. A write whose reply is asserted is named when the test uses a page after it. A `test` that the file takes out of a required module in a second step, as in `const pw = require("@playwright/test"); const test = pw.test;`, counts as a use of a page.
- A timer in a race with a second timer that comes from another file counts as an upper limit. A product address with a middle part `test`, such as `/api/test/7`, counts as a test route.
- `hot-path-regex-in-function` names a Dart pattern in a function that only a constructor calls. The file does not tell whether the class is made one time or for each row.
- `hot-path-json-column` reads the claims of a sign-in token in JavaScript, TypeScript, Dart and Python texts. In Rust and Swift such a read is named.
- `switch-offs-added` reads `.skip(`, `.only(`, `.skipIf(`, `.todoIf(` and `.fixme(` in JavaScript and TypeScript. In a file that has nothing to do with tests, only a call on `test`, `it`, `describe`, `suite` or on a name that stands for one of them counts. A file has to do with tests when a word of its path or of a module that it loads is one of 15, such as `test`, `spec`, `e2e`, `fixtures` or `vitest`, or when it uses `test`, `it`, `describe` or `suite` as a name that it does not declare, `TestContext`, `TestInfo` or `Mocha`. There each call counts, except `.skip` and `.only` with at most one value that is no function, on a name that the file only gives an object, a `new` or a call, also behind `await`, `as`, `satisfies`, `!` or parentheses and also by the assignments of a `let`, for which `null` and `undefined` are no value, with no word of tests in the whole value, the type of a cast included, or in the declared type, never calls and binds in no pattern; `jest.fn` and `jest.spyOn` are no word of tests. So in a test these product calls are named: on an import (`queue.skip(1)`), on a parameter or a fixture (`({ tour }) => tour.skip()`), on a name from a pattern (`const { p } = setup(); p.skip()`), and on a value that has no name of its own (`result.current.skip()`, `new Player().skip(2)`, `User.find().skip(2)`). A helper of tests that shows none of these signs passes, for example `ctx.skip()` on a plain parameter in `src/need-db.js`, and so does a test that a function such as `make()` returns when the file only uses it as `own.each(...)`. In a file with a syntax error each such line counts.
- An expected failure is found by its words on an added line. `failing` is read in test files only, and there only on a chain that starts at `test`, `it` or `describe`, at a name that the file imports from a module with a word of tests in its path, such as `bun:test` or `./fixtures`, or at an alias of one of these, in whatever block the alias stands. So a test function that comes from another module or as a parameter with another name passes, and so does a key built at run time. In a file with a syntax error each `.failing` counts, also a product member. `fail` and `fails` are missed in brackets, taken out, or on another name than `test` or `it`, such as the result of `test.extend`. Outside test files `failing` is not read, so a helper file that hands on `test.failing` passes.
- `@ts-nocheck` counts in each letter case, as the TypeScript compiler reads it. `@ts-ignore` and `@ts-expect-error` count only as written, because the compiler reads only that.
- A conflict marker is read on added lines only. A line `=======` alone is none. One inside a fenced code block of a Markdown file passes, also when it is a real conflict, and so does one below a folder `fixtures` or `__fixtures__`, in the skills of an agent or in `node_modules`. UTF-16 with no byte order mark is not read for conflict markers. In a file that is not UTF-8, a marker line counts as added when the base holds that line fewer times.
- `dart-format`, the covered lines of Dart and the jobs of other languages leave out a file with the header of a tool, also when the change gives it that header. `switch-offs-added` and `own-rules` still judge such a file when the base holds it without one.
- `switch-offs-added` leaves out a file that a tool wrote, by the same words as `own-rules`, but never a test file. A person who writes such a header has the switch-offs of the file left out too; `own-rules` prints the count of such files and the first name, and the evidence file has every name.
- A finding whose first line is untouched stays old when another of its lines is edited, as long as the base file has the same finding at the same first line text. An old finding that moves to an added line blocks.
- A renamed file is compared under its base path. A file that moves to a folder where a rule starts to read it gets that rule's findings as new. Git compares contents only up to a limit on the product of new and removed files (`-l1000`, one million pairs). Above it only files with equal content are pairs, and the findings of the others are new.
- The base is the commit that the branch and the named commit share. A finding that the named commit has already repaired stays old on a branch that is behind.
- Some rules end a line at a form feed, U+2028 and other characters that Git keeps inside a line. In a file with one of these, every finding is new.
- An added line in an unread part blocks only in a language where every valid file of a measured set was read in full. The set is each different text file of up to 3 MB on one build machine: packages, SDKs and tools, not projects.

  | Language | Files | Not read in full | Of these, valid | An unread added line |
  | --- | --- | --- | --- | --- |
  | Dart | 4,814 | 1 | 0 | blocks |
  | YAML | 5,655 | 3 | 0 | blocks |
  | Python | 31,947 | 1 | 1 | is named |
  | JSON | 2,867 | 19, and 21 with an error | 14 with a comma after the last item | is named |
  | Rust | 5,914 | 41 | 40 | is named |
  | Shell | 1,390 | 20 | 15 | is named |
  | CSS | 124 | 25 | most | is named |
  | HTML | 650 | 57 | most | is named |
  | Swift | 6 | 0 | 0, too few files | is named |
  | SCSS, Less | 6 samples | 6 | 6 | is counted as not judged in full |
  | JavaScript, TypeScript | not measured | | | is named, because the format, lint and type jobs judge the file |

- In a language of the table that does not block, a broken file passes this job with a printed line, and a finding in it can be missing. No other job of `check` judges Python, Rust, shell, CSS, HTML or Swift, or a JSON file that is no compiler setting.
- Valid YAML that the grammar still cannot read blocks. One form is known: a flow map with a key marked by `?` and no value, such as `{? b, c: d}`.
- A change that only removes lines and makes a file unreadable has no added line. It is named and does not block.
- The grammars read some broken text without an error, for example a lone `:` in YAML. Then findings can be lost and no line says so.
- A YAML file is not read, and counts by name as not judged, when it has over 32,767 line ends (a CRLF is two), a mark such as `- ` or `: ` past column 32,767, or a count of open blocks over 250. The grammar counts lines and columns in 16 bits and stops the program at 254 open blocks. The count takes each `-`, `?`, `:`, `|` and `>` that can open a block, also in a string or a flow map, so it can be too high: nested `- key:` lines reach it at about 60 levels, and a flow map on one line at about 250 keys. Of 5,893 different YAML files on one build machine, one reached it, a minified JSON text of 158 KB.
- A YAML file with over 1,000 levels in its syntax tree, about 330 flow maps inside each other, counts as a file on which the engine gives an error.
- A YAML file with `{{` or `{%`, apart from `${{`, counts as a template when it is not read in full, and does not block. A file in `.github/` and the `.gitlab-ci.yml` of the project never do. A pipeline file with another name that GitLab includes does.
- Some rules give an error on a line of a few hundred thousand characters, mostly in minified JSON. The file counts as not judged, and no finding of it is reported.
- A file that a tool wrote is not judged. The words of a tool count only at the start of a comment line, after a closed list of lead-ins such as `This file was`. A person who writes such a line has the file skipped too, also when it only starts a longer sentence, such as `// @generated files come from codegen.`. A tool with another header line, and a header below a first statement such as `"use strict"`, leaves the file judged. The job prints the count and the first name, and the evidence file has every name.
- A shared `vitest` file of the root that lists the package folders under `projects` or `workspace` is read like any script. Each package that imports it counts as one that depends on every listed package, so a change of one runs the tests of them all and `units` names more units. It runs too much, never too little.
- A name of `paths` that only another kind of file than a script, a settings file, a `package.json` or a `.vue`, `.svelte`, `.astro`, `.mdx`, `.css`, `.scss`, `.sass`, `.less`, `.pcss` or `.styl` file uses, such as an `.html` page, makes no dependency. The test of a package that uses it so is not picked.
- `${configDir}` in a value of `paths`, a `baseUrl` with no `paths`, and a `jsxImportSource` that only a bundler setting such as `vite.config.ts` or `bunfig.toml` holds, are not read. The test of a package that needs one of them to name another package may not be picked.
- A change of only `.md` or `.txt` files gets no `own-rules` job. It still gets the type and test jobs, and every deploy unit when no package owns the file. A test can read any file by its path or list a folder, which leaves no import, and a deploy unit in `hard-eng.json` states a folder and not the files that it ships. So the program cannot tell that nothing reads the file.

## Design library limits

The job `design` runs for a project whose `hard-eng.json` names screen folders.

**The yes of the person**

- A yes lies in the data folder of the person's machine. A CI runner holds none, so its job names the changes of the library and passes them. `hard-eng decide` and `hard-eng merge` then judge them and refuse with `design-yes-missing`. A merge by the button of the host, or by another tool, is not stopped by this. `hard-eng batch` does not judge it.
- The yes is for one component on one branch name. A later branch with the same name keeps it, and the branch can move the part to another file of the same library folder and language. A component of a whole folder that moves, and a path with a space, are asked for again. A question names at most 300 signs of the pieces of a component and holds the others by a digest, so one more piece of such a component asks for all of them again. The one yes to more than 8 parts holds for each part of the branch, also for one that the person never saw by name, and each later release takes it for each part that landed, from any branch, because it names no parts.
- A new dialog or page frame outside the library passes when the same change takes an old one out of another file of that language. A dialog that is drawn by a part of another package, such as `<motion.div role="dialog">`, or whose role is a condition, is not known.
- Of a question, each fixed word is compared, and the names and paths are compared with the change. The comment of the closest part is not, because another part can be the closest one by now. So an agent can word that comment as it likes, as it can in the code.
- Two new parts that share a file get one question, also when they have nothing to do with each other.
- `DESIGN.md` is followed when it is a link to a file of the project. A link that leads out of it is not read, so no change of those rules is seen.
- A part is found by its name and language. A part that changes its shape or its looks and keeps its name owes nothing.

**What counts as a part**

- A folder that is called `test`, `tests` or `e2e` outside of `src`, `app`, `pages`, `routes` and `components` counts as one of the tests, also when it is a real feature or package. In Dart, `example` and `widgetbook` outside of `lib` count so too, and a file that a person wrote with a name ending in `.g.dart` or `.config.dart` counts as generated. The rules on parts, dialogs, frames and own styles do not read such a file.
- A `.ts` file counts only a value that `styled`, `forwardRef`, `memo` or `lazy` makes. CommonJS exports, a Dart function that returns a widget and a widget of a private class are not parts. Kotlin, Java, Python, Go, Rust, Ruby, PHP, Objective-C and C# files are named as not read.
- Of the variants of a part, only those are seen that a call of `cva` or `tv` in a library file writes out. The first such list of a part owes nothing. A removed variant, a new class in a variant and a variant that a type or an object map allows are not told.
- A `export * from` line that names a package is named as not read.

**Pages**

- Only pages of Next, SvelteKit and Astro are judged. Pages of React Router, TanStack Router, Nuxt, Flutter and SwiftUI are not; of Flutter only a frame of its own is found.
- Slots, intercepting routes and SvelteKit pages that leave their layouts are named as not judged.
- A page passes when a template stands anywhere in what it imports and draws, also in a branch that never runs. Two templates in one page, and a template that does not fit the page, are not found.

**Dialogs and frames of a page**

- A dialog is a `dialog` element, a plain element with the role `dialog` or `alertdialog` written out, or one of the five dialog widgets of Flutter. A pop-up with no such role, a dialog of a package that a page imports itself, a bottom sheet, and Swift and Kotlin code are not found.
- The library has a dialog when the name of a part holds `Dialog` or `Modal`. A new dialog in a file with syntax that the grammar cannot read can be missed.

**Only the library styles its parts**

- Judged: a `style` attribute on a part, a `*.module.css` class that a part gets, and a CSS rule for a class that the library styles and puts on a part. Only new lines block, and old ones are not counted.
- Not judged: utility classes such as those of Tailwind, `styled(Part)` and other styles in scripts, a `style` that is not written out (named), the `sx` and theme settings of a UI kit, `<style>` blocks of Vue, Svelte and Astro, SCSS and Less (named), rules for a tag such as `button`, a theme of Flutter or SwiftUI, and React Native packages.
- Width, height, margin and position pass, because a page sets them to place a part. Parts made to place others, such as `Box`, `Stack` and `Grid`, take any style.
- A class that the project also puts on an element of its own is named and not judged.
- A release finds the yes of a task only when `base_branch` in the `hard-eng.json` of the release's base, or the default branch without it, is the branch that the tasks land on, and when `origin` holds that branch here. When two tasks change `DESIGN.md` side by side, the joined text is one that nobody saw, so the release asks for it. 
- A release does not see that a part landed past Hard Eng when some branch holds a yes to a part with the same name and file, or that `DESIGN.md` once landed with no yes when a yes covers the whole way from the old text to the new one.
- `composes` in a module sheet is not followed, so the paint of a class that comes in this way is not seen.
- Inside the library folders no style is judged.
- Two rules of the issue are not built. "One part, one look" needs the project to say what its looks are, and no setting does. "No layer of paint as a method" cannot be told from a dark theme by the text of the rules: both are many rules under one switch at the root. A new paint rule outside the library for a class of a part is a finding under either one.

**`hard-eng parts`**

- The order comes from the words of the job, the name of each part and the first line of the comment above it. It knows English words only, and a part with no comment is found by its name alone.

## Screen limits

- An animation that never comes to rest is held at one moment. A page that a script keeps changing is refused only when two captures of it are compared: both apps have a digest, or the page is a state of the head.
- The last `--see` of a sign-in proves the sign-in and not that each page of the role may be seen. A page that the role may not open is found only by the `--see` of its route.
- While a page is open, another account of the same machine can read it through the debugging port of the browser, with the value of `--fill-secret` and the cookie of the sign-in. The port listens only on this machine, and the browser tool opens it at each start.
- A sign-in runs again for each screen, so an app that limits the number of sign-ins can refuse some. A sign-in at an address of another service is not tried by any test.
- A sign-in that a worker of the page saves is seen only as a cookie or in the storage of the page.
- Both apps are measured at the same time. When both use one database, or both start a second server on one fixed port, a step or an answer of one can change what the other shows.
- After a kill, the browser can stay for about 2 minutes. The folder `hs-*` in the folder for temporary files stays, and a run that starts more than 24 hours later removes it.
- A click that does nothing passes when a later step changes the page by itself, for example a key that the whole page hears, or a field that shows a list on focus.
- `crypto.randomUUID`, `crypto.getRandomValues` and the clock keep their real values, because an app can need them for a sign-in. `Math.random` gives the same values at each opening, so an app that makes the id of a new entry with it sends the same id each time. A page that shows one of them is refused as not the same each time, and only when two captures of it are compared.
- A change that only a CSS variable carries is not seen in a placeholder, a list marker, a hover style, a closed shadow root and a canvas that takes its colour from the variable.
- The browser tool names ten elements for each fault rule, and `hard-eng screen` asks for the next ones after the last. No question reaches into a frame or a shadow tree, so a page that has more than ten elements with one fault inside of one frame or shadow tree is refused and not judged.
- With `--see`, a request that is still open after 3 seconds is not waited for, so a part of the page that needs its answer is measured without it.
- An image, a frame or a socket that waits for its answer is not part of the wait for requests. An image is waited for by its element.
- Two elements of one kind with the same fault, one that leaves the page and another one that comes, are taken for one element with other words.
- No model looks at a screen. A screen that looks generic, odd or without a clear first thing to look at gets no finding; a person has to judge it.
- A shared part is known by its element or role: header, navigation or footer. A site that builds them from plain `div` elements gets no finding when a page loses one. When a page has two of a kind, such as a menu in its header and one in its footer, the loss of one is not told.
- A header, navigation or footer that stands inside `<main>` is not compared, so its loss is not told. When one moves into `<main>`, it is told as gone.
- A shared part counts as shown when another element covers it. One that shows itself only after a person scrolls, or whose logo is a background picture or a sign of an icon font, counts as not shown. One that is cut away by a `polygon()`, by an `inset()` in pixels or by a `text-indent` counts as shown. A closed shadow root, plain text in a slot, and a fixed part inside an element with `translate` or `will-change` can count as gone although a person sees them.
- A yes to a page without a shared part holds as long as its branch has that name. With `--base` and `--head` no app is known, so a yes for a page holds for each app of the project that has a page with that address.
- When some screen cannot be measured, the lost shared parts of the others are told only by the next run.
- A picture that only a video, a canvas or a frame shows is not in the comparison with the base. Media are stopped at their start, for which the check waits up to two seconds. A picture from a `blob:` address counts by its size only.
- An error text or object that holds a time, an id or a port is new in each run.
- The browser tool keeps only the last messages. An error with more than about 1,000 messages after it is lost.
- Of an object in an error, the first 2,000 parts and 10,000 characters count.
- A WebSocket that fails and a worker script that is missing are not told.
- Code that the page makes from a text, and that its policy refuses, is told only by the error that the page itself shows.
- With `--from`, each page that the change owes is measured, and no flag leaves one out. So a page that cannot be opened stops the run: one that answers with an error status at HEAD, or one that sends the visitor to another address, also after a `--sign-in`. The form with two addresses measures the routes that the caller picks.
- With `--from`, the address that a refusal prints for a page such as `/posts/[id]` is made up, and the app can have no page there. One address covers such a page, whatever the other addresses show.
- With `--from`, both apps are installed, built and started, one after the other, also when each capture is in the store.
- `--views` has no view of an empty answer, because each app has another form for one. A view that reads its data on the server, in a worker or over a socket is not made.
- The captures of an app are kept for its whole commit and not for one page, because a server file, a setting or a tool can change what each page shows in a way that no import tells. So a commit that changes one file, also a text file, takes the captures of the head anew. A rebase that changes the base commit does the same for the base.
- A kept capture of the base saves load and little time while the head is measured anew, because the two apps are measured side by side and a capture that is kept is taken two times.
- With `--from`, after an app has failed or a signal has come, the command waits at most 10 seconds for the browsers to close.
- The job `screens` is due only for an app in the list `apps` of `screens` in `hard-eng.json`. A change that takes an entry away frees that app, and `verify` then prints the `not judged by screens` line and passes.
- An entry that a change adds for an app that the base already has is not tried before a page of that app changes. The base app gets the same words then. So a command that starts the app lands first, and the entry that names it after it.
- The turn end does not ask for the job `screens`, because both apps start from commits and a turn can end with edits.
- `verify` compares the pages with the browser that it finds. A stored pass does not void when only that browser changes.
- Projects keep their own Playwright tests. `screen` uses only agent-browser, and no command turns a Playwright test into one of agent-browser.

## Pages that a change owes

- A server file, such as a route handler, an API or a server action, counts only when a page or the file of `--start` reaches it by import, or has an import that can mean it. A route handler of Next or SvelteKit is told as not judged.
- A file that a script reads with the file system or `fetch` is seen only when its path is written in full in one quote: from the folder of the file that holds it, with a `.` in front, or, in a plain `.html` app, also from the folder of a page or of the app. A path that code puts together is not seen. So is a public file whose address one page writes in full and another builds.
- A stylesheet, a page in markup or a data file that only gets another form counts as changed. So does a script in which a formatter takes away the quotes of a key.
- A computed name of an `import` or a `require`, such as `../messages/${locale}.json`, counts each file that fits its written start and end. With no ending written, only a kind that a page loads counts.
- Only Next, Astro, SvelteKit and plain `.html` pages are read. For Nuxt, Remix, React Router and each other router that the program knows, no page is named, and so for a setting that moves the pages, such as `basePath`. A router that an app writes itself is not seen: a single-page app then has `/` only.
- The words of `--start` and `--build` are read as text. A server that a followed file starts by a name that it puts together is not seen.
- A class that only a file no page uses holds can change the styles that Tailwind makes. It owes no page.
- A package counts as one of the repository when `workspaces` of the root `package.json` holds it, or a dependency names it with `workspace:`, `file:` or `link:`. Else its name is taken as a package from outside.
- The file of such a package is found by `exports`, with each condition, then by `source`, `svelte`, `style`, `module`, `main` and `browser`, then by the path as it is written. Where one condition names a file that is there and another one that is not, only the file that is there counts.
- When an import of a page cannot be read, the page counts for each changed script, style, markup, data, image, font, sound or video file of the app folder and of the packages of the repository that it depends on, and beside a file that the page uses outside them. A test, a README, a `.md` or `.txt` file, a settings or lock file, a dot folder and a known file of CI do not count so. Such an import is: a package of the repository whose file is not found, such as a `dist` that git ignores; a `#` name of `imports`; an alias that only the build settings hold; `import.meta.glob`; a quoted name after a comment in `import()`; and a computed name with no written folder.
- A stylesheet in Sass or Less, one that the CSS parser cannot read in full, and markup of Svelte, Vue or Astro that the HTML parser cannot read in full count each file whose name they hold. A name written with escapes is not seen.
- A content folder of Astro is known from `src/content/`, `src/data/` and a `base` written in quotes in the content settings.
- A Kotlin screen is found by the text `@Composable`, because no grammar of Kotlin is built in.

## React rules of the lint

These 12 rules were counted on 11 real projects with 583 past changes, and most of their findings were wrong. So they are off, and a fault that only one of them names gets no answer:

- `react/refs` (7 of 12 findings that were read were real) and `react/exhaustive-deps` (5 of 8) find real faults too, but too few to block a change.
- `react/hooks`, `react/immutability`, `react/purity`, `react/set-state-in-effect`, `react/no-array-index-key`, `react/jsx-no-constructed-context-values` and `react/iframe-missing-sandbox`.
- `jsx-a11y/prefer-tag-over-role`, `jsx-a11y/control-has-associated-label` and `jsx-a11y/no-noninteractive-element-interactions`.

`react/no-unknown-property` is off too. It refuses correct properties of three.js scenes, `<style jsx>`, `css` and `command`. A wrong HTML name such as `class` on a React element then gets an answer only from the types.

The others have limits:

- `react/rules-of-hooks` drops a finding about `use` when the file does not take that name from `react`. A `use` of React that another file passes on is missed.
- `react/no-unstable-nested-components` does not judge a function that is given as a property.
- `react/globals` does not judge test files.
- The 27 rules that are only for React do not judge a file when neither the nearest `package.json` above it nor the file names `react`. A component in such a package, for example one that gets React only from the root of the workspace, is then judged only by the other rules.
- In a `.ts` file with no JSX, `react/no-direct-mutation-state`, `react/no-did-mount-set-state`, `react/no-will-update-set-state`, `react/no-is-mounted` and `react/no-unsafe` find nothing in a class.
- `react/rules-of-hooks` refuses a hook in the `render` function of a Storybook story. Put the body into a component.
- `react/use-memo` refuses a function that is not written in place, such as `useCallback(debounce(save, 300), [])`. `react/static-components` refuses a component that a function gives back while the page renders.

## Limits of the rules of the branches

- The command reads the rules of the two branches only. It does not read rules of tags, of `hotfix/*` or of other branches.
- A required check is known by its name. A check with the right name from another workflow or job of the same source passes, and the command does not read which workflows exist on the host.
- GitHub takes a `skipped` or `neutral` required check as passed. A job of a workflow that a condition skips therefore stops no merge.
- The `release source` job is read from the pull request's own merge commit, so a pull request that changes that workflow file changes its own check. `decide` leaves such a pull request to a person; the merge button does not.
- `gh api` cannot type a ruleset rule that has more than one setting. The printed repair therefore puts required checks and the pull request rule into the classic protection. When a branch has classic protection with no required checks, the step is told in words.
- The printed commands were checked for the body that `gh` builds, not sent to the host.
- A pull request rule counts also when it asks for no approval.
- Only the repository role with the id 5 counts as admin, so a custom role with the rights of an admin in a bypass list is a fault. The id of GitHub Actions is the one of github.com.
- The program builds its own https client, so it does not run behind a proxy that has its own certificate.

## Lint findings that are left out

An option of the rule leaves out correct code where it can. These findings are left out after the lint, in `src/lint_wrong.rs`, because no option can do it. When the file does not parse, each finding stays. `js-lint.evidence.json` gives their number as `left_out_findings`, together with the findings about a function `use` that is not the one of React, and does not list them.

- `react/button-has-type`: the type is a name whose nearest declaration gives a valid type as its default, which no line of that function writes again, or an expression that ends in a valid type, such as `type ?? "button"`. A required `type` property without a default stays a finding.
- `typescript/no-invalid-void-type`: `void` stands alone as a type argument of a call, such as `Promise.withResolvers<void>()`.
- `jsx-a11y/interactive-supports-focus`: a `tablist`, `menu`, `menubar`, `radiogroup`, `listbox` or `tree` whose items can take the focus. When the items are not in the same element, for example in a component or in `{children}`, nothing judges their focus. Braces with a fixed value, in an element with its own `onClick`, or in markup that a function makes for each entry are no such place, unless they hold a `.map`, or give `children` or what a call whose name starts with `render` gives, also after `&&`, `||`, `??` or in a `?:`. `{t("copy")}` in a plain element is such a place. A `toolbar` and a `grid` stay findings.
- `react/jsx-no-target-blank`: `target` and `rel` hang on the same condition, word for word, and each new tab gets `noopener` or `noreferrer`.
- `eslint/no-template-curly-in-string`: each place in the text starts with `${{`, the form of a GitHub workflow.

`typescript/no-empty-interface` is off: `typescript/no-empty-object-type` finds the same empty interfaces. An empty interface that extends one type is allowed, because only an interface can add to the types of a library.

`jsx-a11y/label-has-associated-control` counts a component as a control when its name ends in one of 13 words, such as `Input`, `Field`, `Select` or `Switch`. Another component in a label is no control for it.

## Merge limits

- The host has no merge call that names an expected base commit. The base branch can move between the last read and the merge. The program finds this only after the merge, from the tree of the merged commit.
- The tree of the merged commit is compared, not its commits. A squash or a rebase makes new commits, and no check reads their text.
- A request that ended with no clear answer can still be finished by the host after the program read the pull request. The line `merge-not-seen` says so. The same is true for a refusal because another merge of the pull request is in progress.
- An exit of 1 covers a merge that did not happen, one that happened with another tree and one with an unknown result. Only the text tells them apart.
- The program does not use a merge queue. When the host refuses the merge for a queue or a branch rule, the program prints the host's words.
- The delivery target of a project (stop at an open pull request, or merge) is not read yet. Who runs `merge` decides it.
- `merge` reads no approval and no open review thread of the host. A branch rule of the host must ask for them. The REST API gives the comments of a review, and not whether a thread is resolved, so an open thread cannot be named before the merge request.
- A token with a right to bypass passes a rule that the host does not report as `blocked`. `merge` cannot name such a rule before the request. `branch-rules` names a ruleset that the token can bypass and `enforce_admins` that is off.
- The host names for a run each open pull request of its head commit, not the one that started it. When two requests share a head, `decide` takes the newest run that names the asked one, and only its records show the base that it ran for. Two bases at one commit cannot be told apart.
- The review rounds, the stored proofs and the answers of the person are files in the data folder of one machine. Another program of the same user can write each of them, so they stop a mistake and not a forger. Their digests show damage only.
- No CI job carries a review. The records of the host jobs come from a run on the host, and a review runs on a developer machine, so an artifact of it would hold only what that machine says. A workflow that runs `decide` therefore sees `review-missing` for each change that is not small, and `proof-missing` for each regression row that was not run on that machine. Run `decide`, `merge` and `batch` on the machine that holds the review.
- An open must-fix point is known by the branch that was reviewed and by its commits. When a head is rewritten and also gets another branch name, the point is not seen, and the head then counts as not reviewed. A small change can land that way.
- `decide` does not know who wrote a review reply or who declined a point.
- A change with no criteria file is not refused, also when it repairs a fault. The review has to ask for the test.
- A criteria file outside the folder of `--root` is not judged.
- The small-change rule knows a sensitive file by its path only. A change of up to 20 lines in code for sign-in, permissions or payments counts as small, and so does a build or test setting in a source file whose name does not show it. A line can have any length.
- An amended or rebased head, and a base branch that moved to a new commit, make each stored proof count no more, because the proof names both commits. The review still counts while the merge base and the tree stay the same.
- One damaged file in the review folder of the clone hides the reviews of all its branches, because the program cannot tell what the file said.
- One call to the host can take up to 120 seconds, and no test covers such a wait.

## After-merge limits

- The API of the host gives no job outputs. So a skipped `check` or `verify` is read from the skip itself and the success of the job `stage`. It rests on the `if` line of the workflow, which a pull request cannot change without a person.
- The job names `check`, `verify` and `stage` and the path `.github/workflows/ci.yml` are the only ones understood.
- One page of 100 push runs of the base branch is read. It must reach the run of the merged commit, else the command refuses by name. The changed files of a pull request are read up to 30 pages, and their count must be the one that the host names, so a pull request over 3000 files cannot be judged after a failed run.
- A later commit is checked for a revert against each first parent of the merged commit within the number of commits of the pull request. A path that a later change set back to an older content in that range also counts as back.
- A revert of a part of a file is not seen.
- A push that brought several commits counts for the paths of its last one only, so `delivered` can say `failed` for a change that such a push judged whole. A later run that covers each path of the pull request does not say that a test in another file, which the pull request broke, ran again.
- `delivered` checks an issue only for a closing word on a line of its own. A closing word inside a sentence, and two numbers on one line, are not checked. It does not wait for the host to close an issue.
- A commit that was pushed together with others has no push run of its own. Its command says `waiting`.
- `merge` proves `review-only-owner` only for a ruleset. A rule of the classic branch protection, and a repository where another person can write and still cannot approve, give `blocked`.
- The host can answer the merge of a token with a bypass right before it has worked out a block. `merge` refuses `blocked` and `unknown`, and it cannot see a rule that the host does not report there.

## Batch command limits

- Only `js-test` and `js-types` are judged. A Dart app gets no answer. Format, lint, added switch-offs and changed-line coverage of the joined tree are left to the checks of the joined pull request.
- The rule that a package may not lose all its test files compares with the base. The batch does not judge it, so two pull requests that each remove a part of the tests can stay together. The checks of the joined pull request find it.
- Every package of the project is judged, also one that no pull request reaches. A package with no `tsconfig.json` is a failure of `js-types`, so the base fails.
- When the machine kills Bun or the compiler during a run, for example for lack of memory, `verify` or `check` still writes a record, and it counts as a failure of `js-test` or `js-types`. The record does not tell a crash of the tool from a crash that the code made, so a pull request can be set aside with no fault.
- A joined tree with no `bun.lock` is installed with the newest packages that its manifests allow.
- Each head is joined from its merge base with the base branch. So a pull request that is built on another one of the batch can be told as in conflict with it, though Git would only move forward. Give the last one of such a stack alone.
- When a job of the joined tree fails, a pull request that fails alone over every package stops the batch, also when a later one, or the present base branch, repairs it. The program cannot place the fault without that check.
- A pull request can be set aside because of one that is itself set aside later. A second batch without the pull requests that were set aside can keep more.
- An interrupt between two tools can leave a checkout in the temporary folder that `git worktree list` still shows. Remove it with `git worktree remove --force <folder>`.
- One run judges each tree. A test that fails only sometimes can set aside a pull request that has no fault.
- Each check is a whole run of every package, one after the other, and the result store is not used. With one bad pull request among many, the count of runs grows with the logarithm of the list for each one that is set aside.
- The heads are joined in the order of the command line. Another order can keep other pull requests.
- The base branch, a head and the state of a pull request can change after they are read. The checks of the joined pull request judge the tree again.
- The findings of a failed job are not printed, and their files are removed with the scratch folder.
- Each checked tree leaves one commit in the clone that no name points to, and the run adds one with no file. Git removes them later.
- A line about a refused pull request gives only the reason words and the job names of the decision. `hard-eng decide` gives the sentences.
- When the host cannot be read, the error does not say which right of the token is missing.
- The reviews of the members are no review of their join. The pull request of the joined commit needs its own.

## Plan limits

- Only JavaScript and TypeScript tests of the pinned Bun can be named. A test file of another language or another runner is refused by name.
- A test title must be one literal text with no escape. A title from `test.each`, a joined text or a renamed `test` function is not found. Two tests of one file with the same title are told apart by the titles of their groups, and a group whose title is no literal text cannot be named.
- The report gives the type of an error, not its origin. Project code or a `beforeEach` hook that throws an error with the name `AssertionError` counts as a failed check of the test.
- An error of another type on the old code is no proof, also when it is the fault itself. Write such a test with an `expect` around the call.
- When a test does not start on one side, both sides run again with a copy of the source and JSON files of the project that Git ignores, as they are now. Left out are a file of a hidden folder or `node_modules`, a link, a file that cannot be read or whose name is not UTF-8, a file whose place one of the commits holds in any form, and a `.js` file beside its own `.ts` source in a commit. With more than 2,000 files or 64 MiB none is copied, and the answer says so. When the program is killed, the checkout with these copies stays in a folder that only the person can read.
- A package of the workspace whose `main`, `module` or `exports` names a file that a clean checkout lacks, and that has a script `build`, is built in both checkouts before that second run, after the packages that it depends on. A package without this script runs with the copy of its present build, so the old code is not judged rightly: the row is refused, and the line names the copy. Outputs that no such field names, such as the ones of `bin`, are not known as a build.
- A test that fails by chance on the old code two times and passes on the head one time is taken as proved. Between the two runs of the old code its tracked files are put back and new files are removed, but not the files that Git ignores.
- A row that was proved with such copies rests on files that no commit holds. Another machine can lack them, and then the row is not proved there.
- Both runs are without install scripts, without any other file that Git ignores and without the content of a submodule. A test that needs one of them fails on the head too, so its row is not proved.
- Only the text of the test call is compared between the old commit and the head. A helper, a hook, a constant outside the call, a snapshot or another file that the test reads can change in between, and the review must read it. So a test that failed only because its stored snapshot was wrong can be told as proved, and a landed test that moved to another file can call another helper of the same name there.
- The install of a commit reads the package cache and the `.npmrc`, `.gitconfig`, `.git-credentials` and `.netrc` of the person, and the network for a package that the cache does not hold. Of a personal `.npmrc` it reads only the lines that name a registry, a certificate, a proxy or a sign-in, so `omit=dev` there leaves nothing out. It reads no personal `.bunfig.toml`, so a private registry that only that file names is not found. A file that `.gitconfig` includes from the home folder (`path = ~/…` or a relative path) is not found either; write its lines in `.gitconfig`, or include it by its absolute path.
- A `test`, `journey` or `pin` row is proved to name a test that is there, not that the test passes. `verify` runs it. A `pin` row does not check that the text of its test is the one of the base.
- The base row is read from the same path. When a criteria file moves, its old regression rows are no longer settled and are told as tests that the base already holds.
- A test file that does not parse, or is not UTF-8 text, counts as a file with no test. The parser does not know `export type * from`, `import defer` and a type parameter with `in out`, so a test in such a file cannot be named. In a merge decision a changed test file that it cannot read shows no landed test as gone.
- Until its row has landed, a test with a new title is a new test. Rename it before the test must fail. A landed row follows a new title only while the rest of the call stays the same and no other test takes the old title in the old file: the program does not judge whether that one is a new test.
- A commit ID in a criteria file is refused only when this clone knows the commit. In a clone that never had it, it passes like any other word of seven or more hexadecimal digits. An address of another repository with the ID of a commit that this clone knows is judged as a commit of this one. A release into the default branch is refused for a commit that a squash replaced, when `hard-eng.json` does not name the branch that holds the landed file. A number without a letter is not read as a commit.
- A renamed test is looked for in the last 50 commits that added or removed the old title in the old file. Rows of a clone that lacks the commit of the rename are not settled.
- The line of a settled row says "the base" also when only the default branch or the base branch of the project holds the row.
- The default branch and the base branch are read from `refs/remotes/origin/`. A clone that did not fetch them proves the rows again or refuses them, and a person who writes these refs by hand is not stopped.
- A fault that the branch itself made and repaired is seen only when each file of `fixes` ends as the base has it. Another edit in such a file hides it. The same holds for a fix that came with a merge of the base: the test is run on the code of the branch from before the merge, so it can be proved although the base already had the fix.
- A landed row is no longer settled when the folder of a file of its `fixes` became a file or a link, or when such a file became a folder.
- A landed row that names a file without its test at the base is told as a test that the base already holds, also when the branch corrects the name.
- An interrupt can leave a checkout in the temporary folder that `git worktree list` still shows. Remove it with `git worktree remove --force <folder>`.
- `--base` is taken as given. With HEAD as the base, every row that is already in the file is settled and nothing runs.
- A test that never gives control back, such as an endless loop, has no time limit.
- `expect.unreachable` gives an error of its own type, so it is no proof on the old code.
- A project with no workspace package gets no run, because the settings of its tests are not known.
- A merge that brings a test and its fix together from a side that had them in one commit shows no run on the old code, so its row is refused unless it has landed.

## Limits of the evals of AI features

- An eval record shows which files and settings were measured. It cannot show that a scorer or a model ran, that nobody tuned the prompt on held-out cases, or that `files` is complete. An agent can invent marks, as it can invent a review reply. The marks stand in the diff, and a change of a `.json` file is never a small change.
- A model that the project picks at run time, for example from a database, can change with no diff, so no eval gets stale by it.
- An eval gets stale by any change of a listed file, also by a comment. Keep the prompt and the call in small files, or ask the person for `merge-without-eval`.
- A feature that calls a model and has no `hard-eng-eval.json` is not refused.
- A held-out case that has more checks than at the base is not compared. The `allow` line names it, and the floor `test_per_1000` still counts it.
- When the merge base holds an eval or a record that cannot be read, only the floors are judged.
- When the eval of a feature is gone, a file with the same text at a new path counts as moved. Nothing is refused when each file also changed, holds less than 32 bytes, went to another project of the repository, or was copied in an earlier change. The `allow` line then names the eval and its floors.

## Limits of a run against a real service

- Code that calls a service and has no `service` row is not found. A row that is removed or gets another kind asks for nothing, and only the review sees that.
- The program cannot see which service or environment a script or an MCP call reached. It refuses only the whole names `production`, `prod`, `prd` and `live` in the row, so `production-eu` passes. A script that does not read `HARD_ENG_SERVICE_ENVIRONMENT` can call production.
- The record says what the script reported. A script that reports a call that it did not make passes, and so does a script that talks to a stand-in. The review reads the script.
- The environment of the person goes to the script. A variable such as a proxy or a base address can point the script at a stand-in, and so can a `.env` file or a `preload` of `bunfig.toml`, which Bun reads by itself.
- A record stays good when something changes that the script does not import: a file that it reads by its path, `.env`, `bunfig.toml`, an installed package, the lock file, or the service itself. A file that Git ignores counts only when a relative import names it, so one that a package of the project brings by its name does not.
- An imported file that Git ignores is compared in the folder of `--root`. Another working tree can lack it, and then the row asks for a run there. It is read after the run, so a change during the run is not seen.
- A row that the base holds unchanged needs no run, also when its script or the code that it calls changed since.
- A row counts as unchanged only in the same criteria file, so a landed file that moves to another path asks for its runs again.
- A record of an MCP call holds while the row is the same, so a later change of the code does not ask for a new call.
- A call is heard only in the project of the folder where the agent works. An agent in the main checkout with a row in a linked worktree gets no line and no record, and `verify` asks for the call again.
- A file that a script starts as a worker or a process, or loads by a name that the text does not show (`module[name]`), is not followed, and the record stays good when it changes.
- A `require` or `createRequire` that the project gives its own meaning, such as `permissions.require()`, is read as a loader. Then the record holds only for the files of its run, and each change of a script picks every test.
- A new ignored file that an import can mean makes the record stale, also when Bun would still load the old one.
- A folder with a `package.json` brings both the file that the manifest names and its index to the record. The pick of tests for a change follows only the index.
- An MCP tool that tells an error as a normal answer counts as a success. Claude Code starts `PostToolUse` only after a tool that succeeded, except for a hook in managed settings, which also gets some failed calls with the error as text. So do not install this hook as a managed setting.
- A failed call takes a pass away only when the client tells the hook of it. Claude Code tells none for a call that the person refuses or cancels, or that fails the check of its input. Codex documents no event for a call that gives no result.
- A run of `hard-eng service` that the person ends, or that cannot start, records nothing, so an earlier pass stays.
- A call in Antigravity writes no record: its documentation does not say that the event of a failed MCP call carries an error.
- A record lies on the machine that made the run. A merge from another machine, or from CI, asks for a new run.
- A run that is killed can leave the folder of its report in the temporary folder. Only the same user can open it.
- A person or a program that writes a file in `services/` of the data folder with the right digests is not told apart from the program.

## Review command limits

- `hard-eng review` cannot know who wrote a reply. The session that made the change can write the reply itself, and it can decline its own points; the output names each declined point with its reason.
- Nothing calls `hard-eng review` by itself.
- A request from one long-lived branch into another, such as a release, needs a clean review of its whole diff like each other request. The program does not trust the reviews of the requests inside it, and names none of them. A request that changes no file needs no review.
- One reviewer reads each round. A second one on the first round, and a check of all outdated dependencies before a review, are not asked for: `check` and `verify` run before and find those faults without a model.
- The brief does not list the old findings that the branch cleared. When a reviewer asks to undo such a line, the next `check` finds the fault again.
- No check reads whether a statement of an agent is true, in an answer or in a message to a person or to another agent.
- Only the last review round is asked for its head and its diff start. A HEAD that went back to an older commit, or a base with another diff start, needs a new round, even when an older round read that diff.
- No form takes a recorded review reply back. A wrong reply is answered with a decline or with the round of the next commit.
- A clean review counts for the given base. A base that is too new gives a smaller diff, and the program cannot know that; the output names the diff.
- Review rounds count for a branch while HEAD holds the last read head outside the base, or while the log that Git keeps of the branch holds it with no point since then where the branch had no commit of its own. With no such log (switched off, expired, or lost with a deleted branch), a rebased or amended branch starts at round 1. So does a branch that was set back to the base and committed again, a branch with a new name, a branch in a clone folder that was moved or renamed, and a branch with a read head that the clone lost or that Git cannot compare with the base.
- When a branch name is set to another branch with commits outside the base, and not to the base, the old rounds still count for it. So do the rounds of a merged branch while the given base is older than that merge. The old points then show in the brief and can give `change approach`, but never a clean result for a head that no round read.
- Rounds that were read for one base can stand beside the rounds for another base. A review call shows the points of one set only, so an open point that a round found with another `--base` does not block it.
- A review reply does not have to name each open point: a point that it leaves out counts as repaired.
- A small review round finds rights, payments and data by the words of a path only. A repair of a permission check in a file with a plain name, such as `src/index.ts`, gets a small round.
- A small round after a rebase shows the lines that HEAD has over Git's own merge of the read change with the new base. That the new base changed the meaning of a read line is not told, as for a clean review that holds after a rebase.
- The review does not check that a file or a line of a reply exists.
- A review brief that its diff would make longer than 150,000 bytes gives Git commands in place of the diff: one for each file, or one for each folder when those do not fit. Nothing shows that the reviewer ran them all, the command for a large folder can give more than a client shows, and a file with a `-diff` attribute shows no lines there, so the brief says to read such a file itself. The list of changed files, the points and the commands of very many folders can still make a brief longer than 150,000 bytes. A small round whose new lines alone are longer than that, with their escapes, becomes a round of the whole diff. More than 500 new files are not named a second time beside the list of changed files.
- A file of `hard-eng install` that another version of the program wrote stands in the brief like each other file. The executable bit of a new one is not told.
- The end mark of a brief shows that the reviewer got the end of the brief, not that they read all of it. It is worked out from the diff text, so a reviewer who knows the rule could write it without the brief.
- The program does not know which model read a change. A reply could state a name, but nothing would prove it, so the brief asks for none.
- A commit of documents only after a clean round needs no new round while the base is the same. After a rebase with such a commit, a small round is needed. A commit of a criteria file always needs a round. So a document that had an open point, was deleted before a clean round and is then put back needs no new round.
- A document at the top or in `docs/` counts as one also when a program or a test reads it, and so does a `.md` file of a project with no `package.json`, `pubspec.yaml`, `pyproject.toml`, `setup.py` or `setup.cfg`, such as a Rust crate, or with a `pyproject.toml` that holds only settings of tools. A file that an instruction file names only in words, as in "read docs/style.md first", counts as a document too. A `package.json` with `workspaces` at the top makes no package of the top.
- A merge commit of two branches with a read head each gets no brief of its own: the review goes on from the rounds of the branch that HEAD is on, and the lines of the other branch are new.
- `hard-eng review` takes no brief and no reply in a clone that lacks objects of the diff, such as a partial clone; the refusal names the `git diff` that gets them. When only an older read head lacks objects, its rounds do not count, and the brief says that Git cannot compare them.
- The review brief shows no content of a binary file, and Git takes a file as binary when it has a NUL byte near its start. For a submodule it shows only the two commit ids.
- An escape in the review brief, such as `\u{1b}`, looks the same as a file that holds these characters as text.
- The question about hidden errors comes from the form of the code. On 180 places that one reader had judged, it came for 23 of 26 real faults, 34 of 39 doubtful places and 33 of 115 harmless ones. The reviewer decides which is which.
- The question does not come for a handler with more than one step, such as a log line and then `return null`, for a handler that only sets the fixed value (`catch { rows = [] }`), for a handler that is a named function (`.catch(ignore)`), for `.then(ok, failed)` or `.onError`, or for an error that is hidden in another way than `catch`, `except` or `.catch`. It also does not come when the awaited value is a plain name (`await started`), or for a Python call with no `await` other than the reads, web clients and `subprocess` that README.md names.
- The question looks at the lines of the handler. A new outside call in an old `try` with an unchanged handler gives none, and a handler with only a new indent gives one. A file that moved with no change gives none; in a file that moved and also changed, each handler counts as added.
- A cleanup, a body read and a web client are known by their names, so `deleteAccount` counts as cleanup, and an own function with the name `parse` counts as a parse.
- A handler in a part of a file that the grammar cannot read gives no question. Neither does a file that is not UTF-8 or that has a NUL byte. The brief does not say so.
- The questions about calls to an AI model come for known kits and known addresses only. An own wrapper, an agent framework, embeddings, an address that is read from a setting, and a model that runs on the device give none.
- An image made by a generator is found only by what the file says: an origin record, a generator name or its settings, in a PNG, JPEG or WebP. A host or a build step that removes the metadata removes the sign, and a compressed text part, AVIF and HEIC are not read.
- A prompt counts only in the file that holds the call. A prompt in a file of its own, in Markdown or in a database gives no question, and neither does one that is joined from short texts. A long message for a log or a person in a file with a call counts as a prompt.
- A changed line in the body of a request counts when the address stands in the same call. When the address stands in a constant, only a change of the constant or of a prompt counts, or a value that the same call uses beside a part of the address.
- A value outside of the call counts when the call uses its plain name and the same file writes the value out, also as a default of a parameter or in a later `model = "b"`. These give no question: a value of another file, a field such as `this.model`, `prompts.short` or `Prompts.short` of a class, one that a function gives, such as `buildMessages()`, one that is added by a call, such as `messages.append(...)`, two names that get values at once (`model, text = "a", "b"`), and a text with two methods behind it. In a Dart loop the name of the loop does not hide a value of the file.
- An address in a text that is only shown or listed, such as a help link, counts as a request. So does a call of another library that has the name of a known call and names a `model`. A long list of class names or an SQL text in a file with a call counts as a prompt.
- `hard-eng review` takes the answer of `git status` with the settings of the repository, the person and the machine. A new file that an ignore file or `status.showUntrackedFiles` hides there, and a submodule change that an `ignore` setting hides there, does not stop the brief, and the reviewer does not see it.

## Agent hooks

- The guard does not see a command in text that is built at run time and then run (`eval "$x"`, `bash -c "$x"`), text that a program other than `echo` or `printf` pipes into a shell, the text of a `trap`, a script file, an alias, a function from another file, or the `repeat` loop of zsh. The grammar cannot read `for x in a b; { ... }`, so a `git push` in it is refused. A program that the guard does not know can start a command from its last words (`flock x git push`, `find -exec git … ;`), so each `git`, `gh`, `glab`, shell, `kill`, `pkill` or `killall` among them, and each word after `--`, is judged as such a command. A program that only prints or searches is left out, and so are the words after one that runs elsewhere (`docker`, `kubectl`, `ssh`; `src/guard/carried.rs` holds the list). So a word that only looks like such a program, such as a lock file with the name `ssh`, hides what follows it. The guard can refuse words that no program runs there (`cargo test -- git commit -n`), and it passes a part that is built at run time. When more than 50 commands can start in the words of one program, the guard refuses it as not readable. Of piped text it reads the words of each `echo` or `printf` that stand in the command, not the value of a variable (`echo "$C" | sh`), not what `printf` makes of `%s` and another word, and not a pipe into a function. It does not look into `git rebase --exec`, `git submodule foreach`, `make`, a command that stands in one quoted word (`watch "git …"`), or a program in another language that starts one.
- A variable counts as built at run time when a place that sets it holds another variable or a substitution (`A="$B x"`, `for b in $LIST`; only a plain `b="$1"` is followed), when the text sets it with `read`, `mapfile`, `getopts`, `let`, `printf -v` or `select`, with `+=` or `${x:=y}`, as an array, in arithmetic or with an option of `declare`, or when the text unsets it. Each `${...}` that holds more than a name does too, such as `${x:-y}` or `${x:+y}`, and `export "$name=x"` makes every variable count so. So do `"$@"` and `$1` to `$9` in a function that uses `shift` or `set`, or that another function starts, and each word that would take one command text over 1000 combinations. In a here-document each variable does. Such a word passes where it can hide an option: `git commit $x -m y`. A value from a branch that may not run, a subshell, another function or the front of a call of a function can count too, so the guard can refuse a command that the shell would build in another way. In a function, a variable that is set only after the function counts as not known. A change of a variable in a sourced file, or by `eval` whose words do not start with `name=`, is not seen. An `IFS` that the text does not give counts as space, tab and newline, and an empty word between two other signs of `IFS` is dropped. In the call of a function, an unquoted word that is not known counts as one word. `local x` without a value, and a name that is itself built at run time (`read "$name"`), are not followed.
- The guard knows `git`, `gh`, `glab`, `kill`, `pkill`, `killall` and the deploy tools of its list. It does not judge a direct request to the host with `curl`, the tools of an MCP server, `git send-pack`, a hook manager that is switched off by its own variable, or a file in the hooks folder that is changed or removed.
- A stop by name through another program (`fuser`, `taskkill`, `docker exec`, `process.kill`) passes, and so do PIDs that come from a file, a function, an array, `mapfile`, `lsof -c <name>`, or a list of `ps` that only `sed` or `awk` without a `/…/` pattern filters. A `pgrep` for a full path that only one agent uses is refused too.
- The guard does not know who changed a file, so it refuses staging without a path also when one agent works alone in the folder. It does not see that the session itself is in a folder for temporary files: name the folder in the command (`cd /tmp/x && git add -A`). A `git init` or `git clone` anywhere in one command text lets each staging in that text pass, and a `cd` to a temporary folder in a subshell, or a `pushd` that `popd` ends, counts after it. `cd $_` is not followed. Plain `git stash`, `git add "$x"` and `git add -N .` pass.
- A deploy passes after a program that the guard does not know when no `--` stands before it (`dotenv vercel --prod`), and in a form that is not in the list: `vercel dist --prod` with a folder that has no `/`, a package script, `make`, a script file, `wrangler versions deploy`, `wrangler secret put`, `vercel redeploy`, `fly secrets set`, `supabase config push`, a `fastlane` lane with another name, `kubectl` with a context that is chosen before or whose name does not hold the word `prod` or `production`, or holds `non` or `pre` as a word beside it. `yarn run <name>` and `bun run <name>` count as the tool of that name, also when the project has a script with the name. The present documentation of `supabase db push` names `--remote` for the linked project, and earlier versions push there without a word, so the guard refuses it without `--local`, `--stack` or `--dry-run`. `terraform apply` is refused for each workspace. A word with `localhost` or `127.0.0.1` makes a command local.
- A script with production values: the guard knows the values only by the name of their file. Values that are already in the environment, in the keychain, in the script itself, in `.env` or behind `doppler run --` pass, and so does a file that is named only as an argument of the script. A build script that Bun starts with `NODE_ENV=production` beside an ignored `.env.production` is refused on a work branch, because the program cannot tell a build from a script that changes data. Commit the file when its values are public, or build on the host. A package script that `run-s`, `npm-run-all` or `concurrently` starts is not followed, and neither is one that `turbo` or `nx` starts. A filter of a workspace that is a pattern, or names no package, counts for each package that has the script. A tool that changes a database by itself, such as `prisma migrate deploy` or `drizzle-kit push`, passes, and so does a request with `curl` or a container that gets the file. It cannot see that a plan names the change or that somebody counted the rows before: the merged pull request stands for the plan. The base branch is the one of the last fetch. A text for a database counts as a write by its words, so a read of a column `update` is refused, and a function that writes behind `select` passes unless its name starts with `insert`, `update`, `delete`, `drop` or `replace`. A text that another program than `cat`, `echo` or `printf` pipes to a database, such as `gunzip -c dump.sql.gz`, passes. Values that come through a loop with `read`, through `xargs`, or through `flutter run --dart-define-from-file` are not seen. A name of such a file that is only read into a variable, as in `N=$(wc -l < .env.production)`, counts as a load, so the script after it is refused.
- `hard-eng rows` compares what the two exports hold. A row that the export leaves out, and a change between the two exports by somebody else, are not told apart from the change itself. It compares the text of each value, so two exports with another format of numbers differ.
- A merge of another repository (`gh pr merge -R`, `cd ../other && gh pr merge`) from a session in a Hard Eng project is refused, because the guard looks only at the project of the session.
- A wait: the guard judges each `sleep` alone and does not add them up. A `sleep` that takes its time from the list of its loop counts with the sum of the list; in text that a shell runs (`bash -c "sleep $d"`) the greatest value counts in each round. A list or a bound that the text does not give counts as 30 rounds, and a `sleep` in a loop that it does not give as 5 seconds. A `while`, `until` or `for ((…))` loop has no end, except when it changes a variable with arithmetic, `let` or `expr` and compares it with something, or when it compares `SECONDS` or `date +%s` itself; a variable that holds the passed time (`t=$((SECONDS-start))`) counts as 30 rounds or as no end. The rounds are then the distance from the last number that the text gives the variable before the comparison, divided by what one round adds or takes away. A multiplication counts as a step of 1. Of more than one comparison the longest counts, also when it does not end the loop. `while ((n--))` compares nothing, so it has no end. A `sleep` in a function that a loop calls counts once. In a program in Python, JavaScript, Perl or Ruby that stands in the command (`-c`, `-e` or a here-document), the guard counts `sleep` and a promise of `setTimeout`, each alone, in the loops around it: a list, a bound, a step and a clock (`time.time()`, `Date.now()`) that the text gives count as they stand there, also through a name that gets one value. A loop without a bound in the text counts as 30 rounds when it goes over a list or compares something, only once for such loops in one another, and else as endless, also when a `break` ends it or a thread runs it. A `setTimeout` counts only when it ends a promise or gets the time first, also when that promise is one side of `Promise.race`. A wait in a function that a loop calls counts once. Perl and Ruby have no grammar here: a wait counts where a statement starts, a variable has no known value, a Ruby loop without a brace holds all that follows it, and `each` counts as no loop. A function of the program with one parameter that makes a promise with `setTimeout` counts as a wait where it is called. A script file is not read, and neither is a wait that another program carries (`flock x sleep 100`, `doppler run -- sleep 100`). A wait by another program (`gh run watch`, `tail -f`, `wait`) passes. Codex gives no field for the background, so there only `&` counts. In Antigravity the guard refuses no wait: it does not use the fields `WaitMsBeforeAsync` and `IsDaemon` of that client.
- An approval with its event in a file (`gh api … --input review.json`), from `jq -n` or from `<(…)` passes. The guard reads what `echo` or `printf` pipes into `gh` or `glab` only as the words that stand there. A comment body that the shell builds, such as `gh pr comment 5 --body "$(cat reply.md)"`, passes: the shell does not run the text that a substitution gives, and the guard cannot tell it from `"$(git rev-parse HEAD)"`.
- `gh api graphql` with its text in a file, or in a variable whose value is not known, passes, because the guard does not read it. So does a forced change of a branch whose `force` stands in such a file, and a GraphQL `deleteRef` or `updateRef`. `gh api "$url"` without a write option passes too.
- `git config core.hooksPath <folder>` passes for a folder inside the repository. The guard does not check that the folder exists or holds a hook. `git -c core.hooksPath=…` passes for a subcommand that starts no hook which checks a change, such as `git worktree add`, `git add` or `git log`. A subcommand that the guard does not know is refused with it.
- A start of a workflow on the host is judged by the words of the command. The guard does not read the workflow, so one with another name and no field that names production passes. `glab ci run` is not judged.
- When `hard-eng.json` names another base branch than the default branch of `origin` does, the guard protects both. A script then gets production values only when it is on both. The turn end judges against the one that the file in the folder names, and says once in a session that the two differ. Where the clone has no `origin/HEAD`, nothing is compared.
- `decide` leaves a change of `.github/workflows`, `.github/actions`, `.he` and `hard-eng.lock` to a person. A local action in another folder, or a script that a workflow starts, is not seen.
- When the base branch is not known, `hard-eng.json` cannot be read or Git does not answer, the guard protects only `main` and `master`: a force push to another branch passes, also when it is the base branch.
- Each client lets the action go on when the hook does not answer in time, ends with another code than 0 or 2, or is not found. A panic of the hook ends with code 101, so the action goes on; an input that it cannot read ends with code 2, which refuses the call in Claude Code and Codex. Antigravity ignores each code but 0, so there an unreadable call gets a refusal with code 0, and a turn end with an unreadable input goes on. So nothing is checked when `hard-eng` is not on the `PATH` of the client.
- Codex skips the hooks until the person trusts them, and again after each change of a hook. `[features] hooks = false` in its settings turns them off, and in a worktree it can read them from the main checkout. Claude Code runs project hooks only in a folder that the person trusts. Install reads `disableAllHooks` only in `.claude/settings.json`, not in the local file or in the settings of the user.
- Claude Code ends the turn after 8 blocks in a row with no tool call between them (`CLAUDE_CODE_STOP_HOOK_BLOCK_CAP` changes that). The Codex page gives no such number. Codex gives the model about 2,500 tokens of a reason and puts the rest in a file.
- Antigravity runs the hooks of a project only after the person trusts each of its folders. It shows the person none of the lines that the other clients show, such as a check that did not finish: the turn then ends with no words. Its `Stop` event says only that background work is running, not that a helper is, so a failure then blocks as at each other turn end.
- An edit by another session, by the person or by a helper in the same folder counts as an edit of the session. Only Claude Code names the running helpers in its `Stop` event. A helper in Codex or Antigravity needs its own worktree.
- The line about owed tests reads the record of the tests and not their input key, so it stays away after a change of only ignored files, such as installed packages. The agent does not see it.
- A session that changed only ignored files, such as installed packages, counts as one that changed nothing. So does one that commits on another branch and goes back to the first: the push of that branch asks for the passes of its files. An edit in another folder or clone is not seen: the turn end says once that its own folder has no change, and in Antigravity it says nothing.
- When a check is stopped, `js-format` and `js-lint` are kept when they had passed, so the next run does not start them again. A turn end that was out of time once, also only because the machine was busy, checks nothing for the same inputs until a run by hand ends. A stop during the type job loses the packages that it had finished. On a system without `/proc` and not a Mac, only the tools are stopped; a Git command that the check started can go on until it ends by itself. A program that a tool detached from itself (`setsid`) goes on everywhere.
- A person who starts work on an integration branch, such as `develop`, names it in `base_branch`. Without that, the turn end judges all changes since the default branch.
- When a session pushes to the base branch, the turn end judges from where that branch stood before the first push. It reads this from the reflog of the remote branch, so a push of another session in the same clone counts too when this checkout holds its commits, and so do commits of others that came after the first push.
- A command of the PowerShell tool is read with the grammar of Bash.
- The commits that a branch held when its session started are not judged at a turn end, also when an earlier session of the same work made them. `check --base` with the merge base, the pre-push run and CI judge them. The type job reads whole packages, so an older type fault in a package of a changed file still blocks. A session start in Antigravity takes the commit of that moment each time.
- `SubagentStop` is not wired: only the end of the main turn is checked. Claude Code starts no `PreToolUse` for a command that a skill puts into its own text.
- The rule on question cards knows English phrases and no meaning. Another wording passes, and an ordinary question can match. A card is refused each time, until its words change or `hard-eng ask` stores its question. A card whose offer stands in backticks inside a longer question passes.
- The words of the last message are not read. An agent that promises to look again later, with nothing set to wake its session, is not stopped. A list of phrases was tried on messages that its writer had not seen: it found 0 of 60 empty promises and stopped 1 of 160 honest messages.
- A guess that is written as a fact, a task that ends before what the person asked for, and work that stops while other work is open are not found: no field of the client says it.
- Before the first push, "no branch of `origin`" means none that this clone knows. In a clone that never fetched a remote with branches, the turn end judges the whole tree.
- The session start reads only whether the pre-push hook holds the line of Hard Eng. It does not run the hook, and it says nothing for a project folder with no remote.
- The turn end needs a remote with the name `origin`. `check` reads a JavaScript workspace or a Dart package. In another project, also in a single JavaScript package, the turn end checks nothing and says so once for each state of the files. A change that takes the check of a project away blocks once in a session.
- A test counts the Git programs that each hook starts, in a clone and in a linked worktree. It does not count opened files or the time, and no command measures a hook of two versions against each other.
- When the state of a session cannot be stored, the turn end blocks only when the client says that no Stop hook has made this turn go on yet.
- The count of the work of a hook sees the start of Git and the processor time of the program itself. It does not count another started program, a Git that is started by its full path, an opened file, a wait or the time of a tool, and it runs on Linux only. Up to 100 ms more processor time passes, at a turn end with a new fault up to about 400 ms. In a push up to 300 ms more passes. The person's message, an answered question and a push with no stored result are not measured.

## Questions and answers

- A record of an answer is evidence and not proof. Another program of the same user can write such a file or start the hook with made-up input. The guard refuses the plain forms of that in a shell command. It sees none of it in a script, in a tool that edits files, or when the folder is reached through a variable or `cd`. A yes that has to hold against a forger comes from a review on the host by a login that no agent has.
- The hook sees the words of the person, not what the person read. When the agent shows another text than the one that `hard-eng ask` printed, the yes is stored for the stored question. The record holds that question, so a reader can compare. A helper inside a session has the id of that session, so a question that a helper asks and never shows opens there too, for one message.
- After an answer, a bare `no` or `stop` changes nothing. The person changes an answer with the id.
- An agent chooses the `kind`. A choice that is really an act can be taken by the standing answer, but it never counts as a yes to an act.
- Claude Code can end its question tool by itself after a time (`askUserQuestionTimeout`, off by default) and hand in what was selected. The hook cannot tell that from an answer.
- A client that an agent starts, such as `claude -p` or `codex exec`, fires the same event as a message of the person. The guard refuses the plain forms of an answer there. It does not see words from a pipe or a phrase of refusal.
- Claude Code gives a scheduled prompt in the same event as a typed one, with no field that tells them apart. The hook compares it with the tool calls in the transcript of the session. It does not see a task that another session scheduled, or a transcript that cannot be read. No such comparison is made for Codex.
- The known notices are a closed list. A notice in another form is no clear answer and approves nothing, but it ends the time in which a bare answer counts. A known notice does not end it, so a bare `yes` that is meant for something that the agent asked after such a notice goes to the stored question.
- Antigravity has no event for a message of the person. Its events carry the field `lastUserInput`, which does not say who wrote it or when, so the hook does not read it. A question that is asked in Antigravity is answered in Claude Code or Codex with its id.
- `hard-eng ask` knows its session from `CLAUDE_CODE_SESSION_ID`, or from `CODEX_SESSION_ID` or `CODEX_THREAD_ID`. The names for Codex come from its source and are not on its documentation page. With none of them, or with those of both clients, only an answer with the id counts.
- The phrases are English. A person who writes in another language answers with the number.
- When the VS Code extension puts the open file or the selected text before a message, the message is not a clear answer. The question tool still works there.
- An answer is kept up to 4,000 characters. The files stay until a person removes them.
- When the project folder moves, its answers are not found, because the project is known by the path of its Git common folder. Another clone has its own answers.
- An input that the hook cannot read ends with exit code 2. For a message of the person, Claude Code and Codex then hold the message back and show the reason.
- `hard-eng ask --standing-off` needs no word of the person, because it only takes a permission away.

## Reuse of a Dart result

- Storage stays off for an analyzed Dart file under a `pubspec.yaml` inside the app that the package list does not name, or under a `.dart_tool/package_config.json` inside an external root. Dart can give a name there another meaning. A package that the list of the app names is stored, and so is one with a list of its own beside a `pubspec.yaml` that Git does not ignore. A list of its own that cannot be read, or that lies in a folder with no such manifest, switches storage off.
- No analyzer plugin runs, in the old form (`analyzer: plugins:`) or in the new one (`plugins:`), so its findings are lost and a line names it. `dart analyze --help` does not list the option `--no-plugins`. The versions 3.12.0, 3.13.0, 3.14.0 and 3.14.5 take it, and 3.8.1, 3.9.4, 3.10.0 and 3.11.0 do not. A version before 3.12.0 starts without it, so its plugins run, and a plugin that the settings name switches storage off there. An include that is missing or circular, or whose real path is in no folder that the key covers, and a settings file that cannot be read as YAML switch it off too. In a pub workspace the file of the workspace root is judged by the same rules, because Dart takes its exclude list for each member. No other settings key does, known or not: its bytes are in the key.
- The analyzer keeps what it worked out in `analyzer` of the machine data folder, one folder for each SDK, as `dart analyze` does by itself. It names each entry by the content that it comes from, but it has no check for an entry whose bytes changed later. When a run with that folder gives no report, a second run starts with an empty one. A machine of CI starts with none.
- The key holds the bytes of the whole repository, of the SDK and of each package folder that the list names, also of the packages in the pub cache. So a change to a file that the analyzer never reads also gives a new run.
- Dart searches no folder below the app whose name starts with a dot, and no folder that the settings file of the app excludes. Settings, manifests and Dart files there are not judged, but each one that another file imports is. The one dot folder that Dart does read is `.dart_tool/build/generated` beside the package list: a file there stands in for the source of the same path, and its imports are judged as those of that source. A link in that folder switches storage off. Of the exclude patterns the program follows only plain names with `/**` at the end, such as `build/**`, in the settings file itself. With another pattern, or one from an included file, the folder counts as read, so a lost include in it switches storage off. This was tried with Dart 3.14.5. An older SDK was not tried.
- A link that points outside the repository or a package, or at nothing, switches storage off, with one exception: a link of the Flutter tool directly in `windows/flutter/ephemeral/.plugin_symlinks`, `linux/flutter/ephemeral/.plugin_symlinks`, `ios/.symlinks/plugins` or `macos/Flutter/ephemeral/.symlinks/plugins`, below a package in the repository that the list names. It is an input by its text and its target path. The files behind it are in the key when the list names their folder, and when a Dart file imports other files through it, nothing is stored. An app in a folder whose name starts with a dot has no exception. So a link such as `.fvm/flutter_sdk`, a plugin link in an app of the repository that the list does not name, and the header links that CocoaPods makes below `ios/Pods` when they lead outside the project all switch storage off. The four places were not tried with a real Flutter SDK. The interpreter link of a Python virtual environment counts here as in the other keys, by the size and the times of the file.
- Behind a folder link in the app that stays in the repository, the files are judged at the place of the link, as Dart reads them. A further folder link behind it switches storage off.
- In each `pubspec.yaml` of the app that Dart checks, any text that is a path out of the folders that the key covers switches storage off, whatever its key is. This includes a path dependency that `pubspec_overrides.yaml` replaces. A dependency on a package folder that the list names is covered.
- The address of a `@docImport` counts only in files of the repository. A line with this word that is not one complete import switches storage off.
- The package list is the first `.dart_tool/package_config.json` from the app up the folders, as Dart finds it, so the list of a pub workspace counts for its member. A list or a settings file above the repository switches storage off when it is the one that Dart uses. Only version 2 of the list is read.
- A nested repository or a special file anywhere in the repository or in a package folder switches storage off, also in a build folder.
- After a clean run the program follows directives from the analyzed Dart files through package and relative references, whatever the target is called. A target outside the covered folders, or a directive that the parser cannot read, prevents storage. In a file outside the repository only the top is read, up to the first declaration; when a later line looks like a directive, the whole file is parsed. The separate inspection graph chooses files to parse by extension and can miss a further import inside a file with another extension.
- The workflow that install writes gets the SDK and the packages. Another CI must do that itself. The workflow of this repository exercises the TypeScript fixture.
- The written workflow gets the packages in the outermost package folders only. A package below one of them that is no member of its workspace gets none there: name its `pub get` in `prepare`.
- The tests use a small program in the place of the SDK. The real Dart 3.14.5 was run by hand on a project with the folders of a Flutter app, 300 files and 67 packages: 22.1 s for the first check and 0.64 to 0.76 s for the next four. No real Flutter SDK and no Flutter package was in that trial.
- One line stands for the generated files that are missing and that Git ignores. It counts a file only when its name ends in `.g.dart`, `.gr.dart`, `.freezed.dart`, `.mocks.dart` or one of the `.pb*.dart` endings in `src/rules/generated.rs`. Another missing file, such as `app_localizations.dart` or `injection.config.dart`, stays a plain finding.
- The line also leaves out the undefined names in each file that reads such a missing file through any number of imports, exports and parts. The program cannot tell if the generated file would hold the name, so a mistyped name in such a file is counted and not printed until the files are there. The report file holds it. Undefined names in other files, and all other findings that a missing file causes, such as an override of nothing, are printed.

## Dead code, copies and complexity

- A class member counts as used when any file reads its name from any value, because Fallow does not follow a value with no known type. So an unused member with a common name can be missed.
- Each export of a file counts as used when another file, also a test, imports the whole file with `import * as` and hands it on.
- A script in a hidden folder is never named as unused, also when nothing starts it.
- The base is judged with the packages that are installed now. When the change adds or removes a package, a finding of the base that comes from its old packages can be missing, and then an old finding is named as new.
- A complex function that gets a new name is new, also when its code is the same.
- A copy that the change makes longer is a new finding at each place where the longer text is new.
- When Fallow cannot read the base, an unused export that this change caused in a file that it does not touch counts as old.
- The risk score takes the cover of whole test runs. A file that is not in the cover counts as loaded by no test. `test-rules` gives it the cover after a passed `js-test`, and leaves generated files out.
- The risk score is no longer the one of Fallow in one case: a function value that is made and never called has no tested line. Fallow counts its first line.
- A one-line function of complexity 5 or more is a finding also when a test calls it, because the report of Bun gives lines and no calls.
- React Doctor is not used. 27 rules of the lint take over a part of its findings. A React fault that only React Doctor names gets no answer.
- The program sets the limits for complexity itself, and Fallow judges copies with its own. A project cannot change them.
- Of the layers of a project only `zones`, `rules`, `coverage` and `preset` in `.fallowrc.json` or `.fallowrc.jsonc` are read. `calls`, `extends` and a `fallow.toml` are not, and nothing says so. A `preset` is read only in the settings at the root, when no other settings state layers. Else `check` names the file as not read, as it does for a file that is no valid JSON.
- A file that a text starts and that the base has too stays an old finding. When the text that starts it goes later, `check` does not name the file as unused. A path that is put together from parts, such as `${NAME}.ts`, starts nothing, and neither does a path without its ending or one of the built file, such as `dist/worker.js` for `src/worker.ts`.
- A complex function with a name that an old one had, in another file that lost it, counts as that old one when no number is higher, also when its code is another. One with no name, such as `export default (n) => …`, needs the same code.
- The types that `supabase gen types` writes are known by their first two exports and a file name with the word `database`, `supabase` or `db`. A file with any other code of its own is a file of a person. Under another name, mark the file in `.gitattributes`.
- A change can loosen the layers and use that at once. It passes, and `check` names the settings file.
- The texts `fallow-ignore` and `@expected-unused` are findings in a string too, not only in a comment.
- A copy between two test files or two mock files is never named.
- The branches of an Angular template count for its complexity, but not for the risk score.
- A generated file with the text `fallow-ignore-file` has no finding, also when nothing uses it.
- A file that only an `.ignore` file above the project hides is `fallow/not-read`, and the answer does not name that file. A Vue or Svelte file that is hidden so is not named at all.
- A test file is `fallow/unused-file` when its package has no `test` script that starts `bun test` and no `@types/bun`.
- A link to a file of the project is judged only for its use. Its text is judged at its target.
- A finding has no place that stays the same when the file changes: `fallow/unused-file` has no line, and `fallow/high-complexity` and the risk score have only the line of the start of the function. So the comparison with the base goes by the file, the name and the text, not by the line.

## Limits of dead code in Dart

- A file that only tests use counts as used.
- A program in `lib/` counts as a start when a line at the left edge holds `main(`.
- The file count is compared, not the names of the files, because the report of Dart Decimate has no list of them.
- The texts that hide a finding are findings in a string too, not only in a comment.
- A name that only native code or generated code outside the project uses can be named as unused.
- When a generated Dart file that Git ignores is not on the disk, a file that only it imports is named as unused.
- Of the layers of a project, `boundary_calls` is not read, and `preset` only in the settings at the root. A file with another `preset`, or one that cannot be parsed, is named as not read.
- A public name in `lib/` outside `lib/src/`, or one that a file there exports, is never named as unused, also not in an app.
- In a package below the top one, an unused public name passes when another package imports a file of the package and holds the same word anywhere.
- The rule `duplicate-export` of Dart Decimate is left out, because it names the usual export for web and native. `dart-analyze` names a true double export. The rule `feature-flag` is left out too: `bool.fromEnvironment` is the usual way to give an app a setting when it is built.
- A package below the top one whose `lib/` holds only `lib/src/`, with no program and no test, has no start, so its unused public names are not looked for. Its files are still named as unused.
- An unused package in `pubspec.yaml` is not named. Plugins with native code, code generators, commands and rule sets are needed though no Dart file imports them, and the tool cannot tell them apart.
- In a package without `publish_to: none`, a public member that nothing uses is not named. A class whose supertype cannot be read is left out as a whole.
- Copied or complex code that moves to another file counts as new there, as in `dead-code`.

## Limits of the test rules

- The floor is for the whole package. A package that is far below 70% fails on each change of one of its files, also a change of a file that is no source, until enough tests are there.
- The floor does not judge a package with no test file of Bun, also one that only Playwright tests. The risk score does judge a changed function there, with no tested line. A change that removes the last test file of a package is a finding of `js-test`, also when only a part of the code that it ran is deleted with it.
- A file that no test loads counts only the lines on which a statement starts, and Bun lists more lines for a loaded file, such as the further lines of a long call, of an object or of JSX. So such a file weighs less than it would after a test loads it, and a package can pass with more untested code than the percent says.
- A file that cannot be parsed, and that no test loads, counts each line with text.
- In a file that no test loads, an import that serves only as a type but has no `type` counts as a line when the file has other code. A `namespace` that holds only types can count one line.
- The risk score judges a function that holds a changed line. A change that only removes lines, also lines of a test, judges no function; the floor still counts the cover of the package.
- The 60 s are the time on the machine that ran the tests, so a busy machine can push a file over. Each test file that ran is judged, not only a changed one. A test file has no way to ask for more time.
- A project cannot change the floor, the score or the time.

## Planted faults and removed tests

- The tests of a fault are those whose imports lead to its file. A test that reaches the file only in another way, such as a test that starts the program as a process, is missed when another test imports the file, so the fault is named as survived. When no import leads to the file, each test is asked.
- A file with an import that the program cannot read is taken to import each file.
- Only the listed kinds of fault are planted. A wrong text, number or constant gets no fault, so a removed test that only checked one is allowed. `+=`, `-=`, `==` and `!=` get none either.
- `+` with a name of unknown type, such as a property other than `length`, gets no fault. A TypeScript type that is not true at run time can make a `-` out of a text join, and a value named `length` is taken to be a number.
- A fault that changes nothing that the code can show, such as a removed log line, survives. A person must read each survived fault.
- A run that a fault made fail is not told apart from a flaky test. A flaky test can kill a fault that no test catches.
- The memory of a run is read from `/proc`, so it has a limit on Linux only. It is looked at 20 times a second, and a run can pass its limit by what it takes in that time.
- Of the files that Git ignores the copy has only the source files outside hidden folders, at most 2,000 of them with 64 MiB together, and none when there are more. A test that needs another one, such as `.env.test`, does not pass there, so nothing is judged.
- A removed case that uses a name that the new code does not export counts as gone, also when the name was only renamed. The other cases of that file are still judged.
- A base test file that does not load for another reason than such a name, such as a path alias to a deleted file, is allowed to go when code that it imports changed.
- A helper of the tests runs as at the base only when tests alone import it and, when it still exists, its folder or name marks it as a helper (`test`, `tests`, `helpers`, `mocks`, `fixtures` and the like). Another helper counts as production code, so a removed case that caught a fault only in it is a finding.
- A case that is made by a function of the file, and removed by deleting the call of that function, is not seen: the `test` call in the function is still there. A name that stands for `test`, such as `const slow = test.if(x)`, is not seen either.
- A removed case that fails against the new code can go when a new or changed test runs the changed lines and any test that stays notices one planted fault in them. That the new test checks the same behaviour is not looked at, and a `beforeEach` of its file counts as its own code. A line that only a formatter moved is not a changed line.
- The removed cases of a file get 60 seconds and 3 GiB of memory against the new code. When they reach one of the two, each of them is a finding, also when only one of them does not end. The memory is read on Linux only.
- A change that only takes a line away, such as a guard, or that changes a file with no code, such as SQL, passes together with the removal of its test. `verify` names the test, and a person must read it.
- A case that changed and kept its title in the same file is not removed, also when it now checks less.
- A case that stood under a condition, in a loop or in a function at the base counts as there when its text is there, also when the condition is false now.
- The parser does not know `export type * from`, `import defer` and a type parameter with `in out`. When the base text of a changed test file has one, `verify` names the file and judges no case that left it.
- Cases that Playwright ran at the base are not judged.
- A removed case that runs much code is judged by a part of its faults only: at most 20, and no new one after 30 seconds in each of the two rounds. A fault that only this case catches can be among the others. `verify` prints how many were left out. The runs without a fault come on top of this time. The changed test files are asked first, and all other tests that reach the code only when these do not catch the fault. The time of such first tests that caught nothing comes on top of the second round, up to 30 seconds. A row that leaves a `describe.each` table is not found.
- A test file that imports a package which left the manifest of its package and that of the root can go when it does not load, also when its other imports are still there.
- A data file of the base is not put back when the new code has a folder, or a file or link on the way, at its place. A removed case that needs it then fails, and can go when the tests that stay run the same lines.
- Two equal cases in one file in groups with the same titles are not told apart, so the wrong one of the two can be judged.
- A test file that reads a file as text, such as a workflow, and that does not load any more after a change of that file, can go. `verify` names its tests and does not judge them.
- A test that goes while its code moves to another folder is only named by `verify`, and not judged, when its old file does not load from the old place any more.
- The last tests of a package can go with their code. Code that they reached in a way that no import and no file name in a text shows, such as a name that is put together at run time, is not seen.

## Dart tests, coverage and format

- The automatic tests use a small program in the place of the SDK, and reports recorded from Dart 3.14.5 with test 1.34.0. Flutter 3.50.4 was run by hand on one app with one widget test: `check` 34 s and then 0.7 s, `verify` 7.4 s and then 0.9 s. No automatic test starts a real SDK.
- A stated Flutter version counts only when it is exact (`3.47.9`, or `3.47.x` for each patch). A channel, a range, an expression, several versions in the workflows and the image of a GitLab job state nothing, and then the `flutter` on PATH is used with no word. A standalone `dart` is not compared.
- A helper in `lib/` can read a Dart file as text, or start a program or an isolate. A test that uses it does not start when only a file behind that changes, unless the test imports the file too, or the helper imports a package for tests. A change of another kind of file in a Dart package, also of a readme, starts all its tests.
- A test that measures time is known by its folder or its name only. Another program, or another project on the same machine, can still run beside it.
- The stage of the merge decision does not reuse a result of the Dart jobs. They run again there.
- Dart gives no count for some code, so these changed lines can pass although no test reached them: a constant or a plain variable as an arm of `? :` or `??` on a line of its own; a `late` local variable whose initializer never ran; constants or plain variables on lines of their own as arguments of a `?.` call that was skipped; after code that always left or threw (a branch, a loop, a call or an `await`), each statement that only declares, assigns or returns constants or plain variables, and each bare `return`, `break` or `continue`; and code on a line that did run. In 17 published packages, 23 of 266 such statement lines that no test reached passed. One reached line was a finding, because Dart itself counts 0 for it.
- When two callbacks or branches start on one line and one ran in two test files, the counts look the same as when each ran once. The callback that never ran then passes.
- When several arms of one `if` or `switch` start on one line and more than one ran, their counts can hide an arm or a callback on that line that never ran. `dart format` puts the arms of an `if` statement and of a `switch` on lines of their own.
- A callback that ran on the line of a null-aware element (`?x` or `...?x`) is a finding while no test gives that element a value, because the two share one count.
- Dart gives an `if` whose pattern ends with a name (`if (x case final y?)`) and the arm that holds this `if` one count. In `else if (x case final y?) {`, a block of only constant or plain variable returns is therefore a finding even when it ran; an `else` block with the `if` inside has its own count. When such an `if` is the arm of another statement with no block, its own arm can pass although no test reached it.
- A field initializer that computes something is a finding when no constructor and no method that is written in the same class or mixin ran, even when a test makes an object of it, because Dart lists nothing for it. This includes a class with methods that no test runs, an abstract class of which only a subclass ran, and a mixin with only fields. A mixin cannot have a constructor, so there only a method that a test runs helps.
- After an import changed, Dart can keep an old compile for one run and write an empty report. A test that imports `../lib/a.dart` by a relative path also gets no coverage. Both read as a file that the report does not list, and the text names both causes.
- `dart test` reports files under `lib/` of the package that it runs in, and in a pub workspace also those of the other packages of the workspace. A changed file with code in `bin/`, `tool/` or another folder is always a finding. Outside a workspace, a line that only the test of another package reaches counts as not reached.
- An unlisted file with code that Dart always lists stays a finding until a test loads it. This includes generated files that hold `coverage:ignore-file`. A changed file that imports a library of the browser, such as `dart:js_interop` or `package:web`, with no other file for the virtual machine, needs no test, because Flutter writes no coverage for a run in Chrome; one line names it. A file that reaches such a library through another file is still asked for a test.
- Tests can be hidden with no trace in the report: by `exclude_tags`, `include_tags` or `names` in `dart_test.yaml`, and by `testOn` on one test or group. No check sees it while the file still has a test case. A test that passes on a retry is passed.
- A test file for a browser only, beside a file for the VM, is left out with exit code 0 and no trace. The run passes unless that file is in the list of files that must have a test case. Alone, it makes the run invalid.
- `integration_test/` is not run.
- A Dart file that the parser cannot read in full keeps each added line, so a line that only the format moved owes a test there.
- In a Dart file that no test loads, a rename onto a name that was declared anywhere at the base still asks for a test, also when both are unrelated.
- A changed import in a Dart file that no test loads asks for no test, also when it brings another function of the same name.
- A test file is left out for its platform only when the expression is understood. One with `?`, or with brackets around anything but other platforms, counts as a test for this system, and so does a file with `testOn:` on each test whose `main` also does something else than to define tests. When Dart leaves such a file out, `dart-test` still fails, because it has no test case.
- A package below a folder `test`, `tests` or `fixtures` is data of a test: no Dart job starts its tests, and one line names those that lie in `test/` of a package above it. A `pubspec.yaml` directly in `test/` or `tests/` changes nothing.
- `dart test` has no flag that stops it from resolving packages itself when `pubspec.yaml` changed. `flutter test` is started with `--no-pub`. So each Dart job asks `dart pub get --offline --dry-run --enforce-lockfile` first, but only when the change touches a manifest or a lock, or when one is newer than the resolved packages. It took 0.2 s for each package with Dart 3.14.5. A yes is kept in the result store for the same manifests, resolved packages and Dart version, so a package that somebody deletes from the pub cache later is not named by this question. Without that only `pubspec.lock` is compared with the resolved packages, and a project with no lock on the disk is not compared.
- Only the files that `slang` writes are compared with their source. An old file of `build_runner` (`freezed`, `riverpod`, `json_serializable`, `go_router`) or of `flutter gen-l10n` passes here when the code still fits it, and CI finds it when it writes these files again. With `obfuscation` and no `secret`, `slang` writes other names in each run, so `dart-analyze` only says that it does not judge these texts.
- Flutter prints its report on standard output. It prints each line of a test with `Shell: ` before it (read from its source), so the output of a test cannot damage an event.
- With `--suppress-analytics`, `dart format` writes nothing to an empty home folder. `dart test` still writes one file there when it is asked for coverage, and this program always asks for it: `~/.local/state/Dart/dtd/<process id>`, with a local service address and the full path of the package. The file stays after the run, and the next run replaces it. `dart analyze` still writes `~/.dartServer/.instrumentation/uuid.txt` there.
- The Flutter version is read for the folder that is checked and those above it. An `.fvmrc` or a `pubspec.yaml` of one app below that folder does not count, so the Flutter on `PATH` is used there.
- `dart format` applies the formatter settings of the project and obeys `// dart format off`. An added `// dart format off`, `// ignore:`, `// ignore_for_file:` or `coverage:ignore` comment is refused in a file that no tool writes, and so is `@Skip(` or `solo: true`, and a rule that is new as `ignore` or `false` under `analyzer: errors:` in `analysis_options.yaml` or in another YAML file of the project with `analyzer:` at the start of a line. A new `include` of a file that already ignores a rule is no finding. An added `exclude` there is no finding: only the changed files that it leaves out are named, not the unchanged ones. A rule set to `false` under `linter`, and one that is taken out of a list which keeps others, is a choice of the project and gets no line. An `include` of a package that takes the place of another one gets a line, also when it asks for more. A `skip:` argument of a test is no added switch-off, but `dart-test` fails for the skipped test.

## Limits of the two apps

- `--closed` is the word of the caller. An app that reads a database, another host, the clock, a random value or its own commit ID can show another page under the same digest. Leave the flag out for such an app.
- The digest does not cover the content of a submodule, which is not in the checkout, a program outside the project such as `/usr/bin/git`, or the version of the operating system.
- Any change in the commit gives a new digest, also one that no page shows.
- Both apps get the same settings, so they share a database that a setting names. A change of its tables by one app can break the other.
- The port is free when it is picked. Another run of `hard-eng apps` does not take it, because the first run holds the same number for UDP, so an app cannot use that number for UDP. Another program can still take it before the app does. An app that then moves to another port by itself is not seen to have moved: the program would speak to the other one.
- The program waits for `/` only. A page that is still being built is the matter of the program that reads it.
- An app that puts itself into a session of its own is not stopped. When the program itself is killed with no chance to act, a process that the app started can live on, and both checkouts stay in the temporary folder. The next start removes them, see "What a killed run leaves behind".
- A second interrupt within a few milliseconds of the first can stop Git while it removes a checkout. `git worktree prune` removes the entry that stays.
- The deploy that `{deploy-url}` tries is a full switch in one moment: no old file is left, and both versions never answer side by side. A host that keeps the files of old versions is kinder than that. Both apps use the data that the project gives them, so a change of a schema between the two versions is not tried. No job asks for such a test: the project writes it, and the review can ask for it. The program sets no oldest browser and no slow network by itself. A test sets both in its own Playwright settings.
- A script that itself names another settings file of Bun, starts Bun without the variables that it got, installs packages or fetches a program is not seen. Leave `--closed` out for such an app.
- A setting that the app prints in another spelling, for example escaped, is not hidden in the last lines. A value that comes from a `--data` file is not hidden at all.
- The install and the build are booked in memory. The two running apps and the program are not, because the program can make a booking of its own and would then wait for its own caller.
- The two apps and the program have no time limit. An interrupt while the command waits for free memory takes effect when the wait is over.
- A process that a build leaves behind is stopped with the build.
- The packages come from the package cache of the person as they are there. A package that was changed in the cache by hand is not seen.
- `PATH` of an app holds the pinned Bun and the folders of the system only. A tool from another folder must be a package of the project.

## Local backend limits

- `hard-eng stack` that is killed with no chance to act leaves the stack running. `hard-eng stack --stop` stops it.
- With a Supabase CLI before 2.110, a stack that was started by hand has no folder label, so it is refused. A stack that this command started is known by its container IDs while one of them is there. Containers that Appwrite starts outside its compose file, such as function runtimes, are not stopped.
- A failure of Compose hides the values of `.env`, `.env.example` and `environment`. A value of an `env_file` or of the shell can still show, and so can a value of under three characters, a number of under six digits, a word such as `true` or `localhost`, and the name of a service, network or volume.
- `--stop` needs the pinned CLI and, for Appwrite, a compose file with no shared name, as a start does.
- The key is given to the Appwrite CLI as an argument, so another program of the same machine can read it while the CLI runs.
- The rule reads the workflows of `.github/workflows`, their local actions, `.gitlab-ci.yml` and its local files. An action, a workflow or a GitLab file of another repository is not read. A reusable workflow or an include of another repository makes the job name the backend as not judged.
- A condition such as `if:` or `rules:` is not judged, so a job that never runs counts.
- A start that a file names and no job is seen to reach stops the block for each job that runs a test runner or a script, also for a job that can never reach it, such as one with a file that nothing uses. A start that is named only in a way with no tool name, such as an own alias or a command that is put together in code, is not seen, and neither is one in a comment line, a document or a lock file.
- A job that runs no known test runner, task runner or script is still refused, although a program of it, such as a build tool of its own, may reach such a file.
- One start counts for each backend of its kind. A `docker compose up` of another compose file also counts.
- A script in another language, a task file or a test config that names a start makes the job name the backend as not judged. So do `nx`, `lerna`, `yarn workspaces`, a command or a path that is built at run time, a script that is not in the repository, and an import of a local package or of a `#` alias.
- A script or a test config is followed to the files of the repository that its texts and imports name. A name that is put together in code, such as `path.join(__dirname, "db")`, is not followed. The same holds for an alias of `tsconfig` other than `@/` and `~/`.
- A program that is not a script of the repository, such as a binary that the job builds or a tool on the `PATH`, is not read. A path under the home folder, `node_modules` or outside the repository is not read either.
- The inputs of an action of another repository are read only for a start that they name. An action with `compose` in its name makes the job not judged.
- An app is a `package.json` with a known web framework or a `dev`, `serve` or `start` script, or a Flutter `pubspec.yaml`. A project that `check` gives no `own-rules` job gets neither finding.
- The compose rule reads the compose file of the folder and its override. Files of `include` and `extends`, and names from other variables, are named as not judged. The label `traefik.constraint-label-stack` is not judged.
- No test here runs Docker. The labels and the output of the real Supabase CLI, the Console calls and key scopes on a real Appwrite server, the push of the real Appwrite CLI and the form of `docker compose config` are proved against stand-in programs only.

## Time limit limits

- The processor time is read once a second, on Linux from `/proc` and on a Mac from `/bin/ps`. A system that gives neither has only the limit for the whole job.
- When `ps` gives no whole answer in 5 seconds, or a sandbox refuses it, that look counts as a system that gives neither.
- `ps` on a Mac does not tell the time of a process that has ended. The program keeps the last reading of each process, so work after that reading does not count against the work limit. A tool that starts at least one process that a look sees in each 300 s counts as moving there, also when it does nothing else.
- The time is not read at the end of a start. A start shorter than a second does not count at all, so a job of many such starts has no limit.
- A process that is started in another group in the moment of the stop can live on.
- A tool that waits on purpose for 300 s with no work, for example for a slow host, counts as a hang.
- A process that left the group of the tool and has no parent in it any more is not counted and not stopped.
- What a process writes later than the short time after the first program of a tool ended is not read. So a tool whose first program does not wait for its own work has that work stopped, and only what the first program reported counts.
- The processor time of a process that ended without a parent that waits for it is lost. A job with many such processes can use much more than its limit, and then only the limit for the whole job stops it.
- The values are fixed. No project can change them, and no run on a very large project has tested them yet.
- The agent host or CI can stop the program earlier with its own limit. Then no line of the program tells it.
- The two apps and the program of `hard-eng apps` and the read of a report have none of these limits.
- A start of Git or a build of `apps` also counts as hanging when its work is done by a server that is not one of its processes, or when it waits for a person, a remote or a hook for 300 s. `setup` runs `git commit` with the hooks of the person.
- When a limit stops the Git that only asks for the folder of a repository before a change of the clone is read, the message says that Git is missing.

## Supply chain checks

- The jobs `secrets` and `packages` judge the project folder, so a changed file of the repository outside that folder is not scanned.
- The tests use a stand-in for each tool. The real tools were run by hand on Linux x64. On macOS only the hashes of the downloads were compared with the publishers' records. The signature of Kingfisher's record was not checked.
- On a push to the base branch the stage job has no fault list, so the key of `packages` is never equal there. A push that changes a lock file or package file always starts the host job `check`.
- The secrets scan takes about 0.6 seconds in each check of a new state, so also at each turn end after an edit. It takes about 3 seconds more when a line can hold a secret: an edited line, a line up to 30 lines from one for the rule `betterleaks.generic-api-key`, or any line of an edited file for a rule other than `betterleaks.generic-api-key`. The first scan has the patterns of the scanner and none of its filters. Nothing was missed in a comparison with the full scan over about 24,000 files, in which 449 of the 610 rules had a finding. The other rules were compared by reading the source of Kingfisher 2.23.0.
- A change that brings no package needs no fault list: `bun.lock` names only packages that the one of the base names too, with the same version and the same registry. Old faults are then counted only when a list of the last 24 hours is stored. When Git ignores `bun.lock`, the base has none, so each package counts as new. Other lock files, such as `package-lock.json`, start no job. A `bun.lock` in an inner folder that is not `node_modules` is judged when the change touches it, with the `bunfig.toml` of its own folder. A newer fault list is asked only about the lock of the root. An inner `package.json` with no lock beside it is not asked for one. After a move of the inner folder its old faults count as new. An inner lock that cannot be read, also a made-up one of a test, stops the change: a test can write such a file at its start. A lock that is only staged is not judged.
- The secrets check reads the files that the change holds against the base. It also reads each file as the commits after the base wrote it and as it is staged, when the file in the folder has another state, and names the commit of a secret there or says that it is staged. In a run for a push to the base branch the step "rewrite that commit" cannot be done any more: replace the key where it is used. A run that compares with the empty tree reads no commit. What a shared branch of the remote holds is not read, because nobody may write it again: `main`, `master`, `develop`, `development`, `dev`, `trunk`, `next`, `stage`, `staging`, `prod`, `production` and the `base_branch` that the `hard-eng.json` of the base names. So the change that brings this name is not excused by it. The name counts on each remote, so a branch `next` that a person pushed to a fork is not read on that person's machine. A clone that lacks a commit of the branch is refused with the step that fetches it. The target of a link is not read in an earlier commit. A line that the base or the file in the folder holds is not reported for a commit or as staged. The same holds for a secret of at least 8 characters that the same file of the base holds in another line, such as an old key whose line one commit renames and a later one takes out. It does not hold for a rule with two parts, such as an AWS key, because the scanner names only one of them. A secret on an unchanged line of a changed file is not reported, unless the change completes it. A change within the distance of a rule with two parts reports an old secret again: any edit within five lines of an old AWS key ID does.
- The secrets check also names a path of one machine and the ID of an agent session in a changed line of a file. It reads no earlier commit and no commit message for them. It knows three forms of a path: `/Users/<name>/` and `<drive>:\Users\<name>\` with anything behind, `/home/<name>/` only before a folder that people have (such as `projects`, `Documents` or a folder with a dot), and the temporary folder of macOS. So `/home/<name>/shop/` passes, because a web site has such paths too. A name that stands for anyone (such as `alice`, `user`, `runner` or `yourname`) or has fewer than three letters is no finding. A path in the code of a test (by the name or the folder of the file) is no finding either, because a test of a tool for one machine makes up such a folder. Neither is one in a container file, a compose file or a CI file of GitHub, GitLab, CircleCI or Jenkins, because it names the folders of the machine that it gets. So a real one there passes. An address of an app that starts with `/Users/` and a word such as `settings` passes, and with another word it is a finding. Not found: a path under `/mnt/c/Users/`, in an address with a scheme of an editor, in percent code or with `-` for `/`, a name with a space or a letter outside ASCII, and a path that ends with the name. A renamed file names its old paths again. A session ID is found only in the form of Claude, `session_01` or `cse_01` with at least 20 letters or digits. In 4,144 files of this repository's Python version two lines were named, both made-up input of a test.
- The secrets check finds what the rules of Kingfisher 2.23.0 find, with their lists of example values. It has no allow list: a false finding is removed by changing the line. A key store with another ending than `.p12` or `.pfx` is not found. A private key is found only when it has the form of a key. A value behind a type (`token: string = "..."`) and one that stands as a fallback (`env.TOKEN ?? "..."`, `||`, `or`, `getenv("TOKEN", "...")`) is also given to the scanner directly behind its name. A default of a shell or compose file (`${TOKEN:-...}`), a value with another type, and a fallback with a call or a line of code between the name and the value are not. A trial on 20,000 source files wrote 1,626 different lines anew, and none gave a finding. A key in the name of a file or folder is found when the change adds a line to the file, not when it only renames it, and the finding prints the name. The name counts also when the base has it already. A fallback in brackets, `env.TOKEN ?? ("...")`, is not found. Under a name with a common word such as `key`, a UUID or a hash in hex digits is no finding when the name ends in `Id`, `Hash`, `Digest`, `Checksum`, `Fingerprint`, `Etag`, `CacheKey` or `IdempotencyKey` and does not say `secret` or `password`, and a UUID in the code of a test never is. So a service key that is a UUID passes in a test. The key of a Google service in `google-services.json`, `GoogleService-Info.plist` and `firebase_options.dart` is no finding, because each shipped app holds it. A secret that a file holds in another packed or encoded form can be missed: a compressed part of a PDF or an image, UTF-32 without a byte order mark, and bzip2, xz, Zstandard, 7-Zip or RAR data that does not start the file or a member.
- The secrets check reads the files that the change holds against the base. It also reads each file as the commits after the base wrote it and as it is staged, when the file in the folder has another state, and names the commit of a secret there or says that it is staged. A run that compares with the empty tree reads no commit. What a shared branch of the remote holds is not read, because nobody may write it again: `main`, `master`, `develop`, `development`, `dev`, `trunk`, `next`, `stage`, `staging`, `prod`, `production` and the `base_branch` that the `hard-eng.json` of the base names. So the change that brings this name is not excused by it. The name counts on each remote, so a branch `next` that a person pushed to a fork is not read on that person's machine. A clone that lacks a commit of the branch is refused with the step that fetches it. The target of a link is not read in an earlier commit. A line that the base or the file in the folder holds is not reported for a commit or as staged. A secret on an unchanged line of a changed file is not reported, unless the change completes it. A change within the distance of a rule with two parts reports an old secret again: any edit within five lines of an old AWS key ID does.
- The secrets check also names a path of one machine and the ID of an agent session in a changed line of a file. It reads no earlier commit and no commit message for them. It knows three forms of a path: `/Users/<name>/` and `<drive>:\Users\<name>\` with anything behind, `/home/<name>/` only before a folder that people have (such as `projects`, `Documents` or a folder with a dot), and the temporary folder of macOS. So `/home/<name>/shop/` passes, because a web site has such paths too. A name that stands for anyone (such as `alice`, `user`, `yourname` or `xxxx`), an account of an image or a build machine (such as `runner`, `nextjs` or `pptruser`), or a name with fewer than three letters is no finding. A path in the code of a test (by the name or the folder of the file) is no finding either, because a test of a tool for one machine makes up such a folder, and neither is one in the snapshot that a test writes (`__snapshots__`, `.snap`, `.ambr`). One in another file of a test, such as `fixtures/answer.json`, is a finding, because an answer that was recorded holds the folder of a real person. A container file, a compose file and a CI file of GitHub, GitLab, CircleCI, Azure, Bitbucket or Jenkins name the folders of the machine that they make or get. So a real one there passes. In the start script of a container (`entrypoint.sh`), in `.devcontainer.json` and in a file of Kubernetes (with `apiVersion:` and a `kind:` other than `Config`) only a path under `/home/` passes, also a real one, such as a `hostPath`. The accounts of images count only there too: `/Users/ruby/` is a finding. A path directly behind a letter or a sign counts as a part of another path, except behind an opening tag for a text, such as `<code>` or `<string>`, a `>` of the shell behind a blank or a number (`make >/Users/…`), and the flags `-I`, `-L`, `-F`, `-B` and `-isystem`. An address of an app that starts with `/Users/` and a word such as `settings` passes, and with another word it is a finding. Not found: a path under `/mnt/c/Users/`, in an address with a scheme of an editor, in percent code or with `-` for `/`, a name with a space or a letter outside ASCII, and a path that ends with the name. A renamed file names its old paths again. A session ID is found only in the form of Claude, `session_01` or `cse_01` with at least 20 letters or digits. One with 24 letters and digits, all large or all small, is a ULID or a TypeID of a product and passes. In 4,144 files of this repository's Python version two lines were named, both made-up input of a test.
- The secrets check finds what the rules of Kingfisher 2.23.0 find, with their lists of example values. It has no allow list: a false finding is removed by changing the line. A key store with another ending than `.p12` or `.pfx` is not found. A private key is found only when it has the form of a key. A value behind a type (`token: string = "..."`) and one that stands as a fallback (`env.TOKEN ?? "..."`, `||`, `or`, `getenv("TOKEN", "...")`) is also given to the scanner directly behind its name. A default of a shell or compose file (`${TOKEN:-...}`), a value with another type, and a fallback with a call or a line of code between the name and the value are not. A trial on 20,000 source files wrote 1,626 different lines anew, and none gave a finding. A key in the name of a file or folder is found when the change adds a line to the file, not when it only renames it, and the finding prints the name. The name counts also when the base has it already. A fallback in brackets, `env.TOKEN ?? ("...")`, is not found. Under a name with a common word such as `key`, a UUID or a hash in hex digits is no finding when the name ends in `Id`, `Hash`, `Digest`, `Checksum`, `Fingerprint`, `Etag`, `CacheKey` or `IdempotencyKey` and does not say `secret` or `password`, and a UUID in the code of a test never is. So a service key that is a UUID passes in a test. The public half of a web push key (87 signs of base64url, which start with the byte 4) is no finding under any name, because each visitor gets it; the secret half has 43 signs and is one. The hash of a package in `Podfile.lock`, `deno.lock`, `go.sum` and `go.work.sum` is no finding, because the tool writes the line again; a key in an address there is one. The key of a Google service in `google-services.json`, `GoogleService-Info.plist`, `firebase_options.dart` is no finding, because each shipped app holds it, and in `firebase-messaging-sw.js` the `apiKey` beside `messagingSenderId` and `projectId` or `appId` is none. A secret that a file holds in another packed or encoded form can be missed: a compressed part of a PDF or an image, UTF-32 without a byte order mark, and bzip2, xz, Zstandard, 7-Zip or RAR data that does not start the file or a member.
- The rule for a plain password needs a name that ends in `password`, `passwd`, `passphrase` or `pwd`, then a value in quotes of 8 to 128 characters with a digit and with no space, quote mark, `$`, `<` or `{`. So it misses a value with no quotes, as in most env and YAML files, a value with fewer than 8 characters, with no digit or with one of these characters, and one that is handed to a function. It also misses a value with an entropy below 1.6 bits for each character: every value of at most three different characters, such as `11111111` or `123123123`, and one that mostly repeats one character, such as `aaaaa123`. It does not count in program text that is a test by its name (`.test.`, `.spec.`, `_test.`, `_spec.`, `test_*.py`) or lies in a folder `test`, `tests`, `__tests__` or `integration_test`, nor in Markdown below a folder `skills`. So a real plain password in a test file, such as one for a staging account, is not found by this rule; every rule for a key of a known form and the one for a password in an address still count there. In a settings file of such a folder it counts. A text key or a route with a digit behind such a name, as `resetPassword` with the value `auth.v2.reset.title` or `forgotPassword` with `/api/v1/forgot-password`, is a false finding.
- A password in an address is no finding when the host is `localhost`, in `127.0.0.0/8`, `::1` or a name with no dot, such as `db` in a compose file. The reason: such addresses stand in the example settings and test files of many normal projects, with a password that opens only a local service, and with no allow list each edit of such a line would block. What is lost: a real password in such an address passes, for example one behind a tunnel to `localhost`, on an office network with short host names, or of a compose file that runs in production. An address that the code puts together passes too when its first part ends in a short name, such as `"postgres://u:secret1@db" + domain`.
- Every other host stays a finding, also in a test: `10.0.0.7`, `0.0.0.0`, `host.docker.internal` and `name.localhost`. So does an address that names several hosts, has a `host`, `hostaddr` or `socket` parameter, or cannot be read, such as one directly before `]` or `</url>`. Only the rule `betterleaks.generic-credential-uri` is dropped. Kingfisher gives many `mongodb://` addresses to a rule of its own, `betterleaks.mongodb-connection-string`, and these stay findings on a local host too.
- Kingfisher drops a `postgres`, `mysql` or `mongodb` address that its own database code cannot parse, on every host, for example one with `?schema=public`, `?pgbouncer=true` or `?charset=utf8mb4`. The program finds these itself (`hard-eng.database-address`). It misses a password that is the user name, one of 16 example words (such as `password`, `secret` and `changeme`), only `x`, `*`, `.` or `-`, the name of a setting in capitals (such as `DB_PASS`), or a request such as `your-password-here`, which holds only `your` and words of a closed list. It misses every password on `example.com`, `example.net` and `example.org`, because no database can be there, unless a parameter names another host. It misses a password with a raw `/`, `#` or `?` in it. It misses a password in a parameter (`?user=app&password=`), one with a quote mark in it, and an address that YAML folds on two lines before the `@`. It also misses one that starts with `$`, holds `{` or `<`, or starts with `%` and no hex digit, because such a value is filled in later. It also misses an address that is put together from parts, one whose slashes are escaped as in `postgres:\/\/`, and other databases, such as `redis` or `mssql`, when Kingfisher drops them. A local host is no finding, by the same rule as above. When the scanner names another secret on the same line, only that one is told until it is repaired.
- A changed file with no known changed lines, such as a binary file or a new packed file, counts whole. A zip, gzip or tar file is opened up to 8 times over, one inside the other, and up to 64 MiB in all for the files of the folder and 64 MiB for each file of an earlier commit; more is named as not proved. Each layer counts, so a `.tgz` holds about 32 MiB at most, because its content counts once as the tar file and once as the files in it. Bzip2, xz, Zstandard, 7-Zip and RAR files are named as not proved, as are a zip, gzip or tar file that cannot be opened, a zip file with bytes behind its end or with two members of one name, and UTF-16 or UTF-32 text that cannot be turned into UTF-8. A link and a submodule hold no file content and are not scanned.
- A rule that is bound to a file name sees only the `p/` copy. It does not run on a member of a packed file, on a path that Kingfisher skips, or in a file with the name of a packed file, and the report does not count that.
- The copies of the changed files are in the temporary folder, with mode 0700. After a kill they stay until the next secrets check of the same account that uses the same temporary folder. That check removes a folder only when its name has the exact form that the program writes, with a process number and an ID with the time in it. A folder of your own with exactly such a name would be removed too. The administrator of the machine can read them.
- Kingfisher keeps its compiled rules in the folder `secret-rules` of the data folder. Beside them stands `first-rules`, the patterns of the first scan with a hash of them and of the program build. A new build makes them again in 0.3 seconds. Whoever can write there can change what it finds. The scanner takes the rules only from a folder in which no other account can write, with each folder above it. Where the data folder is open to a group, which is usual with the umask 002, or where a folder above belongs to another account, each scan gets a copy of the rules, 11 MB, in its private temporary folder. It copies only a file of its own account. The first run on a machine, also each fresh CI machine, takes about 40 to 70 seconds longer, and so does the first run after a change of the program's own rule. `hard-eng tools install`, with no name or with `kingfisher`, does this work. A turn end, which stops after 10 seconds, does not start it: there the job `secrets` is owed as `no-rules`. The rules of an earlier program stay in the folder until a person removes them.
- An old fault never blocks, also not malware that a list names only after the package landed: it is counted and listed. Another version of a package with the same advisory as before counts as old too, unless it can be malware or the package has more faulty versions than in the base. There is no severity limit and no ignore list, so a change cannot add a package with an advisory that has no fixed version.
- A newer list is judged only when somebody runs `packages refresh` on that machine and then `check`. A turn end leaves it out when the change holds no package file, because such a list only counts old faults there. No command does this by itself, and CI does it only for a change of a lock file or package file.
- The advisory check knows what was in the list at its download, at most 24 hours earlier. On a machine with no network for longer than that, the job is owed. The known bad package proves that the stored list is read, not that it holds every advisory: the program trusts the download from `osv-vulnerabilities.storage.googleapis.com` over HTTPS. The time comes from the clock of the machine, and whoever can write in the folder of the list can replace the list and its record. A private package has no advisory there: it is listed, which means that none is known.
- A new dependency from git, a tarball, a web address or a folder outside the project blocks, because no list covers it. One that the base has too is not named. A `file:` or `link:` folder inside the project is read as own code.
- The package checks read `bun.lock`. They do not compare it with each `package.json`.
- The release age check asks the registry that the Bun settings of the project and of the user name. A `.env` file of the project counts among them: `NPM_CONFIG_REGISTRY` in it moves the registry. A project that names a registry of its own also chooses the publish times. The start keeps only `PATH`, `HOME`, `TMPDIR` and the proxy and certificate variables, so a registry token that `.npmrc` reads from the environment is missing, and the job stays owed. A stored release time is not asked again, and one from a registry that the settings chose counts only for the project in that folder: a second checkout asks again.
- The public registry gets the name of no package that `bun.lock` takes from another host. Only `registry.npmjs.org` and `registry.yarnpkg.com` count as the public one, so a lock that names another public mirror needs that mirror in the settings. When the settings name some other registry than the one in the lock, that one is asked and gets the name. An empty address in the lock means the public registry, so the name of a package with one is not held back.
- The answer of the public registry is taken as true for every project on the machine. A project that turns the certificate check of Bun off and sends its requests over a proxy of its own could forge it.
- A version that fixes a known fault skips the release age. Each later version outside the affected range counts, also of another major line, not only the first fixed one. So a bad release that no list holds yet passes for a package that the project holds a faulty version of. A fix whose advisory names no kind of fault waits for the release age like any other version.
- Only the `bunfig.toml` beside the lock can ask for more than three days. A duration written as text, such as `"3d"`, is refused, although Bun reads it.
- An entry of the lock counts as new when its name, version or integrity is not in the base lock. The age is measured with the clock of the machine.

## Limits of one package and of test settings

- `coverageThreshold` is left out, because a run of a part of the tests does not meet a threshold for all of them. The rule for changed lines stands in its place.
- A `preload` outside the project folder is refused, also when the file is in the same repository.
- One `preload` in a form that cannot be named, or one other setting of that kind, ends every run with exit 1, although the jobs of `check` do not read it.
- A test file that the project leaves out on purpose with `pathIgnorePatterns`, for example in vendored code, runs and can fail. Rename such a file, or move it out of the project.
- `Bun.spawn` of `bun test` inside a test reads the `bunfig.toml` of the project, not the copy.
- A tool setting at the root of a package, such as `eslint.config.js` or `vite.config.ts`, needs no test and no place in the compiled files. The names come from a closed list of 50 tools in `src/covered.rs`. Another `NAME.config.ts` is source like each other file.
- When code of the project imports such a setting, it owes a test. Imports of tool settings and of tests do not count. A use in `package.json`, for example as an export for other packages, is not seen, so a function in such a file can go without a test.
- A test file below the root that Git ignores, for example a built copy in `dist`, runs too and can fail.
- A project of one package whose last source file is in another language than JavaScript or TypeScript, for example only `.vue`, has nothing that a test is owed for.
- When one package becomes several, tests that stood in a folder with no source of its own, such as `test/` at the root, can go without a finding.

## Limits of files that a tool installed for agents

- The program knows such a file by its folder and not by who wrote it. Code of the project in one of these folders gets no format, lint, type check, rule, test or covered line. Only the secret scan and the package check read it, and the change names it.
- A source that moves into such a folder leaves those jobs, also when other code of the project imports it. A test file that moves there is lost to its package as a deleted one is. Where the program asks whether code is left, only a new file of such a folder counts, so a move onto a file that the folder already held is a deleted source there.
- The folders are a closed list. Files of a skill in another place, such as `.cursor/skills/` or `skills/`, are sources of the project.
- One program of the older Hard Eng in `.hooks/` leaves out the whole folder, also a script that the project wrote there.
- A type error that the compiler finds in such a file, because a source of the project imports it or the type settings name its folder, is a finding of `js-types`. The next update of the skill writes over a repair made there, so import only a file that compiles.
- The search for dead code does not read these folders, so a dependency that only a skill uses can be named as unused.

## Limits of what no job judges

- A project in another language than Python has no type job, and no such project has a test job yet. Its check can pass while its code does not build.
- A comment `// @ts-check` in a JavaScript file does not make the type job run. Only the settings files are read.
- The names of the languages come from the endings of the changed files. A file with an ending outside that list, such as `.sql` or `.lua`, is not named.
- A folder with its own `package.json` below a root that is no package is not found as a project. Its changed files are named. Run the program with `--root <folder>` for it.
- Code that the type job judged leaves it when its lines go into a JavaScript file that another package held before, or when the settings go in one change and the code moves in a later one. The line `not judged by types` still names that package.
- `verify` counts a test file whose name or ending has upper case letters, such as `a.test.TS`, because Bun runs it. No job of `check` judges such a file yet: a type fault or a skipped test in it is not found there. `verify` does refuse the skipped test.
- `check` reads the files before its first job and after its last one. When only files moved that Git ignores and that are no input by their kind, such as the log of a dev server, the result counts and nothing is stored. The rule is the one of `verify`, but for one point: an ignored source file, such as the `.js` files of a dev server below `.next`, ends the run only when the type job read it.
- An input that was written during the jobs and holds its old bytes again makes `check` start one time more, and end the run when it happens again. A link that points to another place and back is not noticed, and neither is a write that sets the old time of the file, because an install elsewhere looks the same.
- When an installed package is a link to an ignored folder and a file in that folder is a link again, a change of the last target during the tests is not noticed by `verify`, unless its name makes it an input.

## Limits for Python, shell scripts, workflow files and risky code

- `risky-code` follows no value from one file into another one. Code in Dart, Swift, Go, Rust, SQL, Vue, Svelte and Astro gets no such check.
- A Docker Compose file gets no such check, because the public rules for it want the old `version` key. A Dockerfile is known by a name such as `Dockerfile`, `Dockerfile.dev`, `web.dockerfile` or `Containerfile`, and a file of Kubernetes by a line with `apiVersion:` and one with `kind:`.
- Of the rules for a Dockerfile, the one for a secret in a build argument is left out: it also reports an address. Of those for Kubernetes, the one for a container that can write its own files is left out.
- The rules for Terraform also ask for good habits, such as a log of a database. An old one in a changed file is reported too.
- `risky-code` does not know a cleaner of the project. HTML that an own function made safe is still a finding at `dangerouslySetInnerHTML`; it needs the cleaner of a library, such as `DOMPurify.sanitize`, at that place.
- `risky-code` does not see that a value of a request was compared with a list of allowed words before it reaches a shell or a database command. Take the value out of a constant list instead, such as `ALLOWED[name]`, with its name in capitals. It also does not know a request under another name than the usual ones.
- The rule of `risky-code` for an address and the one for a page stop at each call of an unknown function, such as `String(url)`. A database command counts when its words are all small or all capital, not `Select a From t`.
- Before an address each function counts as a check when its name starts with a word such as `is`, `validate` or `check` and it gets the value in an `if`. Whether it really checks the host is not judged. In Python, before a redirect, a name with a word such as `safe`, `valid` or `allow` counts the same.
- In an address such as `${base}${path}` only the start is judged, so a `path` of a request that starts with `@` or with `.` can still change the host. Write a `/` between the two.
- A field of an object that is set from a request, and then sent alone as `res.send(user.name)`, is no finding, because `res.send(user)` is JSON.
- A file of more than 100,000 bytes is judged function by function, and a line names it, because the time grows with the square of its functions.
- In FastAPI the fields of a body model are not known as a request.
- A redirect to an address that the code took apart with `urlparse` passes `risky-code`, also when the parts are asked nothing.
- `risky-code` stops on an old finding of a changed file too, other than the lint jobs, because an attacker can reach such a fault.
- Opengrep cannot read some files that hold mostly complex types of TypeScript. The whole file is then named as not read, with line 1.
- No job looks for known faults in Python packages.
- A list of packages with another name than `uv.lock`, `poetry.lock`, `requirements.txt` or `pyproject.toml` is not seen. When a test of such a project needs a package that is missing, `py-test` names the failed import.
- `py-test` has no stored result yet, so each `verify` runs the tests of a reached Python project again. It runs all tests of that project, not only those that read the change.
- A test in a file with another name, for example `tests/checks.py`, is not run, also when a setting of the project names such files. In a file that has other tests, a function that `python_functions` leaves out is not seen. The tests of a doctest or a notebook are not run.
- A test file is started in a process with some of the other files, not with all. A test that needs another file to run before it fails.
- A Python file in no project, where a project is a folder with a test or a `pyproject.toml`, is named by `check` as not judged by tests.
- A project that leaves slow tests out by a mark in its settings gets a finding for each of them. They belong in a file that is not named as a test, which another run starts.
- Code of the project that runs inside pytest can still hide a test: a hook in `conftest.py` that makes or changes the reports, `__test__ = False`, a test class with an `__init__`. pytest warns of the last one and of a test that returns a value, and `py-test` does not repeat the warnings.
- A removed Python test that passes against the new code can go with no line, because no fault is planted in Python code. A removed test is judged only when the other tests of its project pass and the change touches a file that is no test. The copy in which it runs holds no file that Git ignores and no other project of the repository, so a removed test that needs one fails at the base too and is not judged. A test whose text in quotes went away with its lines can go with one line, also when those lines were deleted by mistake. A removed test that fails by chance only now and then can still stop a change. A removed test gets no line when its code moved to a new file or stands in a folder that an editable install names. A name that is gone and that the test file uses outside its tests, such as in a parent class, frees each removed test of the file. When code that stays asks for a name by its text, as with `getattr(events, "on_" + kind)`, the removed test is only named, because the change can mean to take that case away. The rows of a list of cases that another file holds are not read. Two removed tests that fail together share one reason. The memory limit does not hold on a Mac.
- A test that stays and whose own text became weaker is not compared with its old text.
- On Python 3.14, and on a Mac, a worker of `Pool` that ends by itself while the pool stops it can lose the lines that it ran, when the project brings its own coverage.
- The test files of one project run side by side in a few processes. Two files that use the same port or write the same file can fail for this reason only.
- A folder with its own `requirements.txt` counts as one that uses the root only by the first word of an `import` line in its files. A module that is imported by a name in a text is not seen.
- A Django project that names pytest but not `pytest-django` runs with its own pytest and no settings of Django.
- `py-covered` counts a statement over several lines by its first line. Inside it, a new `lambda` and a new side of an `if ... else` must run too when they start on a line of their own. The right side of an `or` or an `and`, two lambdas on one line, and a lambda on the first line of its statement can have never run and still count as reached.
- A class that holds tests is named as not collected only when its name starts or ends with `Test`, ends with `Tests` or `TestCase`, has no word such as `Base` or `Mixin`, and one of its tests has an `assert` or the like. A class whose tests only call a function of the file that asserts is not named.
- A half tested `if ... else` in one line passes, and a formatter that breaks it over lines makes the side that never ran a finding.
- `py-covered` counts lines, not branches. A line of `if TYPE_CHECKING:`, `@overload`, `@abstractmethod` and a line of `...` need no test.
- When a `.venv` has no coverage of its own, a `sitecustomize.py` of the project is not read during `py-test`, because the one that counts the lines of started programs comes first.
- `py-types` starts for a changed `requirements.txt`, but not for a change that only touches a list with another name, such as `requirements/prod.txt`.
- A change that only moves a submodule to another commit starts no `py-types`. With a changed Python file beside it, the job reads the new commit.
- When a change names other packages (in a manifest, a lock file or a list of packages), `py-types` cannot tell an old fault of an installed package from one that the new package brings. So only a fault that is there with no package at all counts as old then, and one that needs a package stops. Each old fault stops when the change touches a compiled module, moves a submodule, or adds, changes or takes away a link that can lead to a module. Python code that Git ignores, and the code of submodules, is taken as the same before and after.
- `py-types` finds the installed packages only in a folder `.venv` or `venv`. A Conda environment, or one of Poetry in its own folder, is not found. An own package that is installed for editing is found by a folder in a `.pth` file, not by a file of Python that holds the folder.
- In a folder of a package with no `__init__.py`, `py-types` also accepts a short import of a neighbour file, such as `import help` for `pkg/help.py`. Python finds it only when the folder itself is where the program starts, so such an import can pass here and fail at run time.
- A script inside a package that is started itself, and imports the file beside it by its short name, gets `missing-import`. The decorator `@no_type_check` leaves its function without a type check and is no finding.
- A project of a repository with more than one is judged alone, except in a workspace of uv. A fault in another project that reads it through a path is not found until that project changes.
- A script with its own list of packages in its first lines is judged with the packages of the project.
- Pyrefly also has warnings, for example for a package with no types. They stand in the evidence file and are no finding.
- When only an installed package changes and no file of the repository does, the record of `py-types` stays.
- `hard-eng setup` does not write the format of Python files.
- A Python file with no ending is not read. A notebook is not read.
- A `zsh` script and a `.bats` file are not judged, because ShellCheck does not read them. A script that starts a deleted one, as in `bash ./b.sh`, is no finding; one that reads it with `source` is. A path that starts with a variable, such as `$APP/lib.sh`, counts as right when any folder above the script has that file. When a script with no ending or another ending than those of a shell is deleted, the scripts that read it are not judged again.
- An old comment that switches ShellCheck off keeps its effect until its line changes, because ShellCheck cannot be told to pass over it.
- zizmor starts with no network, so its audits that ask GitHub do not run, for example for an action with a known fault.
- One answer of zizmor is left out: the `$/` path of an own action, because actionlint 1.7.12 refuses that path. Its opinions are left out too, such as a permission with no comment, a secret in a job with no environment, and an image with a tag and no hash.
- `lost-file` reads the files of `.github` and an `action.yml` at the root, and only for a file that the change took away. It counts the first word of a command, a word that starts with `./`, the first file behind a program that starts files such as `bash`, `node`, `python` or `poetry run`, each file behind `chmod`, and the lists behind `pip -r`, `docker -f` and `make -f`. A file that a command only reads in another way, such as `cat a.txt`, is not seen, and neither is one behind `echo`, `test`, `cp` and the like. A path that an ignore pattern of Git fits, one in a folder such as `dist` or `build` when a step has the word `build`, and one that a step of the same file writes with `>`, `tee` or `-o` is taken for the output of a build. It does not know the `defaults` of a job.
- A step of a workflow in Python is not judged. A finding in a step of an `action.yml` names the first line of the step.
- Of a change with thousands of files the list can be too long for one start of a program. The job then says so and gives no pass.

## Limits of the check of a whole project

- `whole` runs no test and measures no coverage. `verify` does that for a change.
- Exit code 0 is possible while files are judged in part, read only by the secret scan or read by no job. The last line gives each number. A line with `not judged` gives each reason with its count and the first file, and `whole.json` lists each file.
- Only the secret scan reads a file in a language that the program does not know, such as `.vue`, `.go` or `.sql`, a script with no ending, a text for people, a picture or a file in a tracked `node_modules`: it looks for secrets there and judges nothing else. Such a file is named as read only by the secret scan. When the scan did not run, it is read by no job. No job reads a Git submodule or a link. The job `missing` looks into readmes and command files for its two rules, which does not count as reading here.
- Bun gets all files in one command line. With about 28,000 files the line is too long. The format, lint and type jobs then do not run, and the answer is not a pass.
- Keep the records of `whole` apart from those of `check`. A workflow that puts both into one archive gives two records of one job, and `decide` then refuses the pull request.
- A Dart package gets `dart-analyze`, `dart-format` and the rules of this program.
- A project with no JavaScript package gets no type job. The answer names each of its files that only the secret scan or no job reads, and it can end with exit 0.
- A finding about something that is missing, such as a test that no workflow runs, needs a rule of its own. The job `missing` has two such rules, and no other rule does that yet.
- The job `missing` names two things that a project lacks. No change is refused for them, because `check` does not run this job.
  - `starter-readme`: one of the first five lines with text in a `README.md` is the text of a starter. The list has the starters of Flutter, Next.js, Create React App, Angular and Vite. Only the readme of the project and of a folder with a package file is read.
  - `test-not-run`: a Python or shell test that no command file names. A file that a tool installed for agents is no such test. The name without its ending is enough, anywhere in a command file, and each script file is one. A `.bats` file, and a test that shares this name with another one, needs its ending too, or for Python its folder, as in `python -m a.test_x`. A name that a command puts together, such as `$t.bats`, is not seen, so such a test is named by mistake. The full name of a shell test in a Python test counts too, also in a comment and when nothing runs that Python test. Of two tests with one name and ending in two folders none is named when a command starts one of them. A workflow, a package script, a Makefile and a script are such files; a text for people is not. When one of them holds a program that finds tests itself, such as `pytest`, or a pattern such as `test_*`, no test is named, also when that command reads another folder. For a test in shell such a pattern can also be `*.sh`. In a script of Python, JavaScript or Ruby such a name counts in quotes, and so do `pytest.main` and `TestLoader`. An import does not count. A word that only looks like such a command, for example in `shellcheck scripts/*.sh`, also keeps the tests from being named. A file in `.hooks/` or a folder of an agent does not count. So a test that only such a file starts, or a runner that the program does not know, is named by mistake. A test that people run by hand is named. `verify` runs the tests of JavaScript and Dart for a change, so this rule does not read them.
- Counted on 29 real projects in December 2026, two more rules were not written:
  - A deploy to production at each merge. Eight of the projects have no second branch and deploy from `main` on purpose, and the rule would refuse all of them. It needs a choice for each project first.
  - A missing value in the settings of an environment. Nine projects have such files, and no value is missing in one. The other 20 have none, and nothing here asks for them.
- `verify` runs no Playwright test. It finds one by its import of `test`, directly or by relative paths. A test that gets `test` through a path alias or another workspace package still goes to Bun, which fails on it. A helper of browser tests, such as a page object, owes no covered lines only when it lies in a test folder and relative imports lead from it to a browser test. Then no job tells that a line of it is never used, also when a unit test loads another part of the same file. An import through an alias counts as a use when its last names fit the file, so a file of the product with such an import keeps the helper judged.

## Limits of the old findings

- `py-lint`, `py-types`, `shell` and `workflows` leave an old finding out only when the base has the same rule with the same words on that very line. Two numbers in the words can change: a place, and a measure such as `(61 > 50)`. So a function that was too long before can grow, and only one that crosses the limit stops. A finding of a file that the base cannot be asked for, such as one with a syntax fault there, stops.
- In a Python file that missed the format on the base, `py-format` judges the changed lines only. Blank lines count for nothing there, and in a file with an indent of its own the indent of a changed line does not count either. `hard-eng format` writes a statement whole, so more lines than the changed one can move, and it sorts the imports only when they were sorted before.
- A Python file that has an old syntax fault, such as one for Python 2, still stops in `py-format`.
- A line that is copied beside itself can bring the old finding of the first one back, because nobody can tell which of the two is the old one.
- `check` asks for the old findings only when its jobs passed. A request with a fault of its own sees what it owes on the next run.
- The question of `check` in CI needs a run of `hard-eng whole` over the project for each request that owes. It takes as long as that run.
- `check` cannot know a hotfix. One that is not small owes a tenth as each other request does.
- Old findings of `js-lint` are looked up under the same path, or under the old one for a file that is only renamed. In a file that is renamed and changed each finding stops the change. A fault that the change moves to another file, or whose line it edits, is a finding of the change. So is one whose words change, such as another name in it.
- When a block of equal lines goes and another one beside it changes, it is not always known which one is left. Then an old finding in it can stop the change. A function that goes while one with the same lines and another name comes counts as the same one, so its finding stays old.
- `js-types` still judges the package of a changed file whole, so an old fault there stops the change.
- In a file with no standard format on the base commit, a line that was wrong there and that the change gives a second reason, such as a deeper indent, stays old. The lines of the change around it are judged.
- When a moved block with no name has equal ones beside it, or one more equal block comes, it is not always known which one is old. Then the old findings in it can stop the change.
- Nothing stops a person who edits `hard-eng.old.json` in a commit of the base branch. `old --base` compares the present file only with that of the base commit.
- Two branches from one base commit that both run `old count` write the same number, and Git joins them with no conflict. Two requests then count as one. Nothing is refused after the merge.
- A push to the base branch with no request, and a run that a person starts by hand, are never asked.
- A request that renames the project folder and brings the first counts at the same time is not judged against the old folder. The new folder has no finding on the base commit, so each entry is refused. Bring the first counts before the rename.
- A project that moves to or from the top folder of the repository does not count as renamed. From the top into a folder, each entry is refused, because that folder held no finding. To the top, the file counts as brought by the request, and it is compared with the findings of the whole base commit.
- Git calls a file renamed when at least half of its content is the same. When a request renames a project and changes so much that half of the files or fewer count as renamed, the project does not count as renamed, and each entry is refused. The same is true for a project that is split, when the old folder keeps its `hard-eng.old.json`. When it is split into two new folders and the old one goes, both can get the first counts of the old one, so the two together can hold more findings than before.
- A request that copies a project into a new folder brings no old findings there: each finding of the copy counts as new.
- `old count` must be run by the person or the agent of the request. When nobody runs it, the allowed count stays as it is.
- A rule that a later version of the program brings has no first count. Its findings are then named as not old. Only `hard-eng pin --write` adds an entry for it, in the request that moves `.he/hard-eng.lock`.
- A new build of the program or another pin of a tool makes each stored run a miss. The base commit and the present files each need a new run of `whole`.
- The stored findings are on one machine. Another machine needs its own runs.
- The key does not name what Git ignores, such as the installed packages, nor the Dart SDK, the list of known faults and the settings of the machine. The newest finished run of the same files counts. An import that finds no module counts as any other finding, so install the packages first.
- The count is that of the parts that `whole` judged. A file that a job reads only in part counts with the findings that were told.
- A finding with no line, such as one of the format, is named by its whole file. Any edit of that file then shows as one finding gone and one new. The count of the rule stays true.
- `--base` compares with the commit where the branch started. When the base has later commits, a line says so, and their numbers need the branch brought up to date. When the branch and its base share more than one such commit, the named commit itself is taken, and no line says that the branch is behind.
- A line ends only at a line feed. A tool that counts other characters as line ends can name another line of such a file. The finding still counts once.
- Nothing removes an old entry from the store.
- What another branch cleared is known only from a finished run of `whole` over the files of its last commit, on this machine. Work there that is not committed is not seen.
- A local branch that nobody works on any more takes its findings until it is deleted. So does a branch that the host merged as one new commit, as long as the local branch is there.
- `cleared on` compares the lines. A line that the other branch only edited counts as cleared there, also when the edited line has a new finding.
- A finding with no line is named by its whole file. When another branch edits that file, the finding counts as cleared there.
- Two branches that clear equal lines in one file count as one that cleared the larger number of them. Which of the equal lines in one file is taken is not known, and the last ones are shown as taken.

## Limits of a new version of the program

- No job of `check` or `verify` runs `hard-eng pin`. `check` refuses an older release, and in a project with a `hard-eng.old.json` also a moved `.he/hard-eng.lock` without the right first counts. In a project without that file nothing asks for a run of `pin`.
- A first count that `pin --write` wrote before the request repaired those findings stays accepted, so it can allow more than the project holds. The tenth of each later request takes it down.
- `.he/hard-eng.lock` is read in the folder of the project. A lock file in a folder above it is not seen.
- An older release is refused only when the lock file of the base commit names a release of GitHub in the form of `release/join.sh`. For another address no version is known, and only a line says so. A request that names the same program at another address is no move, so an older one can follow it.
- `pin` refuses a removed lock file. When such a request is merged without `pin`, each later lock file is a first one, also with an older release.
- A rule can find more than the file allows because nobody cleared the tenth, and not because of the new version. `pin` cannot tell the two apart, because the old program is not there. Such a rule starts again too.
- A request that moves the program owes nothing, also when it changes other files. `pin` gives the number of those files. A person must see that they are only the repairs of this version.
- The stored run of the base commit is trusted. When the packages, the list of known faults or the Dart SDK changed since then, run `hard-eng whole` again in a checkout of that commit.
- The job `packages` counts the known faults of the list on each machine. Two machines with lists of other days can give other counts for it, and an SDK of another version can do that for `dart-analyze`.
- A `js-types` finding cannot be split by line. It stays for `hard-eng setup` and for a repair by hand.
- A new finding of the request is seen only by its count for each rule. A repair of an old one and a new one of the same rule give the same number. `check` judges the added lines.
- The request that renames the project folder cannot move the program too. `pin` takes a lock file that the request takes away as that of the old folder, so a request that deletes one project and adds another with a different program is refused as well. Two requests pass.
- `pub get` does not get the settings `PUB_CACHE` and `PUB_HOSTED_URL` of the shell. A project that needs a private host of packages cannot be resolved on the base commit.
- `pin` names the run before it starts, and not each job of it. In a large project it takes minutes.
- `tests/bun_forms.rs` shows the forms that it holds and no others. Another change of Bun is not seen.

## Limits of the setup

- `setup` formats JavaScript and TypeScript files and sets type settings. In a standalone Dart app it does neither.
- It sees missing packages only by the absence of each `node_modules` folder. An install that is older than the lock file is not seen.
- It changes no settings for a package whose settings the types job refuses or whose files the compiler cannot list. `check` names the reason.
- A package of only JavaScript with no settings that ask for types has no types job, so it gets no `tsconfig.json`.
- A settings file that writes output (`outDir`, no `noEmit` and no `rootDir`) is widened like each other one. A build with that file then also writes the added files, and with a compiler before TypeScript 6 the output of the other files can move. Read the diff of such a file.
- An entry in `files` covers one file. A file that is added later in a place that `include` leaves out is named again, and a second run of `setup` adds it.
- A new `tsconfig.json` sets no `lib`, and `jsx` for React only. Code that needs another value shows type errors until the project sets it. Its `include: ["**/*"]` also reads files that Git ignores, for example JavaScript in a build output folder, and their errors are named.
- The header of a tool is believed in a new file. So code that a person writes, or moves to a new file name, below such a header needs no test. `verify` tells the file with `not judged by tests`.
- A test of Deno is known by `Deno.test`, `"jsr:` and `"https://deno.land/` in its text. One that takes `describe` through an import map, outside each package, is asked to join a package.
- The places that pin a Bun are read at the project root only. A range, also one that does not hold the pinned Bun, is not judged. In `.tool-versions` and `mise.toml` only the first version counts. A Bun version in a workflow file or a container file, and one in the settings of a person, in a file that Git ignores or in a folder above, is not read and not written. Only `verify` stops on another pin; `plan --moment verify`, which runs a regression test, does not.
- The new type settings can show type errors in old code. They stay for a person or an agent to repair, and they stop the first change in that package.
- A file that a tool wrote stays judged when the base holds it without a known header or name. This also hits a tool that begins to write its header in a new version. Remove the file in one merged change and let the tool write it in the next one.
- A tool's header on a new file is believed, also when a person wrote it. The file is then named, but nothing judges its format, its lint and its rules. So an old body that moves to such a new file while the old path stays, for example with `export * from`, leaves these checks.
- Findings of the lint and of the rules in old code are not repaired. `check` counts those of the rules as old. Those of the lint are old too on each line that a change leaves as it is.
- The format tool also rewrites CSS, GraphQL, HTML and Markdown inside tagged templates, such as `css` or `html` before a backtick. This changes the text that the program holds at run time. `setup` writes it like each other format, so read the diff of those templates.
- Setup writes the files only when each new text is known, and a commit follows at once. When a write, the commit or a hook fails, or a signal stops the run, each file gets its old text back. A file that someone changes in that time keeps the change and is named. Only a kill that no program can catch leaves changed files with no commit.
- A file that the format tool cannot read, for example one with a syntax error, stays as it is and is named. The other files still get their commit, and the exit code is 1.
- When no default branch of `origin` is known, setup refuses the branches `main` and `master`. A default branch with another name is then not seen.
- `setup` does not write the line that pins the version of Hard Eng, the file `hard-eng.json` or the workflow of the host. So a project is not ready for its host after `setup` alone.

## Limits of the rule for a line that only the format changed

- A new file has no base text, so each of its lines counts. Git runs with no rename detection here, so the same holds for a renamed file. Only `own-rules` pairs a renamed file with its old one.
- Each line that Git shows as added counts in a file whose base or head has a lone CR, U+2028 or U+2029, whose base is no UTF-8 text, or whose base the format tool cannot read. The commit of `setup` then keeps the findings of such a file.
- Only the format of the pinned `bun fmt` counts. A change that another formatter makes is a change.
- A file in which only a few lines have the format, and most are as in the base, is not closer to the formatted base. Each line that Git shows as added counts there.
- Which of two lines with one text is the new one comes from a comparison of two texts, so a finding can name the other one.
- Where the format tool rewrites the text inside a tagged template, that rewrite is format too.

## Limits of the build and fetch step

- The lock file proves that the bytes are the ones it names. It does not prove who built them. The archives of a tag carry an attestation of GitHub for that, and `fetch.sh` does not read it.
- The tag path, with the draft and the attestation, never ran on GitHub: it needs a tag. Whoever may push a tag can start it, and the attestation is a public record from that moment, before the draft is published.
- `try.sh` walks `install`, `check` and `verify` only. `day.sh` starts the hook commands with the input that Claude Code gives them, but no agent program runs. The review, the merge and a real host are not part of either.
- The Linux build needs glibc 2.35 or newer. Alpine and other systems with musl cannot start it.
- There is no build for Linux on ARM, for a Mac with an Intel processor and for Windows.
- On a Mac two runs count each other only when they use the same data folder. When that folder cannot be written, a job takes every processor.
- On a Mac no job waits for memory. That is a rule of the owner, so several heavy checks at once can fill the memory of the Mac.
- A fetch that is killed can leave a folder `.hard-eng-fetch.*` beside the program. A stop signal is answered when the running download ends.
- The workflow starts each build from its file. The download from an address is tested with a stand-in and was tried by hand on Linux only.
- Two Linux builds of one commit in the same folder of one machine were equal byte for byte. Builds on two machines or in two folders, and two Mac builds, were not compared.
- The version is `0.0.0` in each build that is no release, so only the SHA-256 tells two such builds apart.

## Limits of the pinned program

- A start that has the program on the disk does not hash it again. The hash is checked when the program is fetched.
- Old programs stay in the data folder. Each is about 30 MB, and nothing removes them yet.
- The first start of an agent hook can be the fetch. When it takes longer than the time limit of the hook, that hook gives no answer, and the next one fetches again.
- The client starts a hook whose program is missing as a failed hook, and a failed hook stops no command. The hosted run judges such work.
- The hooks of Codex and Antigravity find the program through the folder in which the client starts them. Antigravity does not say which folder that is. When it lies outside the repository, the hook fails, and a failed hook stops no command.
- `pin move` takes a lock file that is on the disk. It asks no host which release is the newest: `hard-eng versions` tells that. It does not look for a request that is open on the host.
- `pin move` has no time limit of its own. `.he/fetch.sh` ends a download after 300 seconds, and tries it again up to 3 times.
- A run of `pin move` that is stopped from outside can leave the new folder. Remove it with `git worktree remove --force <folder>`.
- The pre-push hook that the new version writes is that of the whole clone, as with each `install`.
- An edit of `.he/hard-eng` or `.he/fetch.sh` is lost with the next install, because both belong to Hard Eng.
- `pinned-program-files` judges a change of these files, not a project whose base has them wrong already. `hard-eng whole` does not judge them. A new `prepare` in `hard-eng.json` with no install after it is not named.
- A change that takes the whole folder `.he` away is named only where the written workflow is still there. The agent hooks and the pre-push hook are not compared.
- Only the folder of `--root`, or the current folder, is asked for the lock file that names the pinned program. A version from before this rule does not give its command away.
- The hosted Python steps use fixed versions of uv and Poetry. A project that needs a system library or a private package index names that step in `prepare`; a secret is not reachable there.
- The hosted run has no Dart, no Flutter and no browser. A project that has Dart beside its packages gets the workflow, and its Dart jobs are owed there.
- The written workflow has not run on GitHub yet, because no release is published. Tests compare its jobs with the workflow of this repository.
- A new version is not found or opened by the program itself yet.

## Limits of what a killed run leaves behind

- macOS does not show the environment of its own programs, such as `sh`, so one of them that is left stays there. The programs that it started are ended.
- A run that a test of a killed run had started is ended with it. What that inner run left goes one start later.
- A process that ends up beside a run that ended by itself stays. The record of a run is in the temporary folder, so a start with another `TMPDIR` finds neither the folders nor the processes.
- A run of an older version that works in another container with the same temporary folder holds no lock, so its folder can be removed.
- A process in a session of its own, for example one started with `setsid` or a daemon, stays, because another program can use it by now. So does one that was started with no environment or that changed its own.
- Git and the browser of `screen` are not marked. Git ends by itself. A browser that is left stays, with the `hs-` folder of its connection for one day.
- A folder stays while another process has the process ID of the killed run, and while the parent of the killed run has not taken note of its end.
- A folder below which the account may not delete, for example with the mode 000, stays.
- An entry in Git's list whose folder is gone already stays. `git worktree prune` removes it.
- A checkout that Git cannot remove in 10 seconds is removed as a folder, and its entry stays in Git's list until `git worktree prune`.

## Limits of the gate after a merge

- `proved.sh` asks for the newest run at the time of the push. A request run that somebody starts again after that is not seen.
- The note that names the judged tree and base is written by the request's own run, and so is the base that the tests compared with. The equal tree of the head, the passed run and the merged request come from the host, which also shows that the head holds that base.
- A changed runner image between the request and the push is not seen, because the parts do not run. The next request runs them on the new image.
- A cache is found by its key. A request that changes only the cached paths in the workflow, and no lock file, finds the old key, so change the key with the paths.

## Limits of the free mockup

- A mockup that the person asked for once can be published again under the same file name and words, with any content and for as long as the data folder stands, also when the person has said later that they want no redesign. Under another file name it needs the words in that session.
- The rule of the real app is a note for the agent. No code tells a mockup from another page, so a page with no redesign line is published as it is. Only a page that says that the person asked is checked.
- Code proves that the person typed the words, not that they ask for a redesign. A part of a sentence such as `redesign this page` is found in `do not redesign this page`.
- Only the tool `Artifact` of Claude Code is judged. Codex and Antigravity have no such tool. A page that is published by another route, such as a tool of an MCP server or a shell command, is not seen.
- Only the file in `tool_input.file_path` is read. A redesign line in a file of `files` is not seen, so such a page gets the note of the rule.
- The session record of Claude Code is not a documented format. Its marks are read as the older Hard Eng reads them and as the program of Claude Code 2.1.358 names them; no real record was compared. An unknown mark of a client can let words of a client count, and a new form of a message or an answer can get a true quote refused. The client writes this file while it works, so words that were typed just now can be missing once.
- A helper or another session whose words arrive as a plain message, with no tag, notice or `origin`, counts as the person. So does a session that an agent starts, such as `claude -p`.
- A client that wraps each message of the person in a tag of its own, as a thread of a cloud project does, shows no typed words, so a free mockup is refused there.
- A worker that gets the words of the person through another agent in another session must ask the person.
- A prompt that another session scheduled is not seen as a prompt.
- Words are compared with no difference in case, spaces, curly signs or HTML escapes of XML. An accent that is written as two signs in one text and as one in the other is another word, and the page is refused.
- A wrapper of the person that runs `hard-eng hook` for `Bash` alone leaves no own group of install for `PreToolUse`, so no page call reaches the hook.
- A push of several requests at once, or of a commit with no request, runs all parts.
- Two builds of one commit were not compared byte for byte.

## Push hook limits

- The scan of the history reads every commit since the base at each push, so a secret that was pushed once is refused until no commit of the branch holds it. A secret in the name of a file, in the target of a symbolic link, in a submodule or in a commit message is not found.
- Tags and other refs that are no branch are not judged, also when they bring new commits.
- A `proto/` branch gets no rule at the push but the secret scan. `decide` and `merge` refuse its head.
- `git push --no-verify` skips the hook, and a clone with no hook runs none. The push hook is no guard on the server.
- The push reads the records of the default records folder. A `check` or `verify` with `--records` does not count for it.
- A stored result stands for the pushed files. It does not say that the tests would still pass with the ignored files, the tools on `PATH` and the installed packages of now; the run on GitHub judges the pushed files alone.
- Beside each record, `.<job>.build` tells which build wrote it. A copy of the records folder without the hidden files gives the push no pass.
- Where the files differ from `HEAD` and Git of the person sees no change, as with Git LFS, `check` still counts such files as changed, and the results are those for the files as the program reads them. `.DS_Store`, `Thumbs.db` and `desktop.ini` may stand beside the pushed files. Any other file that only the own ignore list of the person hides refuses the push. A file that `.gitignore` or `.git/info/exclude` hides counts as ignored, so the push does not name it.
- An old key of the base is no finding at the push, but `check` still names it when a commit moved it to another file or changed its line and a later commit changed that back. Then the push refuses too, until these commits are joined.
- `base_branch` counts at the push when `hard-eng.json` of the default branch of `origin` names it. While that file has no field, the named branch itself must hold it, at `origin`.
- The default branch is what this clone knows. The push fetches nothing, so an old state of it can give an older base. A remote that was never fetched, pushed with new branches only, counts as a remote with no branch.
- A clone made with `--filter` lacks old versions of files. When the history needs one, the push is refused with the text of Git and no next step: push from a full clone. The same holds for a file name that is not UTF-8 in any commit of the branch: a new history without that name is needed.
- A secret counts as old when a file of the base commit holds its text, in any place. A finding of a rule that looks for two parts, a database address that only the program finds, a secret in a packed file and a text under 8 characters are refused as before.
- More than 100 commits are refused for the default branch too, also when each job has a stored pass.
- Install judges the hook when it runs. A later change of the hook, of its mode or of `core.hooksPath` is seen by the next `hard-eng install` only. The options of the `#!` line are not judged.
- A push that is killed can leave the temporary file of the hook line, which holds names of refs and ids of commits.

## Limits of the rule for production deploys

- Only the name of the environment tells that a job goes to production. A job with no environment that runs a deploy command, or an environment with another name, is not seen.
- A start by hand can choose any branch, and a schedule runs what the default branch holds. Both pass.
- The files do not name the default branch. When `base_branch` is a name for work in progress, or is missing while the files name `develop`, a condition on the default branch gives the line `not known`, unless the job can deploy with one of the two names only.
- With no `base_branch`, a push to a branch with a name that the program does not know, such as `trunk`, gives the line `not known`.
- A value from `vars`, `secrets`, `env`, a step or the output of a job is not known. So is a GitLab variable that the pipeline does not set, because it can be a protected one. A variable that the pipeline sets counts with that value, also when the settings of the host replace it.
- A text from the event, such as a label, a title or the person who started the run, can have any value. So such a condition does not protect a deploy.
- `workflow_run`, `deployment_status`, `repository_dispatch` and any event that is not named in the README give the line `not known`. A `workflow_run` with a filter that lists only release branches passes, also when the run before it was one for a pull request from a branch with the same name.
- A job that starts another workflow of the project with `gh workflow run` or the address `/dispatches`, and so can reach production, gives the line `not known`. Another program that does so is not seen.
- A condition that is taken out of a job, so that more requests deploy, counts as an old finding when the job did so before on some requests.
- A copy with `scp`, `rsync`, `aws s3` or `gsutil` is a deploy when it does not go from the one remote place to the machine of the job.
- A workflow in another repository is not read. A call to it gives the line `not known` when an input names production.
- GitLab: a child pipeline, a template of GitLab itself, a component, a file of another project or address, an include with rules or with `*`, and a file with a `spec` header are not read. The line that names them also stands for an environment or a job that only they hold. As one of them can set rules for the whole pipeline, a job then gives the line `not known` and does not block, unless the pipeline has its own `workflow: rules`. GitLab's own templates below `Jobs/` and `Security/` set no such rules.
- GitLab: a request that comes from a release branch counts as released work. The pipelines for requests of another host (`external_pull_requests`) are not judged.
- The names that are made for a filter or a pattern are examples. Two names stand for each branch that no file names. A deploy that starts only for a branch that two or more conditions narrow in different ways can be missed. A filter or a pattern for which no name fits gives the line `not known`.
- An environment with a word such as `preview`, `staging` or `pr` beside a part that is not known counts as no production.
- `deploy-runs-mix` reads one GitHub workflow at a time. Two workflows that deploy to one place with different groups, two jobs of one run, and pipelines of GitLab are not compared. It does not see what a test asks the live service, so it cannot prove that the test reads the revision of its own run, and it does not repair the state that a run stopped by a person leaves.
- Both rules know a deploy by its name or its command. A job that deploys with another command, such as `make staging` or `curl` to a hook, gives the line `not known`.
- GitLab: `deployment_tier` is not read, so an environment with another name and the tier `production` is not seen.
- `deploy-repeats` compares the names of the environments. A preview of its own for the release request, a job that tests the live staging address and names no environment, and a place whose name is built at run time are not seen. It holds only when `base_branch` in `hard-eng.json` names a branch such as `develop`.
- YAML reads a branch `1.10` as the number 1.1, so such a branch gives the line `not known`.
- An expression that is not read in full, and a condition with words outside of its `${{ }}`, gives the line `not known`.
- `codemagic.yaml`: a release that a script makes, such as `fastlane deliver` or `google-play` in `scripts`, is not seen, and neither is a release that is set up in the web settings of Codemagic. The store of Huawei, Microsoft and Snapcraft is not read. A variable of a group in `environment.groups` stands in the web settings, so a `GOOGLE_PLAY_TRACK` there is not seen. A pull request that comes from a release branch counts as released work.

## Limits of the comparison of server lists

- A project with one list is not asked for another. A list that is there and empty counts as a list, so each server of another one is missing in it. A server of the type `sse` or `ws`, which not every client knows, and a server that is switched off are not compared.
- Only the address and a package with a version, such as `name@1.2.3` or `name==1.2.3`, are compared. Another command, other arguments and other variables pass, because the clients name a folder in different ways. An address with a variable in it passes.
- The own settings of a person, a plugin of Antigravity and an entry that only the join of two files of Codex breaks are not read.

## Limits of the rule for functions that start themselves

- Only Appwrite functions of `appwrite.json` and `appwrite.config.json` are judged. Firebase functions are not read.
- Supabase triggers in `.sql` files are not read, because the program has no parser for SQL.
- Edge Workers and their media routes are not checked.
- No check asks for an alert on the run count of a function or on the use of a plan limit.
- Only a call of an SDK method by its name in the folder of the function is seen. Code outside of the folder, a request without the SDK, GraphQL, the operations of a transaction, a method that is passed as a value, a cascade of Dart and a helper with another name are not seen.
- A call counts by the name of its method and the shape of its arguments. So a helper of the project with such a name and two arguments can be taken for the SDK, and with an event for each id it blocks.
- A value from an environment variable, a request or a setting of the function is not known, so the write is only named. A method that is called by its name as a text, such as `db["createDocument"]()`, is not seen. A name with two literal values, or that a parameter or a loop also binds, is not known either.
- No condition is read. A write that a condition always skips is a finding all the same.
- A circle through two functions, each of which writes the source of the other, is not seen.
- Events of users and teams are not compared with writes.
- Code of a function whose `path` leads out of the folder of its config is judged only when the change touches the config.
- A write that looped before the change stays old when an event is added that watches the same table with the same method.

## GitLab limits

- No real GitLab was tried. The reply forms follow docs.gitlab.com and a stand-in server, and the zip form of a real runner's artifact was not seen.
- The variables of the project, its groups and the instance are not read. Neither are variables that a person gives one job when they start or retry it by hand.
- `ci_config_path`, templates and the settings of the project are read at the time of the decision, not as at the start of the pipeline.
- The merged configuration of GitLab is judged for what sets a variable, takes files of other jobs or waits for a person (`hard-eng pipeline`). What the script of a job runs is not: a job named `check` that runs another command is refused only because it leaves no record.
- A child pipeline configuration is compared by its own file only. What that file includes is not followed. A child pipeline cannot supply a record.
- Every `include` with `rules` or a variable is refused, because the lint reads with no merge request.
- `extends` is accepted in the merged configuration, because docs.gitlab.com says that the full configuration shows it merged into the job and the example of the lint keeps the key. No live answer was seen.
- `batch` and `delivered` do not read GitLab. A `decide` that runs inside the pipeline it judges sees that pipeline as not finished.

## Limits of the written GitLab pipeline

- No real GitLab ran it. A test runs its script lines in `sh` with a stand-in for the program that installs Bun alone, and the keywords follow docs.gitlab.com.
- It is for a runner with a Docker image on `linux-x64`. A shell runner keeps its home folder between jobs, and nothing in the text cleans it.
- A project of another language than TypeScript or JavaScript can need another image with its own tools.
- A job that is cancelled or times out can leave no cache and no record.
- The write refuses any other `.gitlab-ci.yml` and never merges into it.

## GitLab merge limits

- No real GitLab merged anything. The answers follow docs.gitlab.com and a stand-in server.
- The request names the head commit and no target commit, so the target branch can move between the last read and the merge. The program finds this only after the merge.
- A merge request or a project that is set to remove the source branch still does that.
- The protected branch rules of the project are not read, so a refusal for a missing right is told from the status of the host alone.
- `delivered` does not read GitLab, so the pipeline of the target branch on the merged commit is not followed.

## Limits of the GitLab pipeline reader

- `hard-eng pipeline` reads the local `.gitlab-ci.yml` alone. A pipeline with `include`, `extends` or `!reference` is refused, because only GitLab resolves them.
- It judges the jobs `check` and `verify`. A cache that another job writes is not judged, and `inherit` is not read, so a default counts even where a job turns it off.
- Each script is read as Bash, so what a PowerShell runner does is not seen. What a called script or a program sets is not seen, also in `curl … | sh`.
- The runner configuration and the variables in the settings of GitLab are not read.
- No result was compared with a live GitLab.
- `declare -p NAME` and `unset NAME` count as setting `NAME`.
- What `find -exec`, `doas env`, `su -c`, `mksh -c` or `exec {NAME}>file` sets is not seen. A `coproc` before `(` or `[[` is not followed.
- A text that holds more than 100 shell texts of `eval`, `trap`, `env -S` or a shell is unread.

## Fold limits

- The paths of a regression row are read from the nearest folder above its criteria file that holds its test and its fixes. A row that no such folder holds stops the fold, also a row that nobody changed.
- Only regression rows hold boundaries. No rule asks that a criteria file or another test stands in a commit before its code, so fold can join them.
- The default branch is the one that `refs/remotes/<remote>/HEAD` names. With a remote and no such name, only `main` and `master` are refused.
- Without `origin/HEAD`, a `--base` after the commit of a criteria file hides its rows, and fold can join across the boundary that their proof needs.
- A pushed branch needs a forced push after a fold. Fold does not fetch, so `git fetch` first, or a commit of another person is not seen.
- A tag, another local branch and a note stay on the old commit. The output names them.
- A part that Git reads as trailers, such as a last line `Note: …` of a body, moves to the end with the trailers.
- Without a branch log, fold cannot tell its own older commits in the upstream from those of another person, and refuses.
- The count that fold reports is the lowest it found, not a proved minimum.
- A branch that holds a merge of another branch is folded only after that merge, with the merge commit as `--base`.
- In a branch that is to land in another branch than the default one, the regression rows that a join brought from the default branch are new to that base. `hard-eng plan --moment verify` judges them again on a history with a merge and refuses them, and a stored review holds only when one reviewed change alone gives the tree of the join.

## Limits of the text of a request

- The measure counts words. It does not judge if a text is clear or true. No list of stock words is checked, because it would stop correct text: that judgment belongs to an evaluation with a model.
- A sentence ends at `.`, `?` or `!` before a space. The dot of a known short form such as `e.g.` or `Dec.` ends none, so a sentence that ends with one counts with the next. A short form that is not on the list ends a sentence.
- A line break joins two lines of a paragraph, except before a line that starts with a label such as `Undo:` or with an issue line.
- Inline code and the text of a link are not counted as words.
- A path that starts with `~` is not refused, because it names no person.
- The guard does not read `gh api --input`, a GitLab API call, a host tool that opens a pull request without the shell, or a text that another program builds.
- The guard judges an edit that names no `--base` as one into another branch than the default, so a closing word needs `--base <branch>` there.
- The guard sees a file that the same command writes only by a redirect or `tee`. A target whose name it cannot know, such as `> "$LOG"` with no value in the command, counts as the body file.
- A `cd` in the body of a function leaves the folder unknown for each command after it, also when nothing calls the function.
- `gh pr create --fill` takes its body from the commits, and the guard does not judge it.
- A `createPullRequest` or `updatePullRequest` of `gh api graphql`, and a change of a request such as `gh api -X PATCH …/pulls/5 -f body=…`, pass unjudged.
- `hard-eng request check` knows the closing words of GitHub only. The guard also refuses `Closing`, `Fixing`, `Resolving` and `Implements` for `glab`.
- A remote that has another name for the same repository, such as after a rename, makes `-R` count as another repository.
- A local picture path passes when the file exists, but the host does not show it until the picture is uploaded.
- No check reads the replies on review threads, so a resolved thread of a bot with no fix and no reason is not seen.
- A criteria file names no list of the files that a step may change, so a request that changes other files is not refused.
- `request write` takes a bare `#N` of 6 or 8 digits as a colour. It reads no closing word before a full address, and it knows only `not`, `never` and `n't` as a denial.
- The guard follows a `cd` only to a literal folder that is there before the command runs. After `pushd` or `popd`, a `cd` in a loop, or a `cd` that may not have run, a relative path is unread. A `cd` inside a sourced file is not seen.
- The request of another repository that only a `cd` names is judged by the rules of this project.
- A file that the same command changes with `cp`, `mv`, `sed -i` or another program is judged as it stands before the command.
- An edit that needs a closing word takes `--base`, which also sets the base of the request, so name the base that it has.
- A project whose only remote is not `origin` has no known default branch, so a closing word is refused there.
- `-d` before `--help` counts as a draft.
- `hot-fix #4` and “The fix: #4 of the list” count as closing words.
- A home folder counts from the name on: `/home/<name>/<file>`. The name alone passes, because `/home/settings` is a usual web route. A longer route needs its host in front.
- `request closes` reads only lines that name one issue on their own. A word inside a sentence and `Refs #1, #2` give no line, and no commit message is read.
- `request closes` gives `Closes` also for a request that says `Refs #N`, so an issue that a request solves only in part stands in the list too. Take such a line out before the release.
- `request closes` does not see that a later commit of the same release took a request back, nor a sentence that breaks its line right before `fix #4`.
- A request whose options come from an array, from `"$@"` or from an unknown variable, as in `gh pr create "${A[@]}"`, is not judged by the guard.
- `request write` gives a closing line for “no longer fixes #35”, for “cannot close #24” and for the message of a revert that repeats `fixes #55`.
- `request closes` gets nothing for a commit that was pushed with no request. It prints the count of such commits. A release of more than 250 commits is refused, because the host lists no more. A number that no issue has refuses the whole list.

## Limits of old files in the data folder

- A build of the program from before this cleaning writes no stamp for a tool. A newer build can then remove the version that only the older one uses, after 30 days, and the older one says to run `hard-eng tools install`.
- Records of jobs, compiled rules of the secrets scanner (`secret-rules`), the indexes in `install-stat` and the files of the advisory list are never removed, so they still grow.
- A `check` or `verify` that a Git hook of the project or a script starts cleans like one from a terminal.
- The size of the store is the length of its files, not the space that they take on the disk.
- A system without `/proc`, such as macOS, has no memory bookings, so another run is not seen there. The times of use still keep what it uses.
- The command ends when the cleaning is done. The first cleaning of a large data folder can take a while.

## Limits of finished worktrees

- Between the last look and the removal another program can write. Git itself refuses a worktree with a new or changed file then. An ignored file that is written in that time is lost, and so is each file that is written into a submodule.
- A process is seen on Linux only, so elsewhere every finished worktree stays. A process of another account, or one that hides its working folder, is not seen. Only the working folder counts, not an open file or a path in the command of a process.
- A booking names its project folder from the time the memory is granted. A run that still waits for memory has none yet.
- All that lies in a folder with a name of a tool goes with the worktree, also a file that a person put there and a clone of another repository with work that is nowhere else. The name does not count for a folder that holds tracked files of its own, other than `.gitkeep`, `.keep` or `.gitignore`.
- A change that Git does not report is lost, as with `git worktree remove`: for example a clean filter that leaves lines out, or a mode change with `core.fileMode=false`.
- Only the base branch counts. A worktree that is merged into another long branch stays.
- After a squash or rebase merge, a later commit on the base that changes the same lines can make the join differ or conflict. The worktree then stays.
- A merge commit or a fast-forward keeps the commits in the history of the base, so such a worktree goes also after a revert. Commits that change nothing together, such as a change and its revert, or an empty commit, count as work that the base holds.
- A commit that a worktree made and then left, on a detached HEAD or by `git reset --hard`, is on no branch. After the removal no log of the worktree or of the branch names it.
- Refs and settings of one worktree, such as `refs/worktree/` and `config.worktree`, go with it.
- A commit of a submodule counts as on `origin` by the branches of its last fetch. A tag does not count, so a submodule at a commit that only a tag holds keeps the worktree.
- Only containers with the labels of compose are seen. A local stack of another tool and a container of `docker run` stay. A compose project with no container left keeps its volumes. A Docker host that serves several machines can hold a container of another one with the same folder.
- The named volumes and the networks of a compose project go only when its name is the one that compose makes from the folder name of the worktree, each of its containers started in the top of the worktree, and no other checkout of the repository has that folder name or a folder in Git with it. So a stack that is started from a folder below the top, or that names its project, keeps them. Another clone or repository on the machine with a folder of the same name is not seen; compose itself gives both the same project. They also stay when a compose file that a container lists is not read in the worktree or has a top-level `name:`, or when such a file, an environment file that the container lists or a `.env` beside them holds `COMPOSE_PROJECT_NAME`. A `-p` or a `COMPOSE_PROJECT_NAME` of the shell that is the same as the folder name of the worktree is not told apart from it, and neither is a folder that is not in Git. The files are read as they are now, so a name that was taken out of them after the start is not seen.
- A folder that is mounted into a worktree is emptied like any folder.
- A bare repository has no main checkout, and `tidy` refuses it, also from a linked worktree of it.
- With a `docker` on PATH that is not running, every finished worktree stays.

## Limits of a stopped run

- The program sees no stop by itself. A session has to record it with `hard-eng blocked`. With no record, only a review whose brief was printed and that has no reply is told.
- The cause is what the caller says. The program does not ask the provider or the runner.
- The approved providers are one list in the program with one name, `claude`. No setting can change it. The setting has to come from the base commit when it exists.
- One record holds one stop for each job whose runner stopped, and one for each provider. A new stop for other files, or with another base commit and another word, replaces the record, so a branch has the stops of one base only.
- One record keeps one word for its base. After two stops with two names of one commit, the later name counts for both. A word such as `HEAD~1` names another commit after the next commit of the branch, and a pass over that one ends the stop. A word that follows the branch itself, such as `HEAD`, names the commit with the change after it is committed. Nothing differs from it then, and the stop ends with no pass.
- A pass counts only while it is the last run of that job for these files. When `main` moves again, or the job runs over another base, before `hard-eng blocked` was called, the stop is told until the job passes again.
- A record that an earlier build wrote has no word, so only a pass over its base commit ends it.
- The key of each job names every file of the repository. After a change of one file, no job of an old record still holds. After a move of the base branch, jobs can still hold.
- Only records in the default data folder count as done. A run with `--records` is not seen.
- A coverage record counts as done only while the reports of its test run are beside it.
- `hard-eng blocked` works out the job list and the keys of now from the whole project, as `check` and `verify` do, so it is too slow for a hook. A project that `check` refuses gets no record of a stop.
- The session start does not compare the files. It says that a stop is recorded, not that it still holds.
- A branch with a new name does not see the stop of the old name. A record of a deleted branch stays in the data folder. An open review of a branch that was amended or rebased is not told.
- The stops are files of one user. Another program of this user can write them, and the digest shows damage only.
- `hard-eng blocked <record file>` reads only that file. It does not compare the record with the files of now, so an old record is told as if it still holds, and a cause or a step to sign in can name a provider that is approved no longer.

## Limits of a change of versions only

- The review is left out only for `package.json` and the `bun.lock` at the top of the project. A new entry in a lock is new code of other people, and the job `packages` judges faults and age for that lock alone. For the other formats the answer gives only the kind for old findings, and the review stays.
- A yes says nothing about the code of the new version. A major version is a yes too. The types and the tests of the project have to show that it still works.
- These files are not read, and a change of one is a no: `bun.lockb`, `package-lock.json`, `yarn.lock`, `pnpm-lock.yaml`, `pnpm-workspace.yaml`, `poetry.lock`, `Pipfile.lock` and each other file that the README does not name. A `package.json` with the field `pnpm` is read, but a change in that field is a no.
- What an entry of a lock says about its package, such as its dependencies, its programs and its hash, is not compared with the registry. The program reads no network. A new version with a wrong hash of the right form is a yes, unless the hash is one that the old lock held.
- For `bun.lock` only the word of a hash and its signs are judged, not its length. The job `packages` compares that hash with the registry.
- In `uv.lock` the host of an address and the file name at its end are judged, not the folders between them. An index whose addresses do not end with the file name gives a no.
- Bun takes a package outside the range of a peer and writes that lock. The program answers no when such a package or its peer moves, so the review stays.
- An override with a version in its key, such as `a@^1`, can hold for some needs only, and the program does not know for which. When it moves, each need of that name must follow it. When it stays, its value or the range is enough. `package.json` must hold it as a table, `{ "a@^1": { ".": "1.0.0" } }`, because Bun writes that form into the lock. The short form is a no.
- Bun 1.5.0 gives no override to a need with another name, such as `npm:a@^1.0.0`. The program does the same, so only its own range counts.
- Only `bun.lock` and `deno.lock` are compared with their package files. For `pubspec.yaml`, `pyproject.toml` and `Cargo.toml` the program does not check that the lock holds what the file asks for, nor that a version of the lock is in the range. The package manager does that when it installs with a locked file.
- A package file whose lock is of another package manager, or that has no lock, is judged alone.
- `pubspec.lock` does not say which package needs which one. So the program cannot know why a package comes or goes, and answers no.
- A change of `sdks` or `environment` of a Dart package, of `requires-python` or of a Rust edition is a no.
- Known lock versions are 1 to 3 for `bun.lock`, 3 and 4 for `Cargo.lock`, 1 for `uv.lock` and 5 for `deno.lock`. A change of the lock version is a no.
- A version of two or four numbers in a package file is a no when it changes, but not in a Python file. There a pre-release such as `1.2rc1` is a no, and so is a range whose upper part moves. In a lock file a version of one or two numbers has zeros behind it. A build number after `+` has no order, so a move of the build number alone is a no.
- A requirement of Python with an epoch or a pre-release in the form `1.0rc1` cannot be ordered, and a change of one is a no.
- The dependency lists of `pyproject.toml` are compared in their order. A list in another order is a no when the names at one place differ.
- In `requirements*.txt` only `==` can move, and the lines are compared in their order. Another file name, such as `constraints.txt`, is not read.
- In the Deno settings only `imports` can move. A `scopes` entry or an import from `https:` must stay. A version that stands in source code is a change of source code.
- `deno.lock` can hold a package of npm two times with one version and other peers. The program then answers no.
- A comment that moves to another line, with the same text and in the same order, is not seen.
- When `decide` cannot order or understand one value, the review stays. A no is never a finding of `check`.
- The line about a `Podfile.lock` or a `Package.resolved` is no proof that the file is wrong, and a file that changed is not judged. Only Xcode and CocoaPods on a Mac can tell.
- The documentation of Flutter shows no command that writes `Package.resolved`, so the line gives none. The commands for a `Podfile.lock` come from the documentation of Flutter and CocoaPods and from a test of Flutter itself. This project has not run them on a Mac. `pod install` keeps the versions that the file holds. When a moved package needs a newer pod, it stops, and `pod update <pod>` is the next step.
- Only a `Podfile.lock` directly in the folder `ios` or `macos` of a folder with a `pubspec.yaml` is looked at. An app of another form, such as a Flutter module in an existing iOS app, gets no line.

## Limits of versions that fell behind

- The copy belongs to one clone on one machine. Another machine has its own.
- Only the names that the last `refresh` read are known. A name that came later is `not known` until the next one, and `not known` does not change the exit code.
- Only direct packages are read. A package that another package brings has no line; the job `packages` judges its faults. A range for peers holds no version in use. Overrides inside an override are named and not read.
- `package-lock.json`, `yarn.lock` and `pnpm-lock.yaml` are not read. A package file with no `bun.lock` at or above it is named.
- The newest version is what the registry says. A release that its owner marked as deprecated is still offered, and nothing says if a new version works with the code of the project. The types and the tests have to show that.
- Known faults are looked up for the versions in use and for the 10 newest releases of each package. An older release is never offered as a repair of a fault. With no stored list of faults, or an old one, the lines say that the faults are not read.
- The limit for the memory of Bun needs `/proc` with the list of the children of a thread, so there is none on a Mac. The question that finds the registry has 10 seconds, and `hard-eng packages refresh` has no such limits yet.
- A registry that hangs for each name costs 60 seconds for every 8 names of `refresh`. In `versions move` a hanging install costs 300 seconds.
- For two locks that hold the same package, `refresh` asks with the Bun settings of the first folder.
- The time of a release is what the registry or the host says. A host with more than 1,000 releases of one repository is refused by name.
- The releases of actions and tools were tested with a stand-in for GitHub whose answers follow its documentation. An action on another host, a pin on a tag, a pin without a comment and a comment with a tag of one or two numbers are named as `not a full pin`.
- `pin and comment differ` does not change the exit code.
- The day on which a hold was added is the date in its commit, and the author of a commit can write any date. In a clone with a part of the history it is the oldest commit that is there. A release that was held once and is held again a month later has no days left. An entry that is not committed counts from the day of the copy.
- The version of the program is read from an address in the form that `release/join.sh` writes for GitHub. Another address, or lines of two releases, get a line `not read`. The releases were tested with a stand-in, because none is published yet.
- `versions move` judges the default branch by `origin/HEAD`. Without it only `main` and `master` count as the default branch.
- `versions move` moves only what `version-only` can answer with yes. So an alias (`npm:<name>@<range>`), a range such as `1.x`, a package of a private registry, a tool and the program of `.he/hard-eng.lock` cannot move, and the lines say why for the first three. A `bun.lock` with no `configVersion` cannot move either, because Bun adds that field. Run `bun install` in a change of its own first.
- A `bunfig.toml` that names a security scanner stops the move of its folder, because Bun runs that scanner at each install, also with `--ignore-scripts`. A scanner in the settings of the user is not seen.
- `versions move` refuses a lock below a `package.json` whose `workspaces` hold a pattern that starts with `/`, without asking Bun if it fits.
- The release age of a lock is read from the `bunfig.toml` in its own folder, as Bun reads it. The one at the project root does not count for a lock in another folder, and a setting of the user is not read.
- When all packages together fail, each one is tried alone. Two that can move only together then stay, and the lines name both. Set them by hand.
- Bun also takes new releases, at least as old as the release age, of the packages that a moved package needs. They are in the difference of `bun.lock`.
- What a person writes into `bun.lock` during a `versions move`, or into a package file in the same moment in which the program writes it, can be lost.
- A `versions move` that is killed with a signal that no program can catch can leave changed files. The tree was clean before, so `git status` shows them all.
- The new version was not installed, so `versions move` does not show that it works. The job `packages` judges its faults and its age, as for each change.

## Limits of the Learn records

- A test that fails again is not counted, because a turn end runs no test. Only the findings of `check` count.
- The program cannot judge an answer. Three texts that differ are accepted.
- A cause has no line number. So another finding of the same rule in the same file counts as the same cause, when the count did not fall.
- Each change of the files counts, also one that did not try to repair the cause, such as work in another file or a rebase. After fewer findings, the next sighting is compared with the lower count, and after a report that does not name the cause, with none. That is so also when its job did not run, so fewer findings at the next run of the job can count.
- Only a passed turn end starts the count again. A pass of `hard-eng check` by hand is not seen, and a turn end with the files of the session start is no pass. A pass that meets a held lock or a failed write loses its reset, so the old count goes on.
- A line with no rule, or with a path so long that the cut of the line takes the rule, is counted by its job and file.
- A record belongs to a branch name in one clone. A renamed branch starts again, and another machine has its own records. A record of a merged or deleted branch stays until it is 30 days old and another record is saved. Lock files stay.
- A path in a report from outside the project is kept by its last part only.
- A record holds the name of a file, so a secret in a file name is stored.
- Of more than 200 causes in one report, only 200 are kept, so the count of the others starts again.
- Codex gives the model about 2,500 tokens of a reason and puts the rest in a file. The line of a second sighting comes last, so after a long report the agent can miss it.
- The line of the question has no `--root`. The agent has to run it inside the repository of the project.
- `--escaped` does not check that the fault was in the file of `--file`, that the file of `--now-by` is a test or that it finds the fault. A rule of the Dart analyzer and a TypeScript code are no known rule. No command asks for `--escaped` yet.
- The records are files of one user. Another program of this user can write them, and the digest shows damage only.

## Limits of the web guides

- The search compares words, with common endings cut off. It knows no meaning and no synonym, but for two: what `pop-up` and `sidebar` find is followed by the guides of `dialog popover` and of `navigation drawer`. A word that stands only in the text of a guide finds nothing. `reorder a list` puts the guide for a changing sort order first and not the drag guide, and `view transition` puts the guide for transitions in one document below five other transition guides.
- The one-line descriptions come from another upstream repository than the guide text, at its own commit. Nothing checks that a description still fits its guide.
- The script reads only the forms of description that upstream uses today. Another form, a new way to name the lookup tool or a new `npx` line stops the update by the name of the guide.
- The script judges an outside address only where `import`, `importScripts` or `src` names it in one piece. An address that code puts together, a stylesheet address and an install line with no version pass.
- The script takes the moving version off a package address and puts no version there. The reader has to choose one. An `npm install` line stays as upstream wrote it, because the lock file of the project then holds the version.
- The bytes of the archive are the same only with the same zlib. The hash of each file in it does not depend on zlib.
- The test of the script runs on small made-up sources. No test fetches upstream, so no test proves that the archive in the repository comes from the commits that the record names. Run the script again and compare.
- No job moves a pinned commit. The weekly job says that a source is behind, and a person runs the script. GitHub runs a scheduled job on the default branch only.
- `--behind` looks at the age of the oldest change that was not taken. A source is named when that change is old enough, also when newer ones follow.
- The guides are upstream text. A guide can say something that a rule of Hard Eng refuses, and the check then wins.

## Limits of the maker guides

- The rules change the orders that were read at the pinned commits. A new order in other words, with no tool, pipe, link or command that the script knows, goes into the program. A person reads the upstream changes before the commit of a new archive.
- An example can change live data, such as `alter system set` in a Postgres rule or a push with `--force` in the Appwrite guides. It stays as upstream wrote it, after the line that Hard Eng wins.
- A line that adds a library, such as `npm install` or `pip install`, names no version. The lock file of the project holds it.
- Only the two Supabase skills are taken. A new skill of Appwrite is taken, unless its name starts with `appwrite-review-`.
- The search of `read makers` has the limits of the web search. A description from upstream is one long line.

## Limits of the guides for agents

- Nothing checks that an agent reads a guide or does what it says. The evals measure that.
- The test of the commands in a text reads the words between back quotes and the `sh` blocks. It compares the command and its flags, not the values and not whether a flag is missing.
- The test of the guard reads one command at a time. A sentence that asks for a refused act in plain words is found only when it holds one of four fixed phrases about waiting.
- The project's own lines are not judged. They can say the opposite of the guide.

## Limits of the board add-on

- The check of a post knows a value by its kind only. A fact with 40 orders also lets 40 boxes be posted, a year of a fact passes as a count, and a number written as a word is not read.
- The check shows that a value stands in a fact, not that the sentence is true. A fact can also be steered: by arithmetic in `date` or `--jq`, by a format or alias in the Git settings, or by a file or commit that the agent wrote itself.
- `check`, `card` and most commands give times in UTC. A UTC clock time passes as written, also when the reader is in another zone.
- A due date is read from English words. "Not Thursday" still names Thursday. When the words name two days, each of them passes.
- The zone of a due date is known only when the script set the date with an offset. A date set by hand on the board is told in UTC. The offset is fixed, so near midnight a clock change between can move the count by one day.
- A comment whose answer was lost is looked for during seven days, by its exact text. A step that a later run repeats after a newer comment on the card, or after a day, posts its words a second time. A repeated step can upload its pictures a second time.
- An amount is known by its usual forms. `1.250.00 euros`, `iPhone 15 customers` and `BTC50` pass without a fact.
- A key or token is known only when it is the board's or the tracker's own, or has a well-known form. The content of an attached file is not read.
- An empty list from Trello is a right answer, so one sent by mistake reads as nothing new. `check` reads ten minutes back; a clock that is further ahead loses comments.
- Nothing runs on macOS in the gate, so the macOS forms of `date` are untested.
