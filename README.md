# Hard Eng

Hard Eng is one program that coding agents run inside a project. It decides which checks run, runs each one time, and keeps the proof.

This branch is the from-scratch rebuild. It starts empty. The version that projects use today is on `develop` and `main` until the switch.

## Build and check

```sh
./gate.sh
```

The gate runs the format check, the lints as errors, the switch-off scan and the tests. CI runs the same file.
