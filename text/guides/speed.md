# Speed

Measure first. Name the step that takes the time, with a profile or a timing of each step, on data of real size. Change that step only, show that the result is equal, and measure again on the same quiet machine.

Look here first:
- One query for each row in a loop. Fetch them together, and test the number of queries at 1, 10 and 100 rows.
- Whole rows or whole lists where a few columns or one page are used.
- Waiting for calls one after the other that do not need each other. Run them side by side with a fixed limit.
- A filter or a sort with no index. Row rules in the database count too.
- A search through a list inside a loop. Build a set or a map one time before it.
- The same work again: parsing, a regular expression, a fetch with the same answer. Do it once at the border.
- Work in a request that nobody waits for. Give it to a job.
- On a page: script that is not needed for the first view, pictures without a size, a long task after a click.

- A queue has a limit for what runs and for what waits, and says what happens when it is full.
- A retry waits longer each time, has an end, and cannot do its work twice.
- A cache names who clears it and when. Without that answer, do not add one.

Keep the gain with a test that counts something: queries, calls, bytes. A test on seconds fails on a busy machine.

Checks and tests: start the app once for a run, split by measured time, run only what a change reaches. Never get faster by checking less.
