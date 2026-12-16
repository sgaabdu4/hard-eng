# tool-pins-94476739e.out

Raw output; ANSI color codes removed.

```text
semgrep: held at 1.187.0 until 2026-12-26: Semgrep 1.188.0 and 1.189.0 miss 22 await-in-loop findings that 1.187.0 reports (semgrep/semgrep#12131); the pin moves when a release passes the hot-path tests
biome: pinned 2.6.10, newest stable release at least 2 days old 2.6.11
fallow: pinned 3.56.0, newest stable release at least 2 days old 3.57.0
mise: pinned 2026.12.6, newest stable release at least 2 days old 2026.12.7
skylos: pinned 5.11.0, newest stable release at least 2 days old 5.12.0
uv: pinned 0.13.14, newest stable release at least 2 days old 0.13.15
Move each pin in TOOL_VERSIONS in .hooks/tool_setup.py in a PR whose tests pass (the headless shell: SHELL_VERSION with each platform's SHELL_SHA256), or add a dated hold to TOOL_HOLDS that names the reason.
```
