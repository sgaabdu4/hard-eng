"""Compare RULE_VARIANTS records with the pinned hook and Semgrep implementations."""

import argparse
import ast
from collections import Counter, defaultdict
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

import yaml


PERFORMANCE = {
    'regex-built-in-function': 'regex-in-function',
    'bool-array': 'bool-array',
    'in-process-cache': 'in-process-cache',
    'serial-bounded-helper': 'serial-helper',
    'sequential-awaits': 'sequential-awaits',
    'set-built-in-loop': 'set-in-loop',
    'url-parse-in-loop': 'url-parse-in-loop',
    'json-column': 'json-column',
}
JS = {key + '-javascript': row for key, row in PERFORMANCE.items()}
JS.update({
    'whole-row-sql': 'whole-rows',
    'whole-row-query-javascript': 'whole-rows',
    'next-frame-call-javascript': 'next-frame',
    'serial-bounded-helper-javascript-options': 'serial-helper',
    'url-parse-in-loop-javascript-destructuring': 'url-parse-in-loop',
})
PYTHON = {key + '-python': row for key, row in PERFORMANCE.items()}
PYTHON.update({'whole-row-sql-python': 'whole-rows', 'whole-entity-load-python': 'whole-rows'})


def performance(semgrep, configs, aliases, paths):
    config = Path('rules.json').resolve()
    selected = [rule for rule in configs if rule['id'] in aliases]
    if {rule['id'] for rule in selected} != set(aliases):
        raise ValueError('missing performance rules')
    config.write_text(json.dumps({'rules': selected}))
    hits = defaultdict(list)
    for start in range(0, len(paths), 3500):
        group = paths[start:start + 3500]
        output = subprocess.check_output([
            semgrep, 'scan', '--metrics=off', '--disable-version-check',
            '--no-rewrite-rule-ids', '--timeout', '0', '-j', '4',
            '--quiet', '--json', '--config', config, *group,
        ])
        report = json.loads(output)
        if report['version'] != '1.187.0' or set(report['paths']['scanned']) != set(group):
            raise ValueError('unexpected reference version or file set')
        if report['errors']:
            raise ValueError(report['errors'])
        for hit in report['results']:
            row = 'hot-path-' + aliases[hit['check_id']]
            hits[row, hit['path']].append(hit['start']['line'])
    return hits


def hook(row, path, text):
    import ai_retries
    import comments
    import e2e_writes
    import pbt_guards
    import python_dead_code_ast
    import real_clock
    import silent_drops
    import ui_atomic
    import ui_audit_rules
    import ui_drag
    import ui_loading
    import ui_rules
    import ui_whole

    texts = {path: text}
    lines = list(enumerate(text.splitlines(), 1))
    ui = ['ui/*']
    library = ['ui/lib/*']
    if row == 'ai-sdk-retries':
        hits = ai_retries.ai_retry_hits(texts, [path])
    elif row == 'silent-drops':
        hits = silent_drops.silent_drop_hits(texts, [path])
    elif row == 'e2e-writes-through-ui':
        hits = e2e_writes.e2e_write_hits(texts, [path])
    elif row == 'pbt-guards':
        hits = pbt_guards.pbt_file_hits(path, text, root=Path('.'), texts=texts)
    elif row == 'python-dead-code-ast':
        hits = python_dead_code_ast._collect_candidates({path: ast.parse(text)}, set())[3]
    elif row in ('fixed-waits-tests', 'positional-selectors', 'real-clock-tests'):
        name = {
            'fixed-waits-tests': real_clock.FIXED_WAIT_HEADER,
            'positional-selectors': real_clock.POSITIONAL_SELECTOR_HEADER,
            'real-clock-tests': real_clock.REAL_CLOCK_HEADER,
        }[row]
        hits = dict(real_clock.real_clock_kinds(texts, [path])).get(name, [])
    elif row in ('ui-transition-all', 'ui-colour-literal', 'ui-duplicate-react-key'):
        offered = [(i, s) for i, s in lines if comments.ui_candidate(path, s)]
        if row == 'ui-duplicate-react-key':
            hits = ui_audit_rules.duplicate_sibling_keys(path, text, {i for i, _ in offered})
        else:
            hits = [h for h in ui_rules.line_findings(path, offered)
                    if ('a transition on' in h) == (row == 'ui-transition-all')]
    elif row == 'ui-drag-source':
        marks = [(i, s) for i, s in lines if any(m in s for m in comments.DRAG_MARKS)]
        hits = ui_drag.drag_findings(Path('.'), {path: marks}) if marks else []
    elif row == 'ui-loading-states':
        hits = ui_loading.loading_findings(texts, [path], ui)
    elif row == 'ui-screen-styling':
        hits = ui_atomic.screen_style_findings(texts, [path], library, set(), set())
    elif row in ('ui-typed-values', 'ui-base-elements-in-library'):
        raw = ui_whole.file_findings(path, text, library, ui_whole.defined_colours(texts),
                                     ui_whole.token_values(texts, ui), set())
        hits = [h for h in raw if ('a base element' in h) == (row == 'ui-base-elements-in-library')]
    elif row == 'ui-disclosure-part':
        return [i for i, _ in ui_atomic.disclosure_hits(text)]
    elif row == 'ui-atomic-layers':
        for layer, name in [('molecules', 'Card'), ('organisms', 'Panel'), ('templates', 'Page')]:
            texts[f'ui/lib/{layer}/{name}.tsx'] = f'export function {name}(){{}}'
        numbers = []
        for hit in ui_atomic.layer_import_findings(texts, library, {}):
            dest = re.match(r'.+? \(.+?\) imports (.+?) \(', hit)[1]
            index = next(m.start(2) for m in ui_atomic.JS_IMPORT_FROM.finditer(text)
                         if ui_atomic._resolve_relative(path, m[2], set(texts)) == dest)
            numbers.append(1 + text.count('\n', 0, index))
        return numbers
    else:
        raise ValueError(row)
    return [int(re.match(r'[^:]+:(\d+)', hit)[1]) for hit in hits]


def verdict(row, kind, text, actual, reference):
    if row == 'pbt-guards' and kind == 'optional call' and 'check?.(prop, {numRuns:' in text and not reference:
        return 'optional assertion through a renamed import'
    if row == 'hot-path-in-process-cache' and kind in {'if', 'switch', 'try'} and not reference and '    from functools import *' in text and '@lru_cache(' in text:
        return 'conditional wildcard import at module scope'
    if (row in {'ai-sdk-retries', 'hot-path-in-process-cache', 'hot-path-json-column', 'hot-path-regex-in-function',
                'hot-path-serial-helper', 'hot-path-url-parse-in-loop', 'hot-path-whole-rows'}
            and kind == 'function' and not actual and reference
            and re.search(r'(?m)^async def nested\(\):\n    (?:from|import) \S+[^\n]*\n\S', text)):
        return 'function-local import used outside its scope'
    if row.startswith('hot-path-'):
        return None
    if Counter(reference) - Counter(actual):
        if (row in {'ai-sdk-retries', 'e2e-writes-through-ui'}
                and kind in {'page.', 'window.', 'this.', 'globalThis.'}
                and re.search(re.escape(kind) + r'(?:c|d|client|retry|require)\b', text)):
            return 'qualified binding'
        return None
    if row == 'positional-selectors' and '.getByRole' in text and '.nth(' in text:
        return 'locator index'
    if row == 'ui-duplicate-react-key' and kind in {'parentheses', 'cast', 'satisfies'}:
        return 'key spelling'
    grouped = {
        'ai-sdk-retries', 'e2e-writes-through-ui', 'fixed-waits-tests', 'pbt-guards',
        'positional-selectors', 'silent-drops', 'ui-base-elements-in-library',
        'ui-screen-styling', 'ui-typed-values',
    }
    if row in grouped and kind in {'parentheses', 'cast', 'satisfies', 'type argument', 'declaration type'}:
        return 'grouping or erased type'
    if (row in {'ai-sdk-retries', 'e2e-writes-through-ui', 'silent-drops'}
            and kind in {'optional call', 'optional member'}):
        return 'optional call'
    if row == 'ui-typed-values' and kind == 'template':
        return 'static string'
    if row == 'fixed-waits-tests' and kind in {'block arrow', 'expression arrow'}:
        return 'arrow return'
    return None


def sweep(args, reference):
    sys.path.insert(0, str(reference / '.hooks'))
    configs = yaml.safe_load((reference / '.agents/skills/he/semgrep/performance.yaml').read_text())['rules']
    records = [json.loads(line) for line in args.input]
    if not records:
        raise ValueError('no variants')
    paths = []
    for i, (row, filename, _, source, _) in enumerate(records):
        path = Path(filename).with_name(f'v{i}_' + Path(filename).name)
        if path.is_absolute() or '..' in path.parts:
            raise ValueError('expected a repository-relative example path')
        path.parent.mkdir(exist_ok=True, parents=True)
        path.write_text(source)
        paths.append(str(path))
    sem = {}
    for python, aliases in [(True, PYTHON), (False, JS)]:
        selected = [p for p, (row, *_) in zip(paths, records)
                    if row.startswith('hot-path-') and p.endswith('.py') == python]
        sem.update(performance(args.semgrep, configs, aliases, selected))
    diffs = Counter()
    accepted = Counter()
    expected_runs = defaultdict(list)
    counts = Counter()
    for path, record in zip(paths, records):
        row, filename, kind, text, actual = record
        expected = sem.get((row, path), []) if row.startswith('hot-path-') else hook(row, path, text)
        counts[row] += 1
        want = sorted(expected)
        if want != sorted(actual):
            reason = verdict(row, kind, text, actual, expected)
            print(json.dumps([*record, expected, reason]), file=args.differences)
            if reason:
                accepted[row, reason] += 1
                want = sorted(actual)
            else:
                diffs[row] += 1
        runs = expected_runs[f'{row} {filename}']
        if runs and runs[-1][1] == want:
            runs[-1][0] += 1
        else:
            runs.append([1, want])
        print(json.dumps([*record[:4], sorted(expected)]), file=args.reference)
    for row in sorted(counts):
        print(row, counts[row], diffs[row])
    for (row, reason), count in sorted(accepted.items()):
        print('review', row, reason, count)
    print('comparisons', counts.total(), 'to review', accepted.total(), 'unclassified', diffs.total())
    if args.snapshot and not diffs:
        # The gate consumes each group in order using Vec::pop.
        with args.snapshot.open('w') as output:
            print('{', file=output)
            print(',\n'.join(f'  {json.dumps(key)}: {json.dumps(runs[::-1], separators=(",", ":"))}'
                             for key, runs in sorted(expected_runs.items())), file=output)
            print('}', file=output)
    return int(bool(diffs))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('input', type=argparse.FileType('r'))
    parser.add_argument('reference', type=argparse.FileType('w'))
    parser.add_argument('differences', type=argparse.FileType('w'))
    parser.add_argument('--semgrep', default='semgrep')
    parser.add_argument('--snapshot', type=Path)
    args = parser.parse_args()
    if args.snapshot:
        args.snapshot = args.snapshot.resolve()
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        pinned = root / 'pinned'
        pinned.mkdir()
        archive = subprocess.check_output(['git', 'archive', '17f491410', '.hooks',
                                           '.agents/skills/he/semgrep/performance.yaml'])
        subprocess.run(['tar', '-xf', '-', '-C', pinned], input=archive, check=True)
        os.chdir(root)
        sys.exit(sweep(args, pinned))
