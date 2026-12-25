# Tests

Keep a test when you can name the fault that makes it fail. Remove your own test when you cannot.

- Take the expected result from the request or the contract, never from the code under test. A test that repeats the calculation proves nothing.
- A step of a person gets an end-to-end test at the real entry point. Logic with many input cases gets a table of cases. Glue between the two needs no test of its own.
- Check what comes out: a returned value, a stored row, the text on the screen, the message that was sent. Do not check that an inner function was called.
- Choose the cases that break things: empty, one, many, the exact limit, the longest real value, denied access, a failed call, the same request twice, two people at once.
- A repair starts with a test that fails on the old code for the right reason. A setup error is not that failure.
- For a parser, a price, a date or a state machine, test a rule over many made inputs: read back what was written, totals stay equal, a second run changes nothing. Keep each input that once failed as a fixed case.
- Replace only what is outside the project: network, clock, paid service. The fake answers with recorded real answers. The project's own parts stay real.
- Set the time and the time zone inside the test. Wait for the thing that you check, never for a number of seconds. Move a fake clock when time has to pass.
- Each test makes its own data and can run alone, in any order and beside the others. Start the app or the database once for the run.
- A message that tells the person or the agent what to do next gets a test that takes this step.

For logic with many cases `hard-eng faults --base <commit>` names changed lines whose fault no test notices.

Never loosen, skip or delete a test to get a pass. When a test is wrong, say why in the commit that corrects it.
