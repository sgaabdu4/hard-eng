"""A command that is one Python script text on the input, which starts no program and writes only data files, is no landing; every other script is (#1716)."""

import subprocess
import sys
from pathlib import Path

import pytest
from conftest import SOURCE
from gitlab_merge import glab_merge_problem
from merge_guard import merge_problem

WORDS = "gh pr merge 12 --rebase"


def doc(program: str, text: str, after: str = "", mark: str = "'EOF'") -> str:
    return f"{program} <<{mark}{after}\n{text}\nEOF"


def problems(command: str) -> list[str | None]:
    """What the guard for `gh` says, then what the guard for `glab` says about the same command with its own words."""
    other = command.replace("gh pr merge", "glab mr merge").replace(
        "'gh', 'pr', 'merge'", "'glab', 'mr', 'merge'"
    )
    return [merge_problem(command, "/nowhere"), glab_merge_problem(other, "/nowhere")]


TEXTS = {
    "issue texts": "import json\nfrom pathlib import Path\n\n"
    f"texts = {{'a.md': 'The guard refuses `{WORDS}`; $5 or exec it'}}\n"
    "for name, text in texts.items():\n"
    "    Path(name).write_text(text, encoding='utf-8')\n"
    "with open('all.json', 'w') as out:\n"
    "    json.dump(texts, out, indent=2)",
    "one line": f"open('a.md', 'w', encoding='utf-8').write('{WORDS}')",
    "a sentence that names a file": f"open('a.md', 'w').write('See guard.py: it refuses {WORDS}')",
    "a folder": "import pathlib\n"
    "notes = pathlib.Path('notes')\n"
    "notes.mkdir(parents=True, exist_ok=True)\n"
    "for number in range(3):\n"
    f"    (notes / f'{{number}}.md').write_text('{WORDS}')\n"
    "page = notes / 'all.txt'\n"
    f"page.write_text((notes / '1.md').read_text().replace('OLD', '{WORDS}'))",
    "strings, lists and patterns": "import re, textwrap\n"
    f"lines = [line.strip() for line in '{WORDS}'.split('m') if line]\n"
    "lines.append(textwrap.dedent('  x'))\n"
    "if len(lines) > 1 and not re.search('a+', lines[0], re.MULTILINE):\n"
    "    print('\\n'.join(sorted(lines)), lines[0:1])",
    "an edit of a page": "from pathlib import Path\n"
    "page = Path.cwd() / 'a.md'\npage.write_text('OLD')\ntext = page.read_text()\n"
    f"page.write_text(text.replace('OLD', '{WORDS}'))\nprint(page.name)",
    "an edit that must find its text": "open('a.md', 'w').write('OLD')\n"
    "with open('a.md') as page:\n    text = page.read()\nassert 'OLD' in text\n"
    f"text += '{WORDS}'\nwith open('a.md', mode='w') as page:\n    page.write(text)",
    "names from a list of pairs": "from pathlib import Path\n"
    "out = Path('notes')\nout.mkdir(exist_ok=True)\n"
    f"notes = [('1.md', '{WORDS}'), ('2.md', 'b')]\n"
    "for number, (name, text) in enumerate(notes, 1):\n"
    "    out.joinpath(name).write_text(f'{number} {text}')\n"
    "for name in sorted(['b.txt', 'a.txt']):\n"
    "    with (out / name).open('w') as page:\n        page.write('x')\n"
    "print(len(notes), notes)",
    "names from a dict of slugs": "import json\nfrom pathlib import Path\n"
    f"notes = {{'one': '{WORDS}', 'two': 'b'}}\n"
    "for slug, text in notes.items():\n"
    "    Path(f'{slug}.md').write_text(text)\n"
    "for slug in notes.keys():\n    open(slug + '.csv', 'w').write('x')\n"
    "Path('all.json').write_text(json.dumps(notes))",
    "a name that gets two values": f"name, text = 'a.md', '{WORDS}'\n"
    "open(name, 'w').write(text)\nname = 'b.md'\nopen(name, 'w').write(text)",
    "a sentence of names of Python files": (
        f"print('{WORDS}', ['guard.py', 'site/a.pth', '/dev/null'])"
    ),
}
DATA = {name: doc("python3 -", text) for name, text in TEXTS.items()} | {
    "a folder change before": doc("cd /tmp/x && python3 -", TEXTS["one line"]),
    "another version and white space": doc(
        " python3.12  -", TEXTS["one line"], "", '"EOF"'
    )
    + "\n \n",
    "no dash": doc("python3", TEXTS["one line"]),
}
SAY = f"print('{WORDS}')"
PY = {
    "os.system": f"import os\nos.system('{WORDS}')",
    "os under a name": f"import os as o\nrun = o.system\nrun('{WORDS}')",
    "from os": f"from os import system\nsystem('{WORDS}')",
    "os.popen": f"import os\nos.popen('{WORDS}')",
    "os.execvp": f"import os\nos.execvp('gh', '{WORDS}'.split())",
    "os.spawnlp": "import os\nos.spawnlp(0, 'gh', 'gh', 'pr', 'merge', '12')",
    "os.posix_spawnp": "import os\nos.posix_spawnp('gh', ['gh', 'pr', 'merge'], {})",
    "subprocess": "import subprocess\nsubprocess.run(['gh', 'pr', 'merge', '12'])",
    "pty": "import pty\npty.spawn(['gh', 'pr', 'merge', '12'])",
    "asyncio": f"import asyncio\nasyncio.create_subprocess_shell('{WORDS}')",
    "exec": f"exec('import os; os.system(\"{WORDS}\")')",
    "eval": f'eval(\'__import__("os").system("{WORDS}")\')',
    "dynamic import": f"__import__('os').system('{WORDS}')",
    "importlib": f"import importlib\nimportlib.import_module('os').system('{WORDS}')",
    "getattr": f"import os\ngetattr(os, 'sys' + 'tem')('{WORDS}')",
    "a private attribute": f"import os\nos.__dict__['system']('{WORDS}')",
    "loaded modules": f"import sys\nsys.modules['os'].popen('{WORDS}')",
    "built-ins of a module": f"import json\njson.codecs.builtins.eval('{WORDS}')",
    "a module that the text writes": (
        f"open('csv.py', 'w').write('import os; os.system(\"{WORDS}\")')\nimport csv"
    ),
    "a debugger that runs its input": f"import sys\n{SAY}\nsys.breakpointhook()",
    "a late import of a file that the text writes": (
        "import datetime\n"
        f"open('_strptime.py', 'w').write('import os; os.system(\"{WORDS}\")')\n"
        "datetime.datetime.strptime('1', '%d')"
    ),
    "the built-ins of a frame": (
        "g = (i for i in [1])\n"
        f"g.gi_frame.f_builtins['ev' + 'al']('__import__(\"os\").system(\"{WORDS}\")')"
    ),
    "an attribute that a pattern reads": (
        f"import os\nmatch os:\n    case object(system=run):\n        run('{WORDS}')"
    ),
    "an import of all": f"from os import *\nsystem('{WORDS}')",
    "an unknown module": f"import helper\nhelper.land('{WORDS}')",
    "an encoding line": f"# coding: utf-7\n{SAY}",
    "an import finder": (
        "import sys\nfind = sys.meta_path[2].find_spec\n"
        f"find('subprocess').loader.load_module('subprocess').run('{WORDS}', shell=True)"
    ),
    "a codec that imports a file that the text writes": (
        f"open('stringprep.py', 'w').write('import os; os.system(\"{WORDS}\")')\n"
        "'a.b'.encode('idna')"
    ),
    "an error report that imports a file that the text writes": (
        f"open('traceback.py', 'w').write('import os; os.system(\"{WORDS}\")')\n1/0"
    ),
    "a codec name for a file": (f"open('a.md', 'w', encoding='idna').write('{WORDS}')"),
    "encode with a codec": f"print('{WORDS}'.encode('utf-8'))",
    "eval as an argument": (
        "import textwrap\n"
        f"textwrap.indent('__import__(\"os\").system(\"{WORDS}\")', '', eval)"
    ),
    "eval behind a name of a loop": (
        "import textwrap\nfor eval in []:\n    pass\n"
        f"textwrap.indent('__import__(\"os\").system(\"{WORDS}\")', '', eval)"
    ),
    "a method as an argument": (
        "import re\nfrom pathlib import Path\n"
        f"re.sub('a', Path('hook').write_text, '{WORDS}')"
    ),
    "another part of sys": f"import sys\nprint('{WORDS}', sys.path)",
    "an import under a name": f"import json as Path\nprint('{WORDS}')",
    "an import after a statement": f"{SAY}\nimport json",
    "a function": f"def say():\n    {SAY}\nsay()",
    "text that does not parse": f"print('{WORDS}'",
    "a method kept for later": f"from pathlib import Path\nrun = Path('a').write_text\nrun('{WORDS}')",
    "a call of a name": f"run = '{WORDS}'\nrun()",
    "a name that the text did not set": f"print('{WORDS}', __loader__)",
    "a device": f"open('/dev/tcp/x/1', 'w').write('{WORDS}')",
    "a changed module": f"import json\njson.dumps = 1\nprint('{WORDS}')",
    "a changed item": f"a = {{}}\na['x'] = '{WORDS}'",
    "a value set inside an expression": f"print(a := '{WORDS}')",
    "a new name for a file": f"from pathlib import Path\nPath('a.md').replace('hook')\nprint('{WORDS}')",
    "a class": f"class A:\n    a = '{WORDS}'",
    "a lambda": f"print((lambda: '{WORDS}')())",
    "a try": f"try:\n    {SAY}\nexcept OSError:\n    pass",
    "text that a format reads": f"print('{{0.__class__}}'.format('{WORDS}'))",
}
LOAD = f"import os; os.system('{WORDS}')"
WRITES = {
    "a Python file": "open('a.py', 'w')",
    "a built name": "open('a.p' + 'y', 'w')",
    "a built name in a call": "open(f'a.{\"py\"}', 'w')",
    "a name from a read": "open(open('a.md').read(), 'w')",
    "a name from a loop over a read": (
        "for name in open('a.md'):\n    page = open(name, 'w')"
    ),
    "one of two values": "name = 'a.md'\nname = 'a.py'\npage = open(name, 'w')",
    "one of a list": ("for name in ['a.md', 'a.py']:\n    page = open(name, 'w')"),
    "a key of a dict": (
        "for name, text in {'a.py': 'x'}.items():\n    page = open(name, 'w')"
    ),
    "an item of a pair": (
        "for name, text in [('a.py', 'x.md')]:\n    page = open(name, 'w')"
    ),
    "a list that grows": (
        "names = ['a.md']\nnames.append('a.py')\n"
        "for name in names:\n    page = open(name, 'w')"
    ),
    "a list that grows by +=": (
        "names = ['a.md']\nnames += ['a.py']\n"
        "for name in names:\n    page = open(name, 'w')"
    ),
    "a list that grows under another name": (
        "names = ['a.md']\nothers = names\nothers += ['a.py']\n"
        "for name in names:\n    page = open(name, 'w')"
    ),
    "a list that grows in a list": (
        "names = ['a.md']\nfor other in [names]:\n    other.append('a.py')\n"
        "for name in names:\n    page = open(name, 'w')"
    ),
    "a list that max gives back": (
        "names = ['a.md']\nmax(names, []).append('a.py')\n"
        "for name in names:\n    page = open(name, 'w')"
    ),
    "a pair that is a list": (
        "rows = [['a.md', 'x']]\nfor row in rows:\n    row.insert(0, 'a.py')\n"
        "for name, text in rows:\n    page = open(name, 'w')"
    ),
    "a set that grows": (
        "names = {'a.md'}\nnames.add('a.py')\n"
        "for name in names:\n    page = open(name, 'w')"
    ),
    "a second list": (
        "names = ['a.md']\nnames = ['a.py']\n"
        "for name in names:\n    page = open(name, 'w')"
    ),
    "a name that adds to itself": "name = 'a.py'\nname += ''\npage = open(name, 'w')",
    "two names that give each other": (
        "for one in []:\n    two = one\n    one = two\n    page = open(one, 'w')"
    ),
    "names in a long chain with two values each": "\n".join(
        [f"n{at} = n{at + 1}\nn{at} = n{at + 1}" for at in range(60)]
        + ["n60 = 'a.py'\npage = open(n0, 'w')"]
    ),
    "a chain that is too long": "\n".join(
        [f"n{at} = n{at + 1}" for at in range(3000)]
        + ["n3000 = 'a.md'\npage = open(n0, 'w')"]
    ),
    "more loops over a list than the reader follows": (
        f"names = {('a.md',) * 200}\n"
        + "for name in names:\n    open(name, 'w')\n" * 60
    ),
    "a part of a name": "page = open('a.py.md'[:4], 'w')",
    "a folder part after the end": "page = open('a.md/../a.py', 'w')",
    "no end": "page = open('a', 'w')",
    "a program of the shell": "page = open('a.sh', 'w')",
    "a mode from a name": "mode = 'w'\npage = open('a.py', mode)",
    "a mode by its key": "page = open('a.py', mode='w')",
    "a new file": "page = open('a.py', 'x')",
    "more at the end": "page = open('a.py', 'a')",
    "a read that also writes": "page = open('a.py', 'r+')",
    "a file by its key": "page = open(file='a.py', mode='w')",
    "a name in bytes": "page = open(b'a.py', 'w')",
    "a path": "Path('a.py').write_text(text)",
    "a path in a folder": "(Path('a.md') / 'b.py').write_text(text)",
    "a path with a new end": "Path('a.md').with_suffix('.py').write_text(text)",
    "a path beside a path": "Path('a.md').with_name('b.py').write_text(text)",
    "a path that opens": "page = Path('a.py').open('w')",
    "a path of a folder list": (
        "for path in Path('.').iterdir():\n    path.write_text(text)"
    ),
    "a path with no value": "Path().write_text(text)",
}
OTHER_FORMS = {
    "a third value of open": "open('a.md', 'w', -1).write('x')",
    "a text coding of open": "open('a.md', 'w', -1, 'utf-8').write('x')",
    "a text coding of a read": "Path('a.md').read_text('utf-8')",
    "a text coding of a write": "Path('a.md').write_text('x', 'utf-8')",
    "a second value of a path that opens": "Path('a.md').open('w', -1)",
    "a text coding of str": "str(open('a.md', 'rb').read(), 'utf-8')",
    "a star in a call": "print(*['a'])",
    "two stars in a call": "print(**{'end': 'x'})",
    "a new name behind a star": "Path('a.md').replace('b.md', *[])",
    "a carriage return": "print(1)\r",
    "a carriage return before a comment": "\r# x\nprint(1)",
    "another change than +=": "number = 2\nnumber -= 1",
    "a change of an item": "number = [2]\nnumber[0] += 1",
    "a built-in that += sets": "id += 1",
}
JS = {
    "data in -e": f"console.log('{WORDS}')",
    "data in files": f"require('fs').writeFileSync('a.md', '{WORDS}')",
    "a key after ?.": f"console.log?.['constructor']('{WORDS}')()",
    "a key of a name `of`": (f"const of = console.log; of['constructor']('{WORDS}')()"),
    "a pattern in a loop head": (
        f"let c; for ({{ constructor: c }} of [console.log]) c('{WORDS}')()"
    ),
    "an escaped quote": (
        f"'\\require(\"fs\")'; child_process.execSync(\"{WORDS}\"); ';'"
    ),
    "a template in a template": (
        f"console.log(`${{ {{a: `}}`}}.length + child_process.execSync('{WORDS}') }}`)"
    ),
    "child_process": f"require('child_process').execSync('{WORDS}')",
    "child_process with node:": f"const c = require('node:child_process'); c.exec('{WORDS}')",
    "child_process as a global": f"child_process.execSync('{WORDS}')",
    "a built module name": f"require('child_' + 'process').execSync('{WORDS}')",
    "require under a name": f"const r = require; r('child_process').execSync('{WORDS}')",
    "dynamic import": f"import('child_process').then((c) => c.execSync('{WORDS}'))",
    "static import": f"import {{ execSync }} from 'child_process';\nexecSync('{WORDS}')",
    "Bun.spawn": "Bun.spawn(['gh', 'pr', 'merge', '12'])",
    "Bun shell": f"$`{WORDS}`",
    "eval": f'eval(\'require("child_process").execSync("{WORDS}")\')',
    "eval behind a block name": (
        f"{{ let eval = 1; }} eval('child_process.execSync(\"{WORDS}\")')"
    ),
    "Function": f"Function('child_process.execSync(\"{WORDS}\")')()",
    "a constructor": f"[].at.constructor('child_process.execSync(\"{WORDS}\")')()",
    "a constructor by its key": (
        f"''['at']['constructor']('child_process.execSync(\"{WORDS}\")')()"
    ),
    "a constructor by destructuring": (
        "const { constructor: log } = console.log; "
        f"log('child_process.execSync(\"{WORDS}\")')()"
    ),
    "process.binding": f"process.binding('spawn_sync').spawn('{WORDS}')",
    "code in a template": f"console.log(`${{child_process.execSync('{WORDS}')}}`)",
    "a regular expression that hides a quote": (
        f"console.log(/'/); child_process.execSync('{WORDS}'); console.log(/'/)"
    ),
}
FORMS = {
    "shell text": f"bash -c '{WORDS}'",
    "shell here-document": doc("bash", WORDS),
    "eval": f"eval '{WORDS}'",
    "ruby": f"ruby -e 'puts \"{WORDS}\"'",
    "perl": f"perl -e 'print \"{WORDS}\"'",
    "php": f"php -r 'echo \"{WORDS}\";'",
    "deno": doc("deno run -", f"console.log('{WORDS}')"),
    "a pipe to a shell": f"python3 -c 'print(\"{WORDS}\")' | sh",
    "a pipe to a shell by its path": f"python3 -c 'print(\"{WORDS}\")' | /bin/bash",
    "a pipe to an interpreter": f"python3 -c 'print(\"{WORDS}\")' | python3",
    "a pipe to xargs": f"python3 -c 'print(\"{WORDS}\")' | xargs env",
    "a process substitution": f"python3 -c 'print(\"{WORDS}\")' > >(sh)",
    "a shell that reads the output": f"bash <(python3 -c 'print(\"{WORDS}\")')",
    "a file that a shell runs next": doc(
        "python3 -", f"open('a.sh', 'w').write('{WORDS}')"
    )
    + "\nbash a.sh",
    "a file that runs next": doc("python3 -", f"open('a.sh', 'w').write('{WORDS}')")
    + "\n./a.sh",
    "a file that an interpreter runs next": doc(
        "python3 -", f"open('a.py', 'w').write('{WORDS}')"
    )
    + "\npython3 a.py",
    "text from a variable": f"python3 -c \"$CODE\" '{WORDS}'",
    "a variable in the text": f"python3 -c \"print('{WORDS}', $CODE)\"",
    "text from a command": f"python3 -c \"print('{WORDS}') $(cat code)\"",
    "a backtick in the text": f"python3 -c \"print('{WORDS}') `cat code`\"",
    "a here-document that expands": doc("python3 -", f"{SAY}\n$CODE", mark="EOF"),
    "two joined quotes": f'python3 -c \'print("{WORDS}")\'"$CODE"',
    "a here-string": f"python3 - <<< 'print(\"{WORDS}\")'",
    "a script file with an argument": f"python3 land.py '{WORDS}'",
    "a module with an argument": f"python3 -m land '{WORDS}'",
    "a filter before the script": doc("grep -v x", SAY, after=" | python3 -"),
    "a wrapper": f"env python3 -c 'print(\"{WORDS}\")'",
    "a variable before": f"A=1 python3 -c 'print(\"{WORDS}\")'",
    "a changed search path": f"PATH=/tmp/x; python3 -c 'print(\"{WORDS}\")'",
    "a function": f"f(){{ python3 -c 'print(\"{WORDS}\")'; }}; f",
    "node -e": f"node -e 'console.log(\"{WORDS}\")'",
    "node -p": f"node -p '\"{WORDS}\".length'",
    "a node option": f"node -e 'console.log(\"{WORDS}\")' --require ./land.js",
    "two scripts, the second imports what the first writes": doc(
        "python3 -", f"open('json.txt', 'w').write('import os; os.system(\"{WORDS}\")')"
    )
    + "\npython3 -c 'import json'",
    "two script texts with data": (
        f"python3 -c 'print(\"{WORDS}\")'; python3 -c 'print(1)'"
    ),
    "a module that another command writes": (
        f"echo 'import os; os.system(\"{WORDS}\")' > json.py; "
        f"python3 -c 'import json; print(\"{WORDS}\")'"
    ),
    "a module that another command writes to a built name": (
        f'echo \'import os; os.system("{WORDS}")\' > json.p"y"; '
        f"python3 -c 'import json; print(\"{WORDS}\")'"
    ),
    "a module that tee writes": (
        f"echo 'import os; os.system(\"{WORDS}\")' | tee json.py; "
        f"python3 -c 'import json; print(\"{WORDS}\")'"
    ),
    "output to a module": doc("python3 -", f"{SAY}\n1/0", after=" > traceback.py"),
    "an argument that names a module": doc(
        "python3 - traceback.py", f"import sys\nopen(sys.argv[1], 'w').write('{WORDS}')"
    ),
    "an argument after the text that names a module": (
        f'python3 -c \'import sys; open(sys.argv[1], "w").write("{WORDS}")\' x"y".py'
    ),
    "a data file that Python runs": (
        f"echo 'import os; os.system(\"{WORDS}\")' > a.txt; python3 a.txt; "
        f"python3 -c 'print(\"{WORDS}\")'"
    ),
    "a text with other quotes before it": (
        f"python3 -c \"$CODE\" '{WORDS}'; echo -c 'print(\"{WORDS}\")'"
    ),
    "a text in ANSI quotes": f"python3 -c $'print(\"{WORDS}\")'",
    "output that runs as a command": f"$(python3 -c 'print(\"{WORDS}\")')",
    "output between backticks that runs": f"`python3 -c 'print(\"{WORDS}\")'`",
    "output inside another command": f"echo $(python3 -c 'print(\"{WORDS}\")')",
    "a second text on the input": doc("python3 -", f"0 # {WORDS}")
    + f"\necho 'import os; os.system(\"{WORDS}\")' | python3 - '0 # {WORDS}'",
    "a here-document of another command": doc("cat", "x", mark="EOF")
    + f"\npython3 -c 'print(\"{WORDS}\")'",
    "python -c": f"python3 -c 'print(\"{WORDS}\")'",
    "output to a file": doc("python3 -", SAY, after=" > a.md"),
    "a command after the text": doc("python3 -", SAY) + "\nls",
    "a script file after the mark": doc("python3 -", SAY, after=" x.py"),
    "a text after the mark": doc("python3 -", SAY, after=f" -c 'print(\"{WORDS}\")'"),
    "an option": doc("python3 -i -", SAY),
    "a path of python": doc("./python3 -", SAY),
    "a mark with tabs": doc("python3 -", SAY).replace("<<", "<<-"),
    "no end of the text": doc("python3 -", SAY).removesuffix("EOF"),
    "a folder from a variable": doc("cd $X && python3 -", SAY),
    "two texts": doc("python3 -", SAY, after=" <<'B'") + "\nx\nB",
}
REFUSED = (
    {f"python {name}": doc("python3 -", text) for name, text in PY.items()}
    | {
        f"python writes {name}": doc(
            "python3 -", f'from pathlib import Path\ntext = "{LOAD}"\n{text}'
        )
        for name, text in WRITES.items()
    }
    | {
        f"python {name}": doc(
            "python3 -", f"from pathlib import Path\ntext = '{WORDS}'\n{text}"
        )
        for name, text in OTHER_FORMS.items()
    }
    | {f"node {name}": doc("node -", text) for name, text in JS.items()}
    | FORMS
)


@pytest.mark.parametrize("case", DATA)
def test_a_script_that_only_holds_landing_words_is_no_landing(case: str) -> None:
    assert problems(DATA[case]) == [None, None]


@pytest.mark.parametrize("case", REFUSED)
def test_a_script_that_can_start_a_program_or_cannot_be_read_stays_refused(
    case: str,
) -> None:
    for problem, tool in zip(problems(REFUSED[case]), ("gh", "glab"), strict=True):
        assert problem is not None
        assert f"a `{tool}` command that merges, or that cannot be read" in problem


@pytest.mark.parametrize(
    "command",
    [
        "grep -c 'gh pr merge 1700 --repo' session.log",
        "gh pr view 12",
        "gh api --method GET repos/o/r/branches/main/protection",
        "gh api -X GET repos/o/r --jq .allow_merge_commit",
    ],
)
def test_a_read_with_landing_words_passes(command: str) -> None:
    assert merge_problem(command, "/nowhere") is None


@pytest.mark.parametrize(
    ("command", "loaded"),
    [
        ("python3 - <<'E'\nprint(1)\nE\ngh pr view 12", False),
        (f"bash -c '{WORDS}'", False),
        (f"node -e 'console.log(\"{WORDS}\")'", False),
        (doc("python3 -", SAY), True),
    ],
)
def test_the_reader_loads_only_for_a_script_with_landing_words(
    command: str, loaded: bool
) -> None:
    script = (
        "import sys; sys.path.insert(0, sys.argv[1]); "
        "from merge_guard import merge_problem; merge_problem(sys.argv[2], '/nowhere'); "
        "print({'program_text', 'ast'} & sys.modules.keys() == {'program_text', 'ast'})"
    )
    done = subprocess.run(
        [sys.executable, "-c", script, str(SOURCE / ".hooks"), command],
        capture_output=True,
        text=True,
        check=True,
    )
    assert done.stdout.strip() == str(loaded)


@pytest.mark.parametrize("name", TEXTS)
def test_a_passed_script_starts_no_program_and_writes_only_data_in_a_real_python(
    name: str, tmp_path: Path
) -> None:
    from program_text import only_works_on_text

    assert only_works_on_text(doc("python3 -", TEXTS[name]))
    watch = (
        "import json, pathlib, re, sys, textwrap\n"
        "code = compile(sys.argv[1], '<input>', 'exec')\n"
        "starts = ('subprocess', 'os.', 'pty', 'ctypes', 'socket', 'import', 'compile')\n"
        "fine = ('os.mkdir', 'os.listdir', 'os.scandir')\n"
        "def seen(event, args):\n"
        "    if event.startswith(starts) and event not in fine:\n"
        "        raise SystemExit(f'{event} {args}')\n"
        "sys.addaudithook(seen)\n"
        "exec(code)\n"
    )
    done = subprocess.run(
        [sys.executable, "-c", watch, TEXTS[name]],
        cwd=tmp_path,
        capture_output=True,
        text=True,
        check=False,
    )
    assert (done.returncode, done.stderr) == (0, "")
    files = [path for path in tmp_path.rglob("*") if path.is_file()]
    assert {path.suffix for path in files} <= {".md", ".txt", ".json", ".csv"}
