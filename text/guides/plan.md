# Plan

One file: `features/<name>/criteria.json`.

A small change needs none: documents only, or at most 3 files and 20 changed lines, with no added, deleted or renamed file, no shorter test file, and no settings, script, lock file, migration or agent instruction. Test files that only gain lines do not count, new ones too. A review counts them; each removed test line needs one.

```json
{
  "schema_version": 1,
  "outcome": "What is different for the person, in a sentence.",
  "scope": "What changes, what stays. Assumed: unsaid rules.",
  "undo": "Which commits to revert, and each step outside Git.",
  "flow": ["<Mermaid now>", "<Mermaid new>"],
  "criteria": [
    { "id": "total-has-tax", "text": "A cart with one taxed item shows the total with tax.",
      "proof": { "kind": "test", "file": "src/total.test.ts", "test": "adds the tax" } }
  ]
}
```

- `test`: a test shows the behavior. `journey`: an end-to-end test walks the person's steps. `pin`: a test that the base already holds keeps what must not change. `rule`: a rule of the program holds it: `rule` in place of `file` and `test`.
- `regression`: a repaired fault. Add `fixes`, the source files, and `same_cause`, the other places with this cause or the search that found none. See the test fail before the repair; both may share a commit.
- Give a row to each thing the request asks for (or name it in the scope), to each step that can fail, and to each person it touches, with its message.
- A hard-to-undo step (dropped column, changed live data) is its own row, with a backup and the person's yes: `hard-eng ask`.
- Dead code removed, a rename or a move needs no new test: name one that stays, none for what is gone.
- Results that work alone: a request each.

Judge it with `hard-eng plan --base <commit> --file <criteria> --moment plan`.
