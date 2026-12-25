# Build

1. Work on a branch of your own that starts at the newest base. Look first for open work on the same files.
2. When the checks fail before your first edit, repair that as its own change.
3. Build one behavior at a time, whole: its callers, stored data, errors and tests. A skeleton is not a result.
4. After each behavior run `hard-eng check --base <commit>`, and `hard-eng verify --base <commit>` when code changed. Commit it.
5. At the end, with a criteria file: `hard-eng plan --base <commit> --file <criteria> --moment verify`. Then the guide `ship`.

The least code that does the job:
- Look for what exists before you write: the project, then the standard library, the platform, an installed package. A new package needs a reason.
- Build what was asked, for the cases that are real today. No option, layer or fallback for later.
- Content that operators change is stored data, not code: a banner, a price, an opening time, a list of cities, an announcement between two dates.
- Remove what your change makes useless, in the same change.
- Keep a function under 10 branches. From 5 on, a test runs each of them.
- An error that the code survives is still told: log what failed and where. An empty answer must not look like a real one.

When something fails:
- Read the whole message. Make the failure happen again before you repair it.
- Write down two possible causes, and make the one observation that tells them apart. Do not try the same thing twice.
- Repair the cause where it starts. Then search for every other place with the same cause and repair those too.
- A run that takes much longer than usual is a fault. Find the slow step before you start it again.

An outside service: read its real contract or a recorded answer, never guess it. Tests use a fake at the network border, made from real answers. Before the change ships, run it one time against the test account that the project has: look for it in the settings and earlier answers before you ask for a new one. Send a new optional field there first, in a small change, then do the real run.
