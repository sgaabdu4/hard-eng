# check-static-fail.out

Raw output; ANSI color codes removed. The machine's temp folder is shown as `<temp>`; the byte counts in the baseline are from the output before that change.

```text
Secret history scan covers commits since 4fd4182.
Checking every package: .hooks/zz_baseline_fault.py changes how every package is checked.
Size: big, because it adds, deletes or renames the file .hooks/zz_baseline_fault.py; a plan is needed.
Prepare native tools: npm:jscpd@5.4.3, uv@0.13.14
CHECK ./security
CHECK ./complexity
CHECK ./dead-code
CHECK ./duplicates
CHECK ./declarations
OUTPUT ./complexity
All checks passed!
PASS complexity (exit 0; elapsed 0.292s; limit 600s per command) @ .
OUTPUT ./duplicates
JSON report saved to coverage/jscpd/jscpd-report.json
time: 807.415ms
PASS duplicates (exit 0; elapsed 0.994s; limit 600s per command) @ .
OUTPUT ./declarations
Scanning 294 files...

Success! No dependency issues found.
PASS declarations (exit 0; elapsed 1.458s; limit 600s per command) @ .
OUTPUT ./dead-code
PASS dead-code (exit 0; elapsed 31.649s; limit 600s per command) @ .
OUTPUT ./security
               
               
┌─────────────┐
│ Scan Status │
└─────────────┘
  Scanning 3542 files tracked by git with 285 Code rules:
                                                                                                                        
  Language      Rules   Files          Origin   Rules                                                                   
 ─────────────────────────────        ────────────────                                                                  
  python          163     813          Custom     285                                                                   
  ts               89      15                                                                                           
  js               68       4                                                                                           
  <multilang>       1       1                                                                                           
                                                                                                                        
FAIL security: Command '['uvx', 'semgrep@1.187.0', 'scan', '--timeout', '0', '--config', '.agents/skills/he/semgrep/performance.yaml', '--config', '<temp>/hard-eng-packs/8eb1ac1eaf0926a8b0434a68552f74edcda40db4/a86ade6b8eb7b995.yaml', '--config', '.agents/skills/he/semgrep/python.yaml', '--config', '<temp>/hard-eng-packs/8eb1ac1eaf0926a8b0434a68552f74edcda40db4/b89a93e7668d3f77.yaml', '--jobs', '6', '--error', '--time', '--json', '--output', 'coverage/semgrep.json', 'setup.py', 'new_project.py', 'release_canary.py', 'official_skills.py', 'hook_work.py', 'project_compare.py', '.hooks', 'tests', '.agents/skills']' timed out after 600 seconds; elapsed 603.815s; limit 600s per command @ .
Hard Eng: security stopped at its limit; recent passes took 196.5s, 182.2s; run it alone: `uvx semgrep@1.187.0 scan --timeout 0 --config .agents/skills/he/semgrep/performance.yaml --config <temp>/hard-eng-packs/8eb1ac1eaf0926a8b0434a68552f74edcda40db4/a86ade6b8eb7b995.yaml --config .agents/skills/he/semgrep/python.yaml --config <temp>/hard-eng-packs/8eb1ac1eaf0926a8b0434a68552f74edcda40db4/b89a93e7668d3f77.yaml --jobs 6 --error --time --json --output coverage/semgrep.json setup.py new_project.py release_canary.py official_skills.py hook_work.py project_compare.py .hooks tests .agents/skills` in .
Rerun: python3 .hooks/hard-eng.py check --gate ./security --base origin/develop
Hard Eng: repository changes need an applicable PLAN.md; use the HE Plan template
Hard Eng: verification failed in ./security; the next stage is blocked.
```
