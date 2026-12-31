import os
import shutil
import subprocess
import sys
import tempfile
import tomllib
import unittest
from pathlib import Path

from tools.analysis.display_text import catalog, violations
from tools.analysis.guidance import APP, COMMANDS, GUIDE, UI, extract
from tools.analysis.rust import PARSER
from tools.policy.check import ROOT, check_manifest

PROJECT = Path(__file__).resolve().parents[2]


class Guidance(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        directory = tempfile.TemporaryDirectory()
        cls.addClassCleanup(directory.cleanup)
        cls.root = Path(directory.name)
        for source in (APP, UI):
            shutil.copytree(PROJECT / source, cls.root / source)

    def mutate(self, file, old, new, entity):
        path = self.root / file
        source = path.read_text()
        self.assertEqual(source.count(old), 1, old)
        path.write_text(source.replace(old, new))
        try:
            entities, _ = extract(self.root, [])
            return entities[entity]['data']
        finally:
            path.write_text(source)

    def test_dispatch_and_shortcuts(self):
        for old, new, issue in [
            ('Some(Action::Save)', 'None', 'dispatch'),
            ('[CMD S]', '[]', 'binding'),
            ('[CMD S]', '[CMD I]', 'collision'),
            ('[CMD S]', '[CTRL I]', 'collision'),
            ('[CMD S]', '[NONE ArrowUp]', 'collision'),
            ('[CMD S]', '[NONE K]', 'collision'),
            *(('[CMD S]', f'[NONE {key}]', 'collision') for key in (
                'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Home', 'End', 'Space', 'Enter', 'Escape', 'H', 'J', 'L')),
            ('[CMD S]', '[CMD S, CMD S]', 'duplicate'),
        ]:
            with self.subTest(new=new):
                data = self.mutate(COMMANDS, old, new, 'command:Save')
                self.assertIn(issue, data['issue'])

    def test_missing_local_and_mode_handlers(self):
        for file, old, new, name in [
            (APP + 'views/menu.rs', 'Command::Add', 'Command::Open', 'Add'),
            (COMMANDS, 'Action::Tab(next)', 'Action::Back', 'Mode'),
        ]:
            with self.subTest(name=name):
                data = self.mutate(file, old, new, 'command:' + name)
                self.assertIn('dispatch', data['issue'])

    def test_menu_filter_is_not_an_entry(self):
        data = self.mutate(COMMANDS, '(Command::Refresh, IconKind::Refresh),', '', 'command:Refresh')
        self.assertFalse(data['menu'])
        self.assertIn('binding', data['issue'])

    def test_menu_needs_an_action(self):
        data = self.mutate(COMMANDS, 'Some(Action::Refresh)', 'None', 'command:Refresh')
        self.assertIn('dispatch', data['issue'])

    def test_vim_extends_navigation(self):
        entities, _ = extract(self.root, [])
        movement = entities['command:Move']['data']['binding']
        self.assertEqual(movement['vim'], [*movement['default'], 'K', 'J'])
        self.assertEqual(movement['default'], ['ArrowUp', 'ArrowDown'])

    def test_duplicate_lesson_items(self):
        for old, new, kind in [
            ('[Move, Difference]', '[Move, Move, Difference]', 'command'),
            ('[WorkbenchMain] [Move, Difference]', '[WorkbenchMain, WorkbenchMain] [Move, Difference]', 'control'),
        ]:
            with self.subTest(kind=kind):
                data = self.mutate(GUIDE, old, new, 'lesson:Delivery')
                self.assertIn('duplicate ' + kind, data['issue'])

    def test_page_keys_stay_distinct(self):
        for file, old, new, name, issue in [
            (COMMANDS, '[SHIFT F7]', '[NONE F7]', 'NextLesson', 'distinct'),
            (COMMANDS, '[NONE F7]', '[SHIFT ArrowUp]', 'NextLesson', 'navigation'),
            (COMMANDS, '[CMD S]', '[CMD F7]', 'Save', 'paging'),
        ]:
            with self.subTest(new=new):
                self.assertIn(issue, self.mutate(file, old, new, 'command:' + name)['issue'])

    def test_terms_need_an_explanation(self):
        entities, links = extract(self.root, [])
        self.assertIn('lesson:Policies:teaches:term:Guard', links)
        self.assertFalse(any(item['data'].get('issue') for item in entities.values()))
        data = self.mutate(UI + 'en/tutorial.rs', 'A guard checks a rule.', 'A check covers a rule.', 'term:Guard')
        self.assertIn('explanation', data['issue'])

    def test_unreachable_completion(self):
        for value in ['false', '{ false }', '(false)', '{ return false; }']:
            with self.subTest(value=value):
                data = self.mutate(APP + 'tutorial.rs', 'has_moved && now.section == Section::Policies',
                                   value, 'lesson:Policies')
                self.assertIn('completion', data['issue'])


class DisplayText(unittest.TestCase):
    def flagged(self, source):
        tree = PARSER.parse(source.encode()).root_node
        self.assertFalse(tree.has_error, source)
        return [node.text.decode() for _, node in violations(lambda _: tree, [UI + 'labels.rs'], {})]

    def test_label_match_arms_stay_in_the_catalog(self):
        source = (PROJECT / UI / 'labels.rs').read_text()
        self.assertEqual(self.flagged(source.replace('tr_delivery!(ratchet)', '"Ratchet"')), ['"Ratchet"'])

    def test_display_expressions(self):
        for expression in [
            'if active { "ready".to_owned() } else { "idle".into() }',
            'match mode { 0 => "ready".into(), _ => "idle".to_owned() }',
            'if active { "ready" } else { "idle" }',
        ]:
            with self.subTest(expression=expression):
                source = 'fn show() { ui.label(' + expression + '); }'
                self.assertEqual(self.flagged(source), ['"ready"', '"idle"'])

    def test_local_and_macro_copy(self):
        for body in [
            'let line = format!("found={n}"); ui.label(line.as_str());',
            'let line = "found={n}".to_owned(); ui.label(line.as_str());',
            'macro_rules! show { ($ui:expr) => {{ $ui.label("found={n}"); }} }',
            'ui.label("found={n}".as_str());',
            'macro_rules! text { () => { RichText::new("found={n}") } }',
        ]:
            with self.subTest(body=body):
                self.assertEqual(self.flagged('fn show() { ' + body + ' }'), ['"found={n}"'])

    def test_only_format_placeholders_are_data(self):
        for body, flagged in [
            ('ui.label("{hello}");', ['"{hello}"']),
            ('ui.label(format!("{hello}"));', []),
            ('ui.label(std::format!("{hello}"));', []),
            ('write!(out, "{hello}")?;', []),
            ('ui.label(format!("{{hello}}"));', ['"{{hello}}"']),
            ('ui.label(format!("{}", "{hello}"));', ['"{hello}"']),
        ]:
            with self.subTest(body=body):
                self.assertEqual(self.flagged('fn show() { ' + body + ' }'), flagged)

    def test_data_and_label_positions(self):
        source = '''fn show() {
            let cache_key = "session-v2";
            let id = Id::new("Cache");
            let path = Path::new("Cargo.toml");
            let item = value.expect("missing key");
            let style = "compact-mode";
            ui.radio_value(&mut v, style, tr!(open));
            ui.radio_value(&mut v, "short", "compact");
            ui.radio_value(&mut v, "Long mode", tr!(open));
            ui.selectable_value(&mut v, "stable", "current");
        }'''
        self.assertEqual(self.flagged(source), ['"compact"', '"current"'])

    def test_rust_catalog_escapes(self):
        path = UI + 'en/tutorial.rs'
        source = (PROJECT / path).read_bytes()
        rule = catalog(lambda name: PARSER.parse((PROJECT / name).read_bytes()).root_node)['tr_tutorial!(menu)'][2]
        current = rule.child_by_field_name('right').named_children[0]
        literal = '"One\n' + r'\u{1F_680}\x20two\n\"\\\t' + '\\\n  three"'

        def parse(name):
            if name == path:
                raw = source[:current.start_byte] + literal.encode() + source[current.end_byte:]
            else:
                raw = (PROJECT / name).read_bytes()
            return PARSER.parse(raw).root_node

        self.assertEqual(catalog(parse)['tr_tutorial!(menu)'][0], 'One\n🚀 two\n"\\\tthree')


class Policy(unittest.TestCase):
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
                    errors = list(check_manifest(path, crate, workspace, {crate: []}))
                    self.assertTrue(any('forbidden dependency' in error for error in errors), errors)

    def test_staged_analysis_uses_only_index_sources(self):
        env = {k: v for k, v in os.environ.items() if not k.startswith('GIT_')}
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for name in ROOT:
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                shutil.copy(PROJECT / name, root / name)
            shutil.copytree(PROJECT / 'crates', root / 'crates')
            labels = root / UI / 'labels.rs'
            labels.write_text(labels.read_text().replace('tr_delivery!(ratchet)', '"Ratchet"'))
            for args in [('init', '-q'), ('add', '.')]:
                subprocess.run(['git', *args], cwd=root, env=env, check=True)
            (root / 'tools/analysis/display_text.py').write_text('raise RuntimeError()')
            shutil.copy(PROJECT / UI / 'labels.rs', labels)
            for command in ([sys.executable, '-B', '-m', 'tools.policy.check', '--staged'],
                            ['.githooks/pre-commit']):
                with self.subTest(command=command):
                    if command[0] == '.githooks/pre-commit':
                        (root / 'tools/policy/check.py').write_text('raise SystemExit(0)')
                    check = subprocess.run(command, cwd=root, env=env, capture_output=True, text=True)
                    self.assertNotEqual(check.returncode, 0)
                    self.assertIn('labels.rs:', check.stderr)
                    self.assertIn('put display text', check.stderr)
