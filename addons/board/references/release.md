# Testing moves and releases

## Testing move

- Use one command: `move <card> testing --comment FILE`. The comment tags the tester and says what to try, with the test site link when there is one.
- A screen change needs `--proof` pictures and one `--shows` for each. Each picture shows before and after side by side at the same screen, state and width, with red boxes around each change. Each has a [proof file](mockups.md#proof-file).
- A drag, swipe or animation also needs a video (`.mp4` or `.webm`) of it on the test site. A picture cannot show a page jump or a missing animation.
- `--check TEXT` is only for work without a screen.
- Open checklist items block the move. `tick` each one only when it is proven.
- A new or changed save needs one real save on a deployed test environment first, read back and removed. Tests and fakes are not proof.
- A change to sign-in, permissions, payments or personal data needs a security review by a worker first.
- Compare the built screen with the approved mockups. Each difference goes back to the worker.

## Releases

- One release worker releases finished branches and runs the one-time steps they need. Release each card once it is ready. Never hold one for a bigger batch.
- Where the project has Hard Eng, a worker merges with `hard-eng merge --repo <owner>/<name> --pr <N> --method <method>`. Its refusal stands. Never merge another way.

## Test site on develop

When `base` in `trello.json` is `develop`, a merge to `develop` is a test release. For a production release:

1. Run `git fetch origin`. Take the full 40-character commit ID from `git rev-parse origin/develop`. A short ID is refused.
2. Only then list the cards whose PR merged into `develop` since the last production release, so nothing lands in that commit after your list.
3. Each card needs approval from its own tester, given after its last PR merged into `develop`. A failed card, or a card back in `doing`: do not merge. Fix or revert it on `develop` first.
4. Brief a release worker with that ID. When the checks of the `develop` to `main` PR pass, it merges only while `gh pr view <N> --json headRefOid` shows that ID. It never uses a newer ID. Another ID or a refused merge: it reports back, and you start again at step 1. While it runs, start nothing that merges into `develop`.
5. It reads `headRefOid` again after the merge, and reports another ID to the owner at once. It waits until the production run passes and production shows the cards. Then move those cards to `done`.
