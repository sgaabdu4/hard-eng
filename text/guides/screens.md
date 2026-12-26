# Screens

Before you build a page, pop-up or card, `hard-eng parts "<job in plain words>"` lists fitting parts and templates. The plan names the template, parts and states. Use the parts and tokens of the project. A new color, size or part goes into the shared library first, with every state: empty, loading, error, long text, no right.

Above a new part, a comment names the prop, size or step that each close part lacks: `Not Select: it holds one value, this step needs several.`

Nothing flashes or jumps between two screens:
- The shared frame stays in place when the page changes, and the old page stays until the next one can draw.
- All reads of a page start together. Data read before shows at once and is refreshed in place. A change or refresh updates only its own rows, each with a stable key.
- Only a part that waits for data shows a placeholder, in the shape and size of the data. Title, menu and buttons draw at once. No empty page and no "Loading" text.
- A read that failed or took too long is an error on the screen, never "none".
- An entrance plays once, at the first arrival. A tap shows its effect at once. Respect reduced motion.

Measure the first screen with `hard-eng screen` before you start the next one: a fault in a shared part is then repaired once. Try the longest real value, many rows and none, a phone and a wide window.

When all screens are finished, `hard-eng look --base <commit>` has a separate reader judge a picture of each one. The merge asks for it.
