# Learn

1. Remove the cause, or widen or add a check: a type, a rule or a test. Show that it fails on the old state. Text for agents is no check.
2. A fault found on the base branch: `hard-eng learn --escaped --rule <job or rule> --file <path> --missed-by <job> --now-by <test file or rule>`.
3. A correction by the person that binds later work: `docs/adr/<number>-<name>.md` says what was decided, why, what was turned down, and ``Applies to: `src/pay/` ``.

This project's own lines for a guide stand in `.agents/guides/<guide>.md`. `hard-eng read <guide>` prints them after its text, and no update touches them.
