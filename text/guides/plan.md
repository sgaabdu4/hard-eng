# Plan

A plan is one file, `features/<name>/criteria.json`. Write no other plan.

A small change needs none: documents only, or at most 3 files and 20 changed lines, with no added, deleted or renamed file, no removed test line, and no settings, script, lock file, migration or agent instruction.

Removing code that nobody can reach needs a plan, no new test: name a test that stays. `hard-eng check` (types) and a search for the name, also in texts, settings and routes, show that nothing used it, but not for a name built at run time.

```json
{
  "schema_version": 1,
  "outcome": "What is different for the person who asked, in one sentence.",
  "scope": "What changes, and what stays as it is on purpose.",
  "undo": "The steps back: which commits to revert, and each step outside Git.",
  "criteria": [
    { "id": "total-has-tax", "text": "A cart with one taxed item shows the total with tax.",
      "proof": { "kind": "test", "file": "src/total.test.ts", "test": "adds the tax" } }
  ]
}
```

- `test`: a test shows the behavior. `journey`: an end-to-end test walks the person's steps. `pin`: a test that the base already holds keeps what must not change. `rule`: a rule of the program holds it, with `rule` in place of `file` and `test`.
- `regression`: a fault is repaired. Add `fixes`, the source files, and `same_cause`, the other places with this cause or the search that found none. Commit the failing test first and the repair after it.

Before you write the rows:
1. Read the request again. Each thing it asks for gets a row, or the scope leaves it out.
2. Read the code that does this today.
3. Name each person that the change touches: the one who acts, the one on the other side, staff. Walk each one's way to the end, with every message they get (mail, SMS, chat, push), what happens when a step fails, and how they get back. Each step that can go wrong gets a row.
4. Words, prices, dates and lists that an operator changes are stored data with a way to edit them, not constants in code.
5. A call to a model needs a reason why code cannot decide: read the guide `ai-calls`.
6. A hard-to-undo step (a dropped column, a change of live data) is its own row, with a backup and the person's yes: `hard-eng ask`.

Results that work alone are separate pull requests.

Ask only about a choice that changes the result and that the code, the data and earlier answers do not settle: `hard-eng answers --find <words>` shows those. Put the questions together, each with a recommendation.

Judge the file with `hard-eng plan --base <commit> --file <criteria> --moment plan`. Then build.
