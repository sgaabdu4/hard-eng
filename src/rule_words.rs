//! What a finding means and what to do, for each rule that gives no message of its own.

const RULES: &[(&str, &str)] = &[
    (
        "ai-sdk-retries",
        "a loop around an AI call adds retries to those of its kit. Remove the loop and set the retry count of the kit",
    ),
    (
        "compose-fixed-name",
        "two checkouts would share this name. Write it with ${COMPOSE_PROJECT_NAME}, as the note of this job says",
    ),
    (
        "e2e-writes-through-ui",
        "the journey writes through the backend. Do this step in the page, or move it to the setup",
    ),
    (
        "error-tracker",
        "the errors of this environment reach nobody, or stand under another name. The note of this job names the setting",
    ),
    (
        "events-not-named",
        "the code reads its event, and the project names none. Name them in hard-eng.json: `hard-eng read settings`. If none starts it, take this reading out",
    ),
    (
        "functions-in-a-circle",
        "this write starts another function, which leads back to this one without end. Let one of them write to a source that none of them watches",
    ),
    (
        "query-too-long",
        "the service refuses so long a query. Ask in parts, each with fewer values",
    ),
    (
        "query-unknown-column",
        "the tables of the backend hold no column of this name, so the service refuses the query. Repair the name, or bring the column into the file that lists the tables: the config of Appwrite, or the types that Supabase makes from the database",
    ),
    (
        "query-unknown-table",
        "the generated types of the backend hold no table or view of this name, so the service refuses the query. Repair the name, or make the types again from the database",
    ),
    (
        "settings-file",
        "the file does not fit the settings of the project. The note of this job says why",
    ),
    (
        "settings-missing",
        "another environment has a setting that this file lacks, so the site can break after the deploy. Add each one that the note of this job names, with the value of this environment",
    ),
    (
        "settings-secret",
        "a settings file holds a secret. Move it into the CI or a `.env.local` that Git ignores, and make a new one, because the old one is known now",
    ),
    (
        "settings-shared",
        "production uses the same place as another environment. Give it one of its own, as the note of this job says",
    ),
    (
        "settings-type",
        "one setting has two kinds of value. Write it with the same kind in each environment",
    ),
    (
        "settings-value",
        "the value cannot work in this environment. The note of this job names the setting",
    ),
    (
        "way-too-long",
        "a change waits too long before it is live. Run only what the change can affect, run jobs side by side, and give each one a `timeout-minutes`. A longer way is the choice of a person, with `way_minutes` in hard-eng.json",
    ),
    (
        "own-check-unknown",
        "Take it out, or list it in `own_checks` of hard-eng.json: `check`, `why`, `minutes`, `caught`. A person merges that",
    ),
    (
        "own-check-repeats",
        "`check` or `verify` looks at this already. Take the step out, or list the job in `own_checks` if they do not reach these files",
    ),
    (
        "own-check-gone",
        "Take it out of `own_checks` in hard-eng.json",
    ),
    (
        "own-check-limit",
        "Set `timeout-minutes` to at most three times the `minutes` in `own_checks` of hard-eng.json, or 10",
    ),
    (
        "deploy-repeats",
        "the push of this commit already deployed there. Leave the job out for a request that comes from the work branch, for example with `github.head_ref != 'develop'`",
    ),
    (
        "deploy-runs-mix",
        "two runs of this workflow are in the way of each other, so a test can read the deploy of another run. Give the whole workflow one `concurrency` group for all runs that deploy here, with `cancel-in-progress: false`",
    ),
    (
        "agent-text-size",
        "past this line the text is over its limit: 8,000 bytes, 36,000 for a further page of a skill. Cut what a check already says, or link a page",
    ),
    (
        "doc-link",
        "this link leads to no file or heading of the project. Name the right one, or remove the link",
    ),
    (
        "doc-not-named",
        "no other file names this page. Remove it if it only reports work that is done, or link it from the document that its readers open",
    ),
    (
        "doc-removed-name",
        "this line names a file, script, target or part of the code that is not there. Name the one that took its place, or remove the line",
    ),
    (
        "file-length",
        "the file is too long to be read whole. Split it, or mark it linguist-generated or linguist-vendored in .gitattributes if it is no own work",
    ),
    (
        "fixed-waits-tests",
        "the test waits a fixed time. Wait for the event or the state that it needs",
    ),
    (
        "hot-path-await-in-loop",
        "each pass waits for its own read. Read the list with one request, or start the reads together with a limit",
    ),
    (
        "hot-path-bool-array",
        "a list of booleans uses a whole slot for each one. Use a bit set",
    ),
    (
        "hot-path-in-process-cache",
        "a cache in memory hides slow work. Remove it and repair the query, index or algorithm",
    ),
    (
        "hot-path-json-column",
        "a JSON column cannot be typed or indexed well. Store each key as a typed column and each list as a table",
    ),
    (
        "hot-path-next-frame",
        "a zero or one frame delay hides an order problem. Wait for the event or call the work directly",
    ),
    (
        "hot-path-regex-in-function",
        "a constant pattern is built again on each pass or call. Build it one time at the top level",
    ),
    (
        "hot-path-sequential-awaits",
        "these calls wait for each other. Start independent calls together, or name the order with `inOrder` and a reason",
    ),
    (
        "hot-path-serial-helper",
        "the parallel helper runs one at a time. Raise its bound, or name the order with `inOrder` and a reason",
    ),
    (
        "hot-path-set-in-loop",
        "the loop builds the same set on each pass. Build it one time before the loop",
    ),
    (
        "hot-path-url-parse-in-loop",
        "the loop parses an address on each pass. Parse it one time where it enters, and pass the parsed value",
    ),
    (
        "hot-path-whole-rows",
        "the query reads whole rows. Name only the columns that the caller reads",
    ),
    (
        "no-local-backend",
        "no CI job starts this local backend. Add a step that runs `hard-eng stack -- <your test command>`. For Supabase `supabase start` counts too, and `supabase db start` does not",
    ),
    (
        "pbt-guards",
        "this setting switches a generated test or a proof off. Remove it and repair what the run finds",
    ),
    (
        "pinned-program-files",
        "this file is not what `install` of the pinned program writes, or it is gone. Run `.he/hard-eng install` and commit what it writes",
    ),
    (
        "positional-selectors",
        "the test finds an element by its position. Find it by role, label or test id",
    ),
    (
        "production-deploy-by-branch",
        "a push to a work branch deploys to production. Let the job run only on the release branch",
    ),
    (
        "production-deploy-by-request",
        "a pull request deploys to production before its merge. Let the job run only on a push to the release branch",
    ),
    (
        "python-dead-code-ast",
        "this module holds no code that runs. Remove it, or add the code that belongs in it",
    ),
    (
        "real-clock-tests",
        "the test reads the real clock. Give it a fixed time",
    ),
    (
        "rust-switch-off-guards",
        "this attribute switches a check off. Remove it and repair what the check reports",
    ),
    (
        "self-starting-function",
        "the function writes to a source of its own events, so each write starts it again. Write to a source that they do not watch",
    ),
    (
        "sentry-dsn-in-source",
        "a full Sentry address is in the source, so each environment reports to one project. Read it from the environment",
    ),
    (
        "server-list-broken",
        "a client cannot start with this list. Repair the entry that the line below the findings names",
    ),
    (
        "server-lists-differ",
        "the clients of this project get other servers. Write the entry in each list, or keep it switched off there",
    ),
    (
        "shellcheckrc-guard",
        "this setting switches a shell check off. Remove it and repair what the check reports",
    ),
    (
        "silent-drops",
        "a failed reply is dropped with no message. Report the error or return it to the caller",
    ),
    (
        "ui-atomic-layers",
        "a lower layer imports a higher one. Move the shared part down, or build the screen in the higher layer",
    ),
    (
        "ui-base-elements-in-library",
        "a base element is made outside the shared library. Use the component of the library",
    ),
    (
        "ui-colour-literal",
        "a colour is written by hand. Use the colour token of the design",
    ),
    (
        "ui-disclosure-part",
        "a part that opens and closes is made by hand. Use the shared component for it",
    ),
    (
        "ui-drag-source",
        "this drag code leaves out keyboard, touch or text input. Use a maintained drag library with a keyboard sensor, and try `hard-eng screen --drag`",
    ),
    (
        "ui-duplicate-react-key",
        "two elements of one list have the same key. Give each its own stable key",
    ),
    (
        "ui-faint-text",
        "no colour of DESIGN.md makes this text readable. Raise its opacity, or use a colour of the design that is made for quiet text",
    ),
    (
        "ui-font-family",
        "DESIGN.md does not name this font. Use a font of the design",
    ),
    (
        "ui-loading-states",
        "a loading text, a spinner or nothing stands in for the content. Show a skeleton in the shape of the content",
    ),
    (
        "ui-screen-styling",
        "a screen has its own style. Use a shared component, or move the style into one",
    ),
    (
        "ui-transition-all",
        "a transition of every property is slow. Name the properties that change",
    ),
    (
        "ui-typed-values",
        "a size or colour is written by hand. Use the token of the design",
    ),
    (
        "workflow-cache-warnings",
        "the cached browser folder is missing when the runner sets its own. Set PLAYWRIGHT_BROWSERS_PATH and cache that folder",
    ),
    (
        "workflow-secret-upload",
        "a failed run uploads files that can hold a secret. Upload only named report files",
    ),
    (
        "skill-form",
        "a skill needs a header that each host reads. Give it a YAML header with the name of its folder and a description of up to 1024 characters",
    ),
    (
        "starter-readme",
        "this readme still starts with the text of a starter. Say what the project is and how to run it",
    ),
    (
        "left-over-conflict-marker",
        "a merge conflict marker is left here. Solve the conflict and remove the marker",
    ),
    (
        "switch-off",
        "this line switches a check off. Remove it and repair what the check reports",
    ),
    (
        "test-retry",
        "a failed test starts again, so a fault that shows from time to time passes. Remove the retry and repair the test or the code",
    ),
    (
        "ui-unknown-colour",
        "Tailwind has no style for a class name here, so it draws nothing. Use a colour that `@theme` defines, or define this one. For `bg-opacity-50` write the share behind the colour: `bg-black/50`",
    ),
    (
        "test-not-run",
        "no command names or finds this test. Add it to a command that a check runs, or remove it",
    ),
    (
        "unread-file",
        "the program cannot read this changed file as text. Save it as UTF-8, or remove it",
    ),
    (
        "unread-syntax",
        "the program cannot read the syntax here, so no rule judges it. Repair the syntax",
    ),
    (
        "unknown-changes",
        "Git cannot show the changed lines of this file. Save it as UTF-8 text, or remove it",
    ),
];

/// A rule whose name is a sentence says all of this itself, so it has no words here.
pub fn of(rule: &str) -> Option<&'static str> {
    RULES
        .iter()
        .find(|(id, _)| *id == rule)
        .map(|(_, words)| *words)
}
