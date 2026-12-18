# Hard Eng

Hard Eng is one program that coding agents run inside a project. It decides which checks run, runs each one time, and keeps the proof.

This branch is the from-scratch rebuild. It starts empty. The version that projects use today is on `develop` and `main` until the switch.

## Build and check

```sh
./gate.sh
```

The gate runs the format check, the lints as errors, the switch-off scan and the tests. CI runs the same file.

## Commands

`hard-eng check --base <commit>` is the turn-end check: format, lint, types and added switch-offs. It never runs a test.

`hard-eng verify --base <commit>` runs the tests of the picked packages with the pinned Bun. The program sets the flags and Bun writes a JUnit report and an LCOV report. The result comes only from those reports.

- A test file of a picked package that has no test case in the JUnit report makes the run invalid. This holds when a project setting hides the file, and when the file cannot load.
- A run that exits 0 with no report is invalid. The reports of an earlier run are deleted before Bun starts.
- The package that the change does not reach is not run.
- One record is written for the job `js-test`. Its evidence is the JUnit report.
