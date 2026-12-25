# Journeys

A journey is what one person does from the first screen to the result. Prove it on the running product, with the test tool that the project has.

- Do each step as the person does it: click, type, tap. A direct call to the database or the API may prepare the start and read the result. It never replaces a step.
- Find elements by role, label or test id. Wait for the state that you need.
- Check the visible result and what was stored. For a message to another person, read the fake inbox and check its text and receiver. "Sent" in a log is not enough.
- Walk every person the change touches. When a booking is cancelled, the customer and the provider each learn it.
- After each step the person knows what just happened and what comes next. No step is a dead end. A choice from a short list is a tap, not typing.
- Try the way back: a failed payment, a lost connection, a second click, a page load in the middle, an expired sign-in, a role without the right.
- In a list with details, go from A to B and back to A. Use 20 rows or more and a slow answer: that shows stale panels and jumping layouts.

Signing in: use the project's test accounts, one for each role. Never print a password or a session.

Shared test environments: mark each row that you make with a name for this run and remove it at the end, also after a failure. Put back every password, role and setting that you changed. Do not use a fixed port: take a free one.

Look at each picture yourself before you hand it over. Show the same screen, state and width before and after. A picture proves how it looks, not that it works.

For a web page read the matching platform guide first: `hard-eng read web <words>` finds it.
