# Screens

Before you build a page, a pop-up or a card, `hard-eng parts "<job in plain words>"` lists the parts and templates that fit. The plan names the template, the parts and the states that you use. Use the parts and tokens that the project has. A new color, size or part goes into the shared library first, with every state: empty, loading, error, long text, no right. Above a new part, a comment says why each close part cannot do its job: `Not Select: it holds one value only, and this step needs several.` Say it with the prop, size or step that is missing.

Nothing flashes or jumps between two screens:
- The shared frame stays in place when the page changes, and the old page stays until the next one can draw.
- All reads of a page start together. What was read before shows at once and is refreshed in place. A change or a refresh updates only its own rows, each with a stable key.
- Only a part that waits for data shows a placeholder, with the shape and size of what comes. Title, menu and buttons draw at once. No empty page and no "Loading" text.
- A read that failed or took too long is an error on the screen, never "none".
- An entrance plays one time, at the first arrival. A tap shows its effect at once. Respect reduced motion.

Capture and measure the first screen that you built before you start the next one: a fault in a shared part is then repaired one time. `hard-eng screen` does it. Try it with the longest real value, with many rows and with none, on a phone and on a wide window.

When all screens are finished, `hard-eng look --base <commit>` has a separate reader judge a picture of each one. The merge asks for it.
