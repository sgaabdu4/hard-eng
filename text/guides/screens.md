# Screens

- Before you build: `hard-eng parts "<job in plain words>"` lists the parts and templates that fit. Above a new part, a comment names what each close part lacks: `Not Select: it holds one value, this step needs several.`
- Title, menu and buttons draw at once. A part that waits for data shows a placeholder with the shape and size of what comes, never the text "Loading".
- A refresh updates only its own rows, each with a stable key. A read that failed is an error on the screen, never "none".
- Measure the first screen with `hard-eng screen` before the next, with `--views` when it gets data. When all are committed, a separate reader judges them in `hard-eng look --base <commit>`. A merge asks for it.
