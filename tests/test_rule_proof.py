from contextlib import contextmanager
import gzip
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import rule_proof as proof

from rule_proof import check_snapshot, compare, snapshot, digest, site_digest, site_key
from rule_tables import data


class Proof(unittest.TestCase):
    def setUp(self):
        self.engine = [['sample', 'a.py', 'binding', 'rename', 'f()', [1], [], True]]
        self.reference = [[*self.engine[0][:5], []]]
        self.item = [*self.engine[0][:6], False, []]
        self.row = [*site_key(self.item), '1', site_digest([self.item]), 'any words at all', 'proposed', '-']

    def test_a_table_of_a_hook_is_written_as_plain_data(self) -> None:
        table = {"one": (re.compile("a"), {"c", "b"})}
        self.assertEqual(data(table), {"one": [{"pattern": "a", "flags": 32}, ["b", "c"]]})

    def test_unruled_and_stale_differences_stop_the_sweep(self):
        self.assertEqual(compare([self.item], [self.row], digest([])), [None])
        with self.assertRaisesRegex(ValueError, 'stale'):
            compare([], [self.row], digest([]))
        with self.assertRaisesRegex(ValueError, 'ruling'):
            compare([self.item], [[*self.row[:-2], 'ruled', '2026-12-20 round 3']], digest([]))

    @contextmanager
    def other_repository(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            env = {'PATH': os.environ['PATH']}

            def git(*args):
                return subprocess.check_output(['git', *args], cwd=root, env=env)

            git('init', '-q')
            bare = git('config', '--local', 'core.bare')
            try:
                yield root, dict(env, GIT_DIR=str(root / '.git'),
                                 GIT_INDEX_FILE=str(root / '.git/index'))
            finally:
                self.assertEqual((git('rev-list', '--all'), git('ls-files', '--stage'),
                                  git('config', '--local', 'core.bare')), (b'', b'', bare))

    def test_pre_push_clears_git_variables_before_running_the_checkout_gate(self):
        with self.other_repository() as (root, env), tempfile.TemporaryDirectory() as cwd:
            gate = root / 'gate.sh'
            gate.write_text('#!/bin/sh\nenv\n')
            gate.chmod(0o755)
            names = subprocess.check_output(['git', 'rev-parse', '--local-env-vars'],
                                            cwd=root, env=env, text=True).splitlines()
            for name in names:
                env.setdefault(name, '')
            env.update(GIT_WORK_TREE=str(root), GIT_COMMON_DIR=str(root / '.git'),
                       GIT_OBJECT_DIRECTORY=str(root / '.git/objects'), GIT_CONFIG_COUNT='0',
                       BASE_SHA='keep')
            output = subprocess.check_output([proof.ROOT / '.githooks/pre-push'], cwd=cwd, env=env,
                                             text=True, input=f'refs/a {"1" * 40} refs/a {"0" * 40}\n')
            self.assertIn('BASE_SHA=keep', output.splitlines())
            self.assertEqual([line.split('=', 1)[0] for line in output.splitlines()
                              if line.startswith('GIT_')], [])

    def test_scratch_commits_leave_the_callers_repository_untouched(self):
        with self.other_repository() as (_, env), patch.dict(os.environ, env, clear=True):
            self.test_rewriting_both_answers_cannot_forge_the_reference()

    def test_rewriting_both_answers_cannot_forge_the_reference(self):
        with tempfile.TemporaryDirectory() as folder, patch.dict(os.environ):
            names = subprocess.check_output(['git', 'rev-parse', '--local-env-vars'], text=True)
            for name in names.splitlines():
                os.environ.pop(name, None)

            def git(*args):
                return subprocess.check_output(['git', '-c', 'user.name=fixture',
                                                '-c', 'user.email=fixture@example.invalid',
                                                *args], cwd=folder).decode().strip()

            git('init', '-q')
            path = Path(folder) / 'tests/data/rule_variants.json'
            path.parent.mkdir(parents=True)
            # Remove both subn hits and replace both reference answers, as
            # in the forgery that previously survived a full gate run.
            source = 'import re\ndef parse(s):\n    return re.subn("abc","x",s)'
            records = [['hot-path-regex-in-function', 'src/subn.' + ext,
                        'binding', 'subn', source, [3], [], True] for ext in ('py', 'pyi')]
            snapshot(path, records, [row[:6] for row in records])
            git('add', 'tests')
            git('commit', '-qm', 'Original answers')
            original = git('rev-parse', 'HEAD')
            changed = [[*row[:5], [], *row[6:]] for row in records]
            snapshot(path, changed, [row[:6] for row in changed])
            self.assertEqual(check_snapshot(path, changed), [])
            git('commit', '-qam', 'Rewrite both answers')
            with patch.object(proof, 'ROOT', Path(folder)):
                for target in ('', 'HEAD', git('rev-parse', 'HEAD')):
                    with self.subTest(target=target), self.assertRaisesRegex(SystemExit, 'set BASE_SHA'):
                        os.environ['BASE_SHA'] = target
                        proof.merge_base()
                os.environ['BASE_SHA'] = original
                base = proof.merge_base()
            with self.assertRaisesRegex(ValueError, 'reference answer'):
                proof.changes(base, changed, [row[5] for row in changed])

    def test_changed_adapter_or_first_push_replays_all_rows(self):
        records = [[*self.engine[0][:4], source, [], [], True] for source in ('f()', 'g()')]
        base = proof.metadata(records, []), [[*r[5:], r[2:4], [], proof.case_key(r)] for r in records]
        self.assertEqual(proof.changes(base, records, [[], []]), ([], []))
        base[0]['reference'] = 'previous adapter'
        self.assertEqual(proof.changes(base, records, [[], []]), (records, []))
        with patch.dict(os.environ, BASE_SHA='0' * 40, GITHUB_EVENT_NAME='push'):
            self.assertIsNone(proof.merge_base())
        with patch.dict(os.environ, BASE_SHA='0' * 40, GITHUB_EVENT_NAME='workflow_dispatch'):
            with self.assertRaisesRegex(SystemExit, 'set BASE_SHA'):
                proof.merge_base()

    def test_path_and_end_of_yaml_range_are_part_of_each_record(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'variants.json'
            for record, mutant in [
                (['fixed-waits-tests', '__tests__/sample.ts', 'syntax', 'review flow case test path',
                  'await page.waitForTimeout(2000)', [1], [], True],
                 [[], False]),
                (['pbt-guards', 'src/pbt-guards-bad-0.yaml', 'error', 'after',
                  'run: check --no-overflow-checks\nmissing: ]', [], [[0, 42]], True],
                 [[[0, 40]], True]),
            ]:
                snapshot(path, [record], [record[:6]])
                self.assertEqual(check_snapshot(path, [record]), [])
                with self.assertRaisesRegex(ValueError, 'engine result'):
                    check_snapshot(path, [[*record[:6], *mutant]])

    def test_only_changed_cases_or_pins_require_a_run(self):
        record, = self.engine
        base = proof.metadata(self.engine, []), [[*record[5:], record[2:4], [], proof.case_key(record)]]
        renamed = [*record[:3], 'another label', *record[4:]]
        self.assertEqual(proof.changes(base, [renamed], [[]]), ([], []))
        other = [*record[:4], 'g()', *record[5:]]
        added, removed = proof.changes(base, [other], [[1]])
        self.assertEqual(added, [other])
        self.assertEqual(removed, [[*record[:5], [], *record[6:]]])
        base[0]['pin'] = 'changed'
        self.assertEqual(proof.changes(base, [record], [[1]])[0], [record])
        self.assertEqual(proof.changes(None, [record], [[1]])[0], [record])

    def test_only_packages_of_the_engine_bind_the_snapshot(self):
        def lock(own='0.0.0', parser='1', below='1', other='1'):
            packages = [('hard-eng', own, ['other', 'tree-parser']), ('other', other, ['shared 2']),
                        ('shared', below, []), ('shared', '2', []), ('tree-parser', parser, [f'shared {below}'])]
            return '\n'.join(['version = 4\n', *(
                f'[[package]]\nname = "{name}"\nversion = "{number}"\n'
                + (f'dependencies = [\n{names}]\n' if (names := ''.join(f' "{n}",\n' for n in needs)) else '')
                for name, number, needs in packages)])

        def used(**versions):
            return proof.engine_packages(lock(**versions), 'use tree_parser::Tree;')

        self.assertEqual(len(used()), 2)
        self.assertEqual(used(), used(own='1.0.0'))
        self.assertEqual(used(), used(other='9'))
        self.assertNotEqual(used(), used(parser='9'))
        self.assertNotEqual(used(), used(below='9'))
        with self.assertRaisesRegex(ValueError, 'no package of the engine'):
            proof.engine_packages(lock(), 'use std::fs;')
        real = '\n'.join(proof.engine_packages((proof.ROOT / 'Cargo.lock').read_text(), proof.engine_sources()))
        for name in ('ast-grep-core', 'fancy-regex', 'regex-automata', 'serde-saphyr', 'tree-sitter-dart'):
            self.assertIn(f'name = "{name}"\n', real)

    def test_forgery_of_an_unkeyed_snapshot_also_fails(self):
        base = proof.metadata(self.engine, []), [[[1], False, [1]]]
        with self.assertRaisesRegex(ValueError, 'reference answer'):
            proof.changes(base, self.engine, [[]])

    def test_old_provisional_labels_are_gone(self):
        reasons = {r.split('\t')[8] for r in (proof.DATA / 'rule_differences.tsv').read_text().splitlines()[1:]}
        self.assertFalse(reasons & {'delay declared inside a branch', 'new mutable set examples'})

    def test_either_output_and_the_inputs_are_bound(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'manifest.json'
            snapshot(path, self.engine, self.reference)
            self.assertEqual(check_snapshot(path, self.engine), [self.item])
            for idx, value in [(4, 'g()'), (5, []), (6, True)]:
                changed = self.engine[0].copy()
                changed[idx] = value
                with self.assertRaises(ValueError):
                    check_snapshot(path, [changed])
            manifest = json.loads(path.read_text())
            manifest['reference'] = 'changed'
            path.write_text(json.dumps(manifest))
            with self.assertRaises(ValueError):
                check_snapshot(path, self.engine)


if __name__ == '__main__':
    unittest.main()
