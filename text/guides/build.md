# Build

1. A branch of your own from the newest base. Look first for open work on the same files.
2. One behavior at a time, whole, with its test.
3. When all of it stands, in one command: `hard-eng check --base <commit> && hard-eng verify --base <commit>`. Then commit, and with a criteria file `hard-eng plan --base <commit> --file <criteria> --moment verify`. Then the guide `ship`.

- Repair a fault at its cause. Then search for every other place with the same cause and repair those too.
- One question, such as "is this invoice paid", has one owner. When two places answer it, move the answer to one and let the others ask.
- Log each error that the code survives: what failed and where. Show it on the screen as an error, never as an empty or a normal answer.
- Texts, prices and dates that an operator changes are stored data, not code.
