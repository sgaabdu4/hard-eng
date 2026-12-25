# Learn

Read this after one of three events: the same failure came twice, a fault was found on the base branch, or the person corrected you. Else, no look back.

1. Name the cause, with the observation that shows it. The same message twice is not yet the same cause.
2. Name the check that should have stopped it: type, rule, test, journey or review. Say why it did not.
3. Make that check catch it. The best repair removes the cause, so that the fault cannot be written. Next is a type, a constraint, a rule or a test. Text for agents comes last, only for what code cannot decide, with the reason beside it.
4. Show it: the check fails on the old state and passes on the repaired one, and a correct case close to it still passes. A fault found on the base branch: record it with `hard-eng learn --escaped`; `hard-eng read commands` has the form.
5. Search for the same cause elsewhere and repair those places too.

A correction by the person is often a lasting decision. Write one that binds later work to `docs/adr/<number>-<name>.md`: what was decided, why, for which paths, and what was turned down. A choice for this task alone stays in the task.

Put a lesson for this project's own way of working into the project's lines for a guide: `.agents/guides/<guide>.md`. `hard-eng read <guide>` prints them after its own text, and no update touches them.

Do not keep a diary of failures, and do not add a check for something that happened one time and cannot happen again.
