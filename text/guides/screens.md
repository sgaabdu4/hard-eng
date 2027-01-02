# Screens

- First page or redesign: `hard-eng read unslop/direction`.
- Then: `hard-eng parts "<job in plain words>"` lists fitting parts and templates. Above a new part, a comment names what each close part lacks: `Not Select: one value only.`
- Title, menu and buttons draw at once. A waiting part shows a placeholder of its shape and size, never "Loading".
- A refresh updates only its rows, each with a stable key. A failed read shows an error, never "none".
- Motion: rare, at most 200 ms, only on the part that changes.
- Measure the first screen with `hard-eng screen` before the next, `--views` once it has data. Once committed, `hard-eng look --base <commit>` has another reader judge them; merges ask for it.
