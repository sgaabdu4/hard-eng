# Screens

- First: `hard-eng parts "<job in plain words>"` lists fitting parts and templates. Above a new part, a comment names what each close part lacks: `Not Select: it holds one value, this step needs several.`
- Title, menu and buttons draw at once. A waiting part shows a placeholder of the same shape and size, never the text "Loading".
- A refresh updates only its rows, each with a stable key. A failed read shows an error, never "none".
- Motion: rare, at most 200 ms, only on the part that changes.
- Measure the first screen with `hard-eng screen` before the next, with `--views` when it gets data. Once committed, a separate reader judges them in `hard-eng look --base <commit>`. A merge asks for it.
