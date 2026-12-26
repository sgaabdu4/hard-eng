# Plan

A plan is one file, `features/<name>/criteria.json`. Write no other plan.

A small change needs none: documents only, or at most 3 files and 20 changed lines, with no added, deleted or renamed file, no removed test line, and no settings, script, lock file, migration or agent instruction.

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
- Give a row to each thing that the request asks for (or leave it out in the scope), to each step that can fail, and to each person whom the change touches, with the message they get.
- A hard-to-undo step (a dropped column, a change of live data) is its own row, with a backup and the person's yes: `hard-eng ask`.
- Removed code that nobody can reach needs no new test: name one that stays.
- Results that work alone are separate pull requests.

Judge the file with `hard-eng plan --base <commit> --file <criteria> --moment plan`. Then build.
