import argparse
import contextlib
import json
import re
import subprocess
import tempfile
import tomllib
from pathlib import Path

import yaml

from tools.analysis.cargo import dependencies
from tools.analysis.guidance import extract
from tools.analysis.rust import PARSER, nodes, public, tokens

PROJECTION = Path('.github/projections/awp-boundaries')
GUIDANCE = Path('.github/projections/awp-guidance')
ROOT = {
    'AGENTS.md',
    'build.sh',
    'Cargo.toml',
    'Cargo.lock',
    'rust-toolchain.toml',
    '.gitignore',
    '.editorconfig',
    '.githooks/pre-commit',
    '.github/workflows/check.yml',
    'tools/analysis/cargo.py',
    'tools/analysis/rust.py',
    'tools/analysis/requirements.txt',
    'tools/policy/check.py',
    'tools/policy/requirements.txt',
    'tools/projections/boundaries.py',
    'tools/analysis/guidance.py',
    'tools/projections/guidance.py',
    *(str(GUIDANCE / name) for name in ('projection.json', 'rules.yaml', 'rules.test.yaml')),
    *(str(PROJECTION / name) for name in ('projection.json', 'rules.yaml', 'rules.test.yaml')),
}
CRATE_PATH = re.compile(
    r'crates/(awp-[a-z]+)/((?:src|tests|benches)/(?:[a-z0-9_]+/)*[a-z0-9_]+\.rs|Cargo\.toml)'
)
EXAMPLE_PATH = re.compile(
    r'examples/(?:[a-z0-9_/-]+\.(?:awp|md|yaml|json|txt)'
    r'|[a-z0-9_/-]+/\.github/projections/[a-z0-9_-]+/(?:projection\.json|rules(?:\.test)?\.yaml))'
)
ID_FIELDS = {
    f'{kind}_id': f'{kind.title()}Id'
    for kind in (
        'premise vision principle decision outcome bundle term guard skill workflow loadout profile overlay '
        'module file source project adviser'
    ).split()
}
UI_COPY = {Path(f'crates/awp-ui/src/{name}.rs') for name in ('en', 'en_delivery', 'en_relations', 'en_remote', 'en_studio', 'guide_copy', 'guide_terms', 'en_views')}
DISPLAY_CALL = re.compile(
    rb'(?:\b(?:label|button|small_button|link|hint_text|on_hover_text|heading|checkbox|selectable_label|'
    rb'collapsing|menu_button|radio|radio_value|run_native)|(?:RichText|Label|Button|Window)::new)$'
)


def valid_id_type(declaration, required):
    rust_type = re.sub(r'\s+', '', declaration)
    while match := re.fullmatch(r'(?:::)?(?:(?:std|core|alloc)::(?:option|vec)::)?(?:Option|Vec)<(.+)>', rust_type):
        rust_type = match[1]
    return rust_type in {required, f'awp_core::{required}', f'::awp_core::{required}', f'crate::{required}'}


def display_copy(node):
    literal = node.text.decode()
    content = literal[literal.find('"') + 1:literal.rfind('"')]
    text = re.sub(r'\{[^{}]*\}', '{}', content)
    if not re.search(r'[^\W\d_]', text):
        return False
    if re.search(r'[^\W\d_][ ,:!?…\n]+(?:[^\W\d_]|\{)|\}[ ,:!?…\n]+[^\W\d_]|[^\W\d_]…', text):
        return True
    parent = node.parent
    if parent.type == 'arguments' and parent.parent.type == 'call_expression':
        function = parent.parent.child_by_field_name('function')
        return DISPLAY_CALL.search(function.text) is not None
    return False


def check_source(path, crate, bodies):
    root = PARSER.parse(path.read_bytes()).root_node
    if root.has_error:
        yield f'{path}: cannot parse Rust'
    check_copy = crate in {'awp-ui', 'awp-app', 'awp-spotlight'} and path not in UI_COPY
    for node in nodes(root):
        at = f'{path}:{node.start_point.row + 1}'
        if node.type in {'line_comment', 'block_comment'}:
            yield f'{at}: express the rule in names, types or tests instead of comments'
        if node.type in {'attribute_item', 'inner_attribute_item'} or (
            node.type == 'token_tree' and node.prev_sibling and node.prev_sibling.text in {b'#', b'!'}
            and node.text.startswith(b'[')
        ):
            if re.search(rb'\b(?:allow|expect)\s*\(|rustfmt\s*::\s*skip\b', node.text):
                yield f'{at}: remove the override and fix the underlying lint or run cargo fmt'
        if node.type == 'mod_item' and public(node) and crate in {'awp-lang', 'awp-workspace', 'awp-remote', 'awp-cli'}:
            yield f'{at}: keep modules private and re-export supported operations in lib.rs'
        if node.type == 'field_declaration':
            field = node.child_by_field_name('name').text.decode().removeprefix('r#')
            required = ID_FIELDS.get(field)
            if required and not valid_id_type(node.child_by_field_name('type').text.decode(), required):
                yield f'{at}: use {required} for {field}'
        if node.type == 'function_item':
            body = tuple(tokens(node.child_by_field_name('body')))
            if len(body) >= 80:
                if body in bodies:
                    yield f'{at}: same implementation as {bodies[body]}'
                bodies[body] = at
        if check_copy and node.type in {'string_literal', 'raw_string_literal'} and display_copy(node):
            yield f'{at}: use the matching awp-ui catalog for display text'


def check_manifest(path, crate, workspace, allowed):
    manifest = tomllib.loads(path.read_text())
    if manifest.get('lints', {}).get('workspace') is not True:
        yield f'{path}: inherit workspace lints'
    if manifest['package']['name'] != crate:
        yield f'{path}: package name must match its crate directory'
    for dep in dependencies(manifest, workspace['dependencies']):
        if not dep.inherited:
            yield f'{path}: declare {dep.alias} in the workspace'
        if dep.package.startswith('awp-') and dep.package not in allowed[crate]:
            yield f'{path}: forbidden dependency on {dep.package} via {dep.alias} in {dep.section}'


def check(paths):
    paths = set(paths)
    missing = [name for name in sorted(ROOT) if name not in paths or Path(name).is_symlink() or not Path(name).is_file()]
    if missing:
        for name in missing:
            yield f'{name}: required regular project file missing'
        return
    if Path('.gitignore').read_text().splitlines() != ['/target/', '.DS_Store', '/out/']:
        yield 'Unexpected ignore rule'
    for projection in (PROJECTION, GUIDANCE):
        definition = projection / 'projection.json'
        extractor = json.loads(definition.read_text())['extractor']
        for source in extractor['sources']:
            if source not in ROOT or not source.startswith(('tools/analysis/', 'tools/projections/')):
                yield f'{definition}: {source} must belong to analysis or projections'
    rules = yaml.safe_load((PROJECTION / 'rules.yaml').read_text())
    allowed = {row['key']: row['imports'] for row in rules['tables']['crates']['rows']}
    workspace = tomllib.loads(Path('Cargo.toml').read_text())['workspace']
    if sorted(workspace['members']) != sorted(f'crates/{crate}' for crate in allowed):
        yield 'Cargo.toml: workspace members must match the crate boundary table'
    for crate in allowed:
        manifest = f'crates/{crate}/Cargo.toml'
        if manifest not in paths:
            yield f'{manifest}: missing crate manifest'
    try:
        entities, _ = extract(Path.cwd())
        for item in entities.values():
            if issue := item['data']['issue']:
                evidence = item['evidence'][0]
                yield f"{evidence['source']}:{evidence['location']['line']}: {item['label']}: {issue}"
    except (ValueError, KeyError, OSError) as error:
        yield f'Cannot extract Studio guidance: {error}'
    bodies = {}
    for name in sorted(paths - ROOT):
        path = Path(name)
        if not path.is_file() or path.is_symlink():
            yield f'{path}: expected a regular file'
            continue
        if EXAMPLE_PATH.fullmatch(name):
            continue
        match = CRATE_PATH.fullmatch(name)
        if not match or match[1] not in allowed:
            yield f'{name}: unexpected project path'
        elif path.suffix == '.rs':
            yield from check_source(path, match[1], bodies)
        else:
            yield from check_manifest(path, match[1], workspace, allowed)


def inspect_tree(staged):
    options = [] if staged else ['--others', '--exclude-standard']
    names = subprocess.check_output(['git', 'ls-files', '-z', '--cached', *options])
    paths = set(filter(None, names.decode().split('\0')))
    if not staged:
        return list(check(paths))
    with tempfile.TemporaryDirectory() as snapshot:
        subprocess.run(['git', 'checkout-index', '--all', f'--prefix={snapshot}/'], check=True)
        with contextlib.chdir(snapshot):
            return list(check(paths))


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--staged', action='store_true', help='check the exact Git index')
    errors = inspect_tree(parser.parse_args().staged)
    if errors:
        raise SystemExit('\n'.join(errors))
