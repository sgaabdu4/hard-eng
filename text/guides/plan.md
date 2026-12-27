# Plan

It is one file, `features/<name>/criteria.json`, and no other.

A small change needs none: documents only, or at most 3 files and 20 changed lines, with no added, deleted or renamed file, no shorter test file, and no settings, script, lock file, migration or agent instruction. Test files that only gain lines do not count, new ones too. A review counts them, and each removed test line needs one.

```json
{
  "schema_version": 1,
  "outcome": "What is different for the person, in one sentence.",
  "scope": "What changes, and what stays on purpose.",
  "undo": "Which commits to revert, and each step outside Git.",
  "criteria": [
    { "id": "total-has-tax", "text": "A cart with one taxed item shows the total with tax.",
      "proof": { "kind": "test", "file": "src/total.test.ts", "test": "adds the tax" } }
  ]
}
```

- `test`: a test shows the behavior. `journey`: an end-to-end test walks the person's steps. `pin`: a test that the base already holds keeps what must not change. `rule`: a rule of the program holds it: `rule` in place of `file` and `test`.
- `regression`: a repaired fault. Add `fixes`, the source files, and `same_cause`, the other places with this cause or the search that found none. See the test fail before the repair; both may share a commit.
- Give a row to each thing the request asks for (or leave it out in the scope), to each step that can fail, and to each person it touches, with the message they get.
- A hard-to-undo step (a dropped column, changed live data) is its own row, with a backup and the person's yes: `hard-eng ask`.
- Unreachable code removed, a rename or a move needs no new test: name one that stays, none for what is gone.
- Results that work alone: a pull request each.

Judge it with `hard-eng plan --base <commit> --file <criteria> --moment plan`.
