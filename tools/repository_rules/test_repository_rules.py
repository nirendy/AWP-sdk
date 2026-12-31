import os
import shutil
import subprocess
import sys
import tempfile
import tomllib
import unittest
from contextlib import chdir
from pathlib import Path

from tools.repository_rules import (
    allowed_files,
    crate_dependencies,
    glossary_terms,
    guidance_rules,
    rust_source_style,
)
from tools.repository_rules.rust_files import RustFile
from tools.source_readers.guidance import UI
from tools.source_readers.rust_syntax import PARSER

PROJECT = Path(__file__).resolve().parents[2]


def rust_file(name, source):
    path = Path('crates/awp-core/src') / name
    return RustFile(path, 'awp-core', PARSER.parse(source.encode()).root_node)


class AllowedFiles(unittest.TestCase):
    def test_example_projection_does_not_permit_arbitrary_files_or_symlinks(self):
        with tempfile.TemporaryDirectory() as folder, chdir(folder):
            allowed_files.LIST.parent.mkdir(parents=True)
            allowed_files.LIST.write_text('.gitignore\n')
            Path('.gitignore').write_text('/target/\n.DS_Store\n/out/\n')
            projection = Path('examples/demo/.github/projections/example')
            projection.mkdir(parents=True)
            (projection / 'rules.test.yaml').touch()
            (projection / 'other.yaml').touch()
            (projection / 'rules.yaml').symlink_to('rules.test.yaml')
            errors = list(allowed_files.unexpected({str(p) for p in projection.iterdir()}, {}))
            self.assertEqual(errors, [
                f'{projection}/other.yaml: unexpected project path',
                f'{projection}/rules.yaml: expected a regular file',
            ])


class CrateDependencies(unittest.TestCase):
    def test_spotlight_rejects_external_and_workspace_crates(self):
        crate = 'awp-spotlight'
        manifest = (PROJECT / 'crates' / crate / 'Cargo.toml').read_text()
        workspace = tomllib.loads((PROJECT / 'Cargo.toml').read_text())['workspace']
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'Cargo.toml'
            for extra in ['anyhow.workspace = true', 'serde = "1"', 'awp-ui.workspace = true',
                          '[target.\'cfg(unix)\'.dev-dependencies]\nextra = { package = "serde", version = "1" }']:
                with self.subTest(extra=extra):
                    path.write_text(manifest + '\n' + extra)
                    errors = list(crate_dependencies.check_manifest(path, crate, workspace, {crate: []}))
                    self.assertTrue(any('forbidden dependency' in error for error in errors), errors)

    def test_target_build_dependency_cannot_hide_forbidden_crate_behind_alias(self):
        workspace = {'dependencies': {'helper': {'package': 'awp-lang'}}}
        with tempfile.TemporaryDirectory() as folder:
            manifest = Path(folder) / 'Cargo.toml'
            manifest.write_text("""
[package]
name = "awp-core"
[lints]
workspace = true
[target.'cfg(unix)'.build-dependencies]
helper.workspace = true
""")
            errors = list(crate_dependencies.check_manifest(manifest, 'awp-core', workspace, {'awp-core': []}))
            self.assertEqual(errors, [f'{manifest}: forbidden dependency on awp-lang via helper in build-dependencies'])


class GlossaryTerms(unittest.TestCase):
    def test_public_binding_requires_a_reachable_public_type(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'glossary.toml'
            path.write_text('[Item]\npublic = ["awp_core::Item"]\n')
            for export, declaration, valid in [
                ('pub use model::*;', 'pub struct Item;', True),
                ('pub use model::{Item};', 'pub enum Item {}', True),
                ('pub use model::*;', 'pub struct Renamed;', False),
                ('pub use model::*;', 'struct Item;', False),
                ('pub use model::*;', 'pub fn Item() {}', False),
                ('use model::Item;', 'pub struct Item;', False),
            ]:
                with self.subTest(export=export, declaration=declaration):
                    sources = [rust_file('lib.rs', f'mod model; {export}'), rust_file('model.rs', declaration)]
                    errors = list(glossary_terms.violations(sources, path))
                    if valid:
                        self.assertEqual(errors, [])
                    else:
                        self.assertEqual(len(errors), 1)
                        self.assertIn('awp_core::Item', errors[0])

    def test_glossary_covers_outcome_and_bundle(self):
        entries = dict(glossary_terms.terms(PROJECT / 'tools/source_readers/glossary.toml'))
        self.assertEqual(entries.get('Outcome'), 'awp_core::Outcome')
        self.assertEqual(entries.get('Bundle'), 'awp_core::Bundle')

    def test_reexport_routes_nested_globs_relative_paths_and_cfg_test(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'glossary.toml'
            path.write_text('[Item]\npublic = ["awp_core::Item"]\n')
            duplicate = [
                rust_file('lib.rs', 'mod model; pub use model::*; pub use model::Item;'),
                rust_file('model.rs', 'pub struct Item;'),
            ]
            self.assertEqual(list(glossary_terms.violations(duplicate, path)), [])
            nested = [
                rust_file('lib.rs', 'mod inner; pub use inner::deep::*;'),
                rust_file('inner.rs', 'pub mod deep;'),
                rust_file('inner/deep.rs', 'pub struct Item;'),
            ]
            self.assertEqual(list(glossary_terms.violations(nested, path)), [])
            relative = [
                rust_file('lib.rs', 'mod model; mod sub; pub use sub::Item;'),
                rust_file('model.rs', 'pub struct Item;'),
                rust_file('sub.rs', 'pub use super::model::Item;'),
            ]
            self.assertEqual(list(glossary_terms.violations(relative, path)), [])
            from_crate = [
                rust_file('lib.rs', 'mod model; mod sub; pub use sub::Item;'),
                rust_file('model.rs', 'pub struct Item;'),
                rust_file('sub.rs', 'pub use crate::model::Item;'),
            ]
            self.assertEqual(list(glossary_terms.violations(from_crate, path)), [])
            test_only = [
                rust_file('lib.rs', 'mod model; pub use model::Item;'),
                rust_file('model.rs', '#[cfg(test)] pub struct Item;'),
            ]
            errors = list(glossary_terms.violations(test_only, path))
            self.assertEqual(len(errors), 1)
            self.assertIn('found 0', errors[0])

    def test_missing_guidance_source_reports_missing_not_syntax_error(self):
        errors = list(guidance_rules.violations([]))
        self.assertEqual(len(errors), 1)
        self.assertIn('required source missing', errors[0])
        self.assertNotIn('cannot parse Rust', errors[0])


class RustSourceStyle(unittest.TestCase):
    def test_raw_field_identifier_and_nested_wrappers_do_not_hide_wrong_id(self):
        source = rust_file('model.rs', '''struct References {
            r#skill_id: Option<Vec<awp_core::TermId>>,
            term_id: std::option::Option<Vec<::awp_core::TermId>>,
        }''')
        errors = list(rust_source_style.violations([source]))
        self.assertEqual(errors, [f'{source.path}:2: use SkillId for skill_id'])

    def test_reformatted_duplicate_across_files(self):
        body = 'work();' * 24
        first = rust_file('first.rs', 'fn run() {' + body + '}')
        second = rust_file('second.rs', 'fn repeat() {\n' + body.replace(';', ';\n') + '}')
        errors = list(rust_source_style.violations([first, second]))
        self.assertEqual(errors, [f'{second.path}:1: same implementation as {first.path}:1'])


class StagedRules(unittest.TestCase):
    def setUp(self):
        self.env = {key: value for key, value in os.environ.items() if not key.startswith('GIT_')}
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        for name in allowed_files.listed():
            (self.root / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(PROJECT / name, self.root / name)
        shutil.copytree(PROJECT / 'crates', self.root / 'crates')
        self.git('init', '-q')

    def git(self, *args):
        subprocess.run(['git', *args], cwd=self.root, env=self.env, check=True)

    def check_index(self, *command):
        return subprocess.run(command, cwd=self.root, env=self.env, capture_output=True, text=True)

    def test_staged_analysis_uses_only_index_sources(self):
        labels = self.root / UI / 'labels.rs'
        labels.write_text(labels.read_text().replace('tr_delivery!(ratchet)', '"Ratchet"'))
        self.git('add', '.')
        (self.root / 'tools/source_readers/display_text.py').write_text('raise RuntimeError()')
        shutil.copy(PROJECT / UI / 'labels.rs', labels)
        for command in ([sys.executable, '-B', '-m', 'tools.repository_rules', '--staged'],
                        ['.githooks/pre-commit']):
            with self.subTest(command=command):
                if command[0] == '.githooks/pre-commit':
                    (self.root / 'tools/repository_rules/__main__.py').write_text('raise SystemExit(0)')
                check = self.check_index(*command)
                self.assertNotEqual(check.returncode, 0)
                self.assertIn('labels.rs:', check.stderr)
                self.assertIn('put display text', check.stderr)

    def test_staged_glossary_cannot_be_repaired_by_unstaged_files(self):
        glossary = self.root / 'tools/source_readers/glossary.toml'
        original = glossary.read_text()
        glossary.write_text(original + '\n[Missing]\npublic = ["awp_core::Absent"]\n')
        self.git('add', '.')
        glossary.write_text(original)
        (self.root / 'tools/repository_rules/glossary_terms.py').write_text('raise RuntimeError()')
        result = self.check_index(sys.executable, '-B', '-m', 'tools.repository_rules', '--staged')
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('awp_core::Absent', result.stderr)
