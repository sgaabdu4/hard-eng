"""Replay both stored outputs against the live sweep, without invoking the reference tools."""

from collections import Counter
import gzip
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / 'tests/data'
PIN = '17f491410ad328a3c7bd9417f4b59a7dc2f0033b'
HOOKS = '2cfce1b7896d11d6d7b3abb5cd72e3fc94c8b83fc1d685f5268952d46fd1b4fc'
CORE = '81584fd307d8bc16dd4e57a53772d6e7f783ff525c5b06db145ba2b080af56ee'
RULINGS = '4841c0ac95518534d5a10a4ae5656dd437e7cc9bdf6f785c6e2ceb90c8f960e2'


def digest(value):
    return hashlib.sha256(json.dumps(value, separators=(',', ':')).encode()).hexdigest()


def files_digest(root, files):
    result = hashlib.sha256()
    for path in sorted(files):
        result.update(str(path.relative_to(root)).encode() + b'\0' + path.read_bytes() + b'\0')
    return result.hexdigest()


def site_key(item):
    row, filename, dimension, site, _, actual, partial, expected = item
    suffix = Path(filename).suffix[1:]
    side = 'both' if actual and expected else 'engine' if actual else 'reference'
    return row, suffix, dimension, site, side, 'partial' if partial else 'whole'


def site_digest(items):
    return digest(items)


def compare(items, rows, rulings):
    counts = Counter(digest([item]) for item in items)
    judged = {}
    approved = []
    for row in rows:
        *key, count, sha, reason, status, ruling = row
        if len(key) != 6 or sha in judged or not reason.strip():
            raise ValueError('invalid difference row')
        if not counts[sha] or counts[sha] != int(count):
            raise ValueError(f'stale difference {sha}')
        if status == 'ruled' and ruling in (
            '2026-12-20 round 3', '2026-12-20 round 4', '2026-12-20 round 5',
            '2026-12-20 rules follow-ups',
        ):
            approved.append(row)
        elif status != 'proposed' or ruling != '-':
            raise ValueError('invalid ruling')
        judged[sha] = (key, reason if status == 'ruled' else None)
    if digest(sorted(approved)) != rulings:
        raise ValueError('ruling set changed without review')
    result = []
    for item in items:
        key, verdict = judged.get(digest([item]), (None, None))
        if key is not None and tuple(key) != site_key(item):
            raise ValueError('difference site changed')
        result.append(verdict)
    return result


def verdicts(items):
    rows = (DATA / 'rule_differences.tsv').read_text().splitlines()[1:]
    return zip(items, compare(items, [r.split('\t') for r in rows], RULINGS), strict=True)


def reference_digest():
    return files_digest(ROOT, [ROOT / 'tests/rule_reference.py', ROOT / 'tests/rule_tables.py'])


def engine_packages(lock, sources):
    """The packages that the engine is built from: those that its sources name, and all below them."""
    found = {}
    for block in lock.split('[[package]]\n')[1:]:
        name = re.search(r'^name = "(.+)"$', block, re.M)[1]
        version = re.search(r'^version = "(.+)"$', block, re.M)[1]
        below = re.search(r'^dependencies = \[\n(.*?)^\]', block, re.M | re.S)
        names = re.findall(r'^ "(.+)",$', below[1], re.M) if below else []
        found.setdefault(name, {})[version] = (block.strip(), names)
    [(_, own)] = found['hard-eng'].values()
    waiting = [name for name in own
               if re.search(rf'\b{name.split()[0].replace("-", "_")}\b', sources)]
    if not waiting:
        raise ValueError('no package of the engine in Cargo.lock')
    used = {}
    while waiting:
        name, *version = waiting.pop().split()
        for number in version[:1] or found[name]:
            if (name, number) not in used:
                block, below = found[name][number]
                used[name, number] = block
                waiting.extend(below)
    return [used[key] for key in sorted(used)]


def engine_sources():
    files = [ROOT / 'build.rs', ROOT / 'src/rules.rs', *(ROOT / 'src/rules').rglob('*.rs')]
    return ''.join(file.read_text() for file in files)


def metadata(records, outputs):
    files = [ROOT / name for name in ('build.rs', 'src/rules.rs',
                                     'tests/rule_variants.rs', 'tests/data/rule_matrix.tsv', 'src/rules/hook_tables.json',
                                     'tests/data/rule_sites.jsonl')]
    for directory, pattern in [('src/rules', '*.rs'), ('tests/rule_variants', '*.rs'), ('rules', '*.yml')]:
        files.extend((ROOT / directory).rglob(pattern))
    packages = engine_packages((ROOT / 'Cargo.lock').read_text(), engine_sources())
    return {
        'inputs': digest([r[:5] for r in records]),
        'engine': digest([files_digest(ROOT, files), packages]),
        'reference': reference_digest(),
        'semgrep': '1.187.0', 'core': CORE, 'pin': PIN, 'hooks': HOOKS,
        'outputs': digest(outputs), 'rows': len(records),
    }


def case_key(record):
    return json.dumps([record[0], record[1], record[4]], separators=(',', ':'))


def merge_base():
    def git(*args):
        return subprocess.check_output(['git', *args], cwd=ROOT)
    target = os.environ.get('BASE_SHA')
    message = 'set BASE_SHA to the comparison commit before HEAD'
    push = os.environ.get('GITHUB_EVENT_NAME') == 'push'
    if not target or (not push and target == '0' * 40):
        raise SystemExit(message)
    if target == '0' * 40:
        return None
    base = git('rev-parse', '--verify', '--end-of-options', target + '^{commit}').decode().strip()
    if not push:
        base = git('merge-base', base, 'HEAD').decode().strip()
    if base == git('rev-parse', 'HEAD').decode().strip():
        raise SystemExit(message)
    name = 'tests/data/rule_variants.json'
    if not git('ls-tree', base, '--', name):
        return None
    manifest = json.loads(git('show', f'{base}:{name}'))
    answers = json.loads(gzip.decompress(git('show', f'{base}:{name}.gz')))
    if manifest['outputs'] != digest(answers):
        raise ValueError('invalid base snapshot')
    return manifest, answers


def changes(base, records, expected):
    keys = [case_key(r) for r in records]
    old = {}
    previous = {}
    if base:
        manifest, outputs = base
        if all(manifest[k] == v for k, v in
               [('semgrep', '1.187.0'), ('core', CORE), ('pin', PIN), ('hooks', HOOKS),
                ('reference', reference_digest())]):
            if outputs and len(outputs[0]) == 3:
                if manifest['inputs'] == digest([r[:5] for r in records]):
                    old = {k: row[2] for k, row in zip(keys, outputs, strict=True)}
                else:
                    print('Base has no case keys. Recheck the full reference.')
            else:
                for _, ranges, selected, labels, answer, key in outputs:
                    rule, path, source = json.loads(key)
                    old[key] = answer
                    previous[key] = [rule, path, *labels, source, answer, ranges, selected]
    current = {}
    added = []
    for key, record, answer in zip(keys, records, expected, strict=True):
        if old.get(key, answer) != answer or current.setdefault(key, answer) != answer:
            raise ValueError(f'reference answer changed for {record[:4]}')
        if key not in old:
            added.append([*record[:5], answer, *record[6:]])
    removed = [previous[k] for k in sorted(previous.keys() - current.keys())]
    print(len(added), 'rows to run against the pin,', len(removed), 'removed cases')
    return added, removed


def snapshot(path, engine, reference):
    outputs = []
    for record, ref in zip(engine, reference, strict=True):
        if record[:5] != ref[:5]:
            raise ValueError('reference inputs differ')
        outputs.append([*record[5:], record[2:4], ref[5], case_key(record)])
    path.with_suffix('.json.gz').write_bytes(gzip.compress(json.dumps(outputs).encode(), mtime=0))
    path.write_text(json.dumps(metadata(engine, outputs), sort_keys=True, indent=2) + '\n')


def check_snapshot(path, records, *, check_base=False):
    outputs = json.loads(gzip.decompress(path.with_suffix('.json.gz').read_bytes()))
    differences = []
    for record, output in zip(records, outputs, strict=True):
        *observed, labels, expected, key = output
        if record[5:] != observed or record[2:4] != labels or case_key(record) != key:
            raise ValueError(f'engine result changed at {record[:4]}')
        if record[5] != expected:
            differences.append([*record[:6], bool(record[6]), expected])
    if metadata(records, outputs) != json.loads(path.read_text()):
        raise ValueError('snapshot does not match inputs, tools or outputs')
    if check_base:
        new, removed = changes(merge_base(), records, (row[-2] for row in outputs))
        directory = Path(os.environ.get('RULE_CHANGES', ROOT / 'target/rule-changes'))
        directory.mkdir(parents=True, exist_ok=True)
        for name, rows in [('requests', new), ('removed', removed)]:
            with (directory / name).open('w') as out:
                for row in rows:
                    print(json.dumps(row), file=out)
    return differences


if __name__ == '__main__':
    records = [json.loads(line) for line in sys.stdin]
    differences = check_snapshot(DATA / 'rule_variants.json', records, check_base=True)
    pending = sum(reason is None for _, reason in verdicts(differences))
    print(f'{len(records)} comparisons, {len(differences)} differences, {pending} unclassified')
    if pending:
        sys.exit('proposed or unknown differences need a ruling')
