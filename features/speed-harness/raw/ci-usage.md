# ci-usage.out

Raw output; ANSI color codes removed.

```text
sgaabdu4/hard-eng, last 150 runs: 150 runs, 1393 jobs. Billed 4708 min (1172 rounding up to whole minutes); cancelled 46, failed 139; 24 jobs never got a runner and are not billed; 0 self-hosted jobs are not billed; 25 jobs still running are not counted. Standard runners on public repositories are free.
billed  runs  median s  p90 s  workflow / event / job
   720    16       248    285  Canary / push / new project (scaffold-flutter, macos-latest)
   360    16       113    132  Canary / push / new project (scaffold-opennext, macos-latest)
   290    16        79     85  Canary / push / new project (brownfield-itsdangerous, macos-latest)
   280    16        73     89  Canary / push / new project (scaffold-vite, macos-latest)
   280    16        88     99  Canary / push / new project (scaffold-nextjs, macos-latest)
   200    16        56     63  Canary / push / new project (greenfield-python, macos-latest)
   187    34       328    402  Hard Eng / pull_request / hard-eng-tests 12
   150    34       243    306  Hard Eng / pull_request / hard-eng-tests 11
   147    34       237    310  Hard Eng / pull_request / hard-eng-tests 2
   146    34       241    307  Hard Eng / pull_request / hard-eng-tests 10
   139    33       242    274  Hard Eng / pull_request / hard-eng-tests 4
   135    35       208    264  Hard Eng / pull_request / hard-eng-tests 7
   131    34       211    273  Hard Eng / pull_request / hard-eng-tests 8
   128    34       209    253  Hard Eng / pull_request / hard-eng-tests 5
   121    34       219    255  Hard Eng / pull_request / hard-eng-tests 9
   119    34       207    245  Hard Eng / pull_request / hard-eng-tests 6
   106    34       167    205  Hard Eng / pull_request / hard-eng-tests 3
   101    35       160    194  Hard Eng / pull_request / hard-eng-tests 1
    77    26       149    162  Canary / pull_request / new project (scaffold-flutter, ubuntu-latest)
    67    36        66    154  Hard Eng / pull_request / hard-eng-checks
    49    16       157    168  Canary / push / new project (scaffold-flutter, ubuntu-latest)
    38    38         6     12  PR text / pull_request / pr text
    34    28        58     64  Canary / pull_request / new project (scaffold-opennext, ubuntu-latest)
    33    33        18     25  Hard Eng / pull_request / hard-eng
    32    32         8      9  Canary / pull_request / canary targets
Slowest jobs, median s:  queue  setup    run  total  runs  workflow / job
                             2     11    260    273    55  Hard Eng / hard-eng-tests 12
                             2    246      0    248    16  Canary / new project (scaffold-flutter, macos-latest)
                             2     10    187    199    55  Hard Eng / hard-eng-tests 11
                             2     11    178    191    55  Hard Eng / hard-eng-tests 10
                             2     10    179    191    55  Hard Eng / hard-eng-tests 2
Runs on push and pull_request: Canary / canary (push 20 min, pull_request 30 min)
Runs on push and pull_request: Canary / canary targets (push 20 min, pull_request 32 min)
Runs on push and pull_request: Canary / new project (brownfield-itsdangerous, ubuntu-latest) (push 16 min, pull_request 28 min)
Runs on push and pull_request: Canary / new project (greenfield-python, ubuntu-latest) (push 16 min, pull_request 28 min)
Runs on push and pull_request: Canary / new project (scaffold-flutter, ubuntu-latest) (push 49 min, pull_request 77 min)
Runs on push and pull_request: Canary / new project (scaffold-nextjs, ubuntu-latest) (push 16 min, pull_request 28 min)
Runs on push and pull_request: Canary / new project (scaffold-opennext, ubuntu-latest) (push 24 min, pull_request 34 min)
Runs on push and pull_request: Canary / new project (scaffold-vite, ubuntu-latest) (push 16 min, pull_request 28 min)
Runs on push and pull_request: Canary / new project (update-python, ubuntu-latest) (push 16 min, pull_request 28 min)
Runs on push and pull_request: Hard Eng / hard-eng (push 21 min, pull_request 33 min)
Runs on push and pull_request: Hard Eng / hard-eng-checks (push 21 min, pull_request 67 min)
Runs on push and pull_request: Hard Eng / hard-eng-tests 1 (push 21 min, pull_request 101 min)
Runs on push and pull_request: Hard Eng / hard-eng-tests 10 (push 21 min, pull_request 146 min)
Runs on push and pull_request: Hard Eng / hard-eng-tests 11 (push 21 min, pull_request 150 min)
Runs on push and pull_request: Hard Eng / hard-eng-tests 12 (push 21 min, pull_request 187 min)
Runs on push and pull_request: Hard Eng / hard-eng-tests 2 (push 21 min, pull_request 147 min)
Runs on push and pull_request: Hard Eng / hard-eng-tests 3 (push 21 min, pull_request 106 min)
Runs on push and pull_request: Hard Eng / hard-eng-tests 4 (push 21 min, pull_request 139 min)
Runs on push and pull_request: Hard Eng / hard-eng-tests 5 (push 21 min, pull_request 128 min)
Runs on push and pull_request: Hard Eng / hard-eng-tests 6 (push 21 min, pull_request 119 min)
Runs on push and pull_request: Hard Eng / hard-eng-tests 7 (push 21 min, pull_request 135 min)
Runs on push and pull_request: Hard Eng / hard-eng-tests 8 (push 21 min, pull_request 131 min)
Runs on push and pull_request: Hard Eng / hard-eng-tests 9 (push 21 min, pull_request 121 min)
```
