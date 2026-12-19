# Server-only E2E failures

Use this when an E2E case fails on the build server and passes on the developer machine.

1. Read the failed run's recording first. On GitHub, the local-stack job that Hard Eng writes keeps the suite's `test-results` folder when it fails, and a Playwright suite keeps a trace there. The GitLab job keeps none, because it reads the stored GitHub token; say so in the issue of step 3. Otherwise, a job with no recording gets an upload step before any other change, and then one run to get the recording.
2. Make one fix, with a test that fails first on the cause that the recording shows. Never guess a second cause without new evidence.
3. If the recording does not show the cause, open an issue with the run link and the recording link, then rerun the job once. The issue stays open.
4. A failure on that rerun blocks. Read its recording and go back to step 2.
5. Add no retry setting, and never rerun without that issue.
