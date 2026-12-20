"""Compare RULE_VARIANTS records with the pinned hook and Semgrep implementations."""

import argparse
import ast
from collections import Counter, defaultdict
import hashlib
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


SWIFT = {key + '-swift': row for key, row in PERFORMANCE.items()}
SWIFT.update({'whole-row-sql-swift': 'whole-rows', 'whole-row-query-swift': 'whole-rows'})
RUST = {key + '-rust': row for key, row in PERFORMANCE.items()
        if row in {'regex-in-function', 'set-in-loop', 'url-parse-in-loop', 'json-column'}}
RUST['whole-row-sql-rust'] = 'whole-rows'


DART = {key + '-dart': row for key, row in PERFORMANCE.items()}
DART.update({'whole-row-sql-dart': 'whole-rows', 'whole-row-query-dart': 'whole-rows',
             'next-frame-call-dart': 'next-frame'})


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
        for error in report['errors']:
            kind = error['type']
            if kind != 'Syntax error' and not (isinstance(kind, list) and kind[0] == 'PartialParsing'):
                raise ValueError(error)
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
    if path.endswith('.dart') and row in ('fixed-waits-tests', 'real-clock-tests', 'positional-selectors'):
        if not (real_clock.is_test_path(Path(path)) or real_clock.is_e2e_test(path)):
            return []
        func = {'fixed-waits-tests': real_clock.wait_hits,
                'real-clock-tests': lambda p, s: real_clock.clock_hits(p, s, lambda: {}),
                'positional-selectors': real_clock.positional_selector_hits}[row]
        hits = func(path, text)
    elif row == 'rust-switch-off-guards':
        import rust_switch_offs
        Path(path).parent.mkdir(parents=True, exist_ok=True)
        Path(path).write_text(text)
        hits = rust_switch_offs.rust_cfg_attr_hits(Path('.'), path, lines, 'has')
    elif row == 'workflow-secret-upload':
        import ci_secret_upload
        hits = ci_secret_upload.secret_upload_hits(path, text)
    elif row == 'workflow-cache-warnings':
        import ci_cache
        messages = ci_cache.browser_cache_messages(path, text)
        if not messages:
            return []
        # The hook identifies the job by name. Locate its key in the same document.
        jobs = next(v for k, v in yaml.compose(text).value if k.value == 'jobs')
        starts = {k.value: k.start_mark.line + 1 for k, _ in jobs.value}
        return [starts[re.search(r' job (\S+) caches ', msg)[1]] for msg in messages]
    elif row == 'ui-screen-styling' and path.endswith(('.swift', '.dart')):
        hits = ui_atomic.native_screen_style_findings(texts, [path], [])
    elif row == 'ui-typed-values' and path.endswith('.swift'):
        hits = ui_whole.native_findings(path, ui_whole.code_lines(text))
    elif row == 'ui-loading-states' and path.endswith('.arb'):
        hits = ui_loading.arb_findings(path, text)
    elif row == 'ai-sdk-retries':
        hits = ai_retries.ai_retry_hits(texts, [path])
    elif row == 'silent-drops':
        hits = silent_drops.silent_drop_hits(texts, [path])
    elif row == 'e2e-writes-through-ui':
        hits = e2e_writes.e2e_write_hits(texts, [path])
    elif row == 'pbt-guards':
        hits = pbt_guards.pbt_file_hits(path, text, root=Path('.'), texts=texts)
    elif row == 'python-dead-code-ast':
        if not path.endswith('.py'):
            return []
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
        Path(path).parent.mkdir(parents=True, exist_ok=True)
        Path(path).write_text(text)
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



def site_key(item):
    row, filename, dimension, site, _, actual, partial, expected = item
    suffix = Path(filename).suffix[1:]
    if suffix in ('js', 'jsx', 'ts', 'tsx', 'mjs', 'cjs'):
        suffix = 'web'
    elif suffix in ('cts', 'mts'):
        suffix = 'ts-module'
    elif suffix == 'pyi':
        suffix = 'py'
    side = 'both' if actual and expected else 'engine' if actual else 'reference'
    return row, suffix, dimension, site, side, 'partial' if partial else 'whole'


def site_digest(items):
    # Include the entire edited source and both ordered lists, including duplicates.
    return hashlib.sha256(json.dumps(items, separators=(',', ':')).encode()).hexdigest()


def verdicts(differences):
    groups = defaultdict(list)
    for item in differences:
        groups[site_key(item)].append(item)
    reviewed = {}
    for line in Path(__file__).with_name('data').joinpath('rule_differences.tsv').read_text().splitlines()[1:]:
        *key, count, digest, reason = line.split('\t')
        if len(key) != 6 or not reason.strip() or tuple(key) in reviewed:
            raise ValueError(line)
        reviewed[tuple(key)] = (int(count), digest, reason)
    for key, items in sorted(groups.items()):
        checked = reviewed.get(key)
        reason = checked[2] if checked and checked[:2] == (len(items), site_digest(items)) else None
        for item in items:
            yield item, reason


def sweep(args, reference):
    sys.path.insert(0, str(reference / '.hooks'))
    configs = yaml.safe_load((reference / '.agents/skills/he/semgrep/performance.yaml').read_text())['rules']
    raw = list(args.input)
    records = [json.loads(line) for line in raw]
    if not records:
        raise ValueError('no variants')
    paths = []
    for i, (row, filename, *rest) in enumerate(records):
        path = Path(filename)
        if path.is_absolute() or '..' in path.parts:
            raise ValueError('expected a repository-relative example path')
        if row.startswith('hot-path-'):
            path = path.with_name(f'v{i}_' + path.name)
            path.parent.mkdir(exist_ok=True, parents=True)
            path.write_text(rest[2])
        paths.append(str(path))
    sem = {}
    for ends, aliases in [(('.js', '.jsx', '.ts', '.tsx', '.mts', '.cts', '.cjs', '.mjs'), JS),
                          (('.py', '.pyi'), PYTHON), (('.dart',), DART),
                          (('.rs',), RUST), (('.swift',), SWIFT)]:
        selected = [p for p, (row, *_) in zip(paths, records)
                    if row.startswith('hot-path-') and p.endswith(ends)]
        if selected:
            sem.update(performance(args.semgrep, configs, aliases, selected))
    hashes = defaultdict(hashlib.sha256)
    differences = []
    for path, record, line in zip(paths, records, raw, strict=True):
        row, name, dimension, site, text, actual, partial = record
        if row.startswith('hot-path-'):
            expected = sem.get((row, path), [])
        else:
            try:
                expected = hook(row, name, text)
            except (SyntaxError, yaml.YAMLError, ValueError, AttributeError) as error:
                if dimension != 'error' and not isinstance(error, SyntaxError):
                    raise
                expected = []
        expected = sorted(expected)
        print(json.dumps([*record[:5], expected]), file=args.reference)
        if actual != expected:
            differences.append([*record, expected])
        hashes[row + Path(name).suffix].update(line.encode())
    classes = Counter()
    for item, reason in verdicts(differences):
        print(json.dumps([*item, reason]), file=args.differences)
        classes[reason] += 1
    for reason, count in classes.most_common():
        print(reason, count)
    print('unclassified', classes[None])
    print('comparisons', len(records), 'exact', len(records) - len(differences), 'different', len(differences))
    if classes[None]:
        return 1
    if args.snapshot:
        args.snapshot.write_text(json.dumps({k: v.hexdigest() for k, v in hashes.items()}, sort_keys=True, indent=2) + '\n')
    return 0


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
