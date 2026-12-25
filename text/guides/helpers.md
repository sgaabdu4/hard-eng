# Helpers

A helper is another agent that you start. Use one for work that can run beside yours, or for a reader who must not know your reasons, such as a review. Do a few tool calls yourself.

- Name the model for each helper: a strong one for planning and reviews, a cheaper one for carrying out an agreed plan, the cheapest for looking something up. An unnamed model is the most expensive by accident.
- The brief is all that a helper knows. Give the goal, what is settled, the files to read, what it may change, how to prove the result, what to hand back, and the time by which it is needed.
- Two helpers never write in one checkout. Give each its own worktree, port and data.
- Start all independent work at once. At most one heavy build or test run for each two processors.
- A long run goes to the background, and its end notice wakes the one who started it. When no notice will come, start a background command that ends when the thing is done. No loop asks again and again.
- A helper saves after each step, as a commit and a short note. After a stop, a new helper goes on from there.
- Look at a helper that wrote nothing for 20 minutes.
- A helper never asks the person for a secret. It stops and tells you which file is missing.

"It passed" from a helper is a claim. Read the diff, and run the checks on the joined result yourself. Tell the person what you checked and what was only reported to you.
