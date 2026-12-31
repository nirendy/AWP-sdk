import argparse
import json
import re
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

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
    'tools/analysis/test_guidance.py',
    'tools/analysis/display_text.py',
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


def valid_id_type(declaration, required):
    rust_type = re.sub(r'\s+', '', declaration)
    while match := re.fullmatch(r'(?:::)?(?:(?:std|core|alloc)::(?:option|vec)::)?(?:Option|Vec)<(.+)>', rust_type):
        rust_type = match[1]
    return rust_type in {required, f'awp_core::{required}', f'::awp_core::{required}', f'crate::{required}'}


def check_source(path, crate, bodies):
    from tools.analysis.rust import PARSER, nodes, public, tokens

    root = PARSER.parse(path.read_bytes()).root_node
    if root.has_error:
        yield f'{path}: cannot parse Rust'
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


def check_manifest(path, crate, workspace, allowed):
    from tools.analysis.cargo import dependencies

    manifest = tomllib.loads(path.read_text())
    if manifest.get('lints', {}).get('workspace') is not True:
        yield f'{path}: inherit workspace lints'
    if manifest['package']['name'] != crate:
        yield f'{path}: package name must match its crate directory'
    for dep in dependencies(manifest, workspace['dependencies']):
        if not dep.inherited:
            yield f'{path}: declare {dep.alias} in the workspace'
        outside = dep.package.startswith('awp-') and dep.package not in allowed[crate]
        if outside or (crate == 'awp-spotlight' and dep.package != 'egui'):
            yield f'{path}: forbidden dependency on {dep.package} via {dep.alias} in {dep.section}'


def check(paths):
    import yaml
    from tools.analysis.guidance import extract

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
        entities, _ = extract(Path.cwd(), paths)
        for item in entities.values():
            if issue := item['data']['issue']:
                evidence = item['evidence'][0]
                location = f"{evidence['source']}:{evidence['location']['line']}"
                label = item['label']
                yield f'{label}: {issue}' if label.startswith(location) else f'{location}: {label}: {issue}'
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


def filenames(data):
    return set(filter(None, data.decode().split('\0')))


def inspect_tree(staged):
    options = [] if staged else ['--others', '--exclude-standard']
    names = subprocess.check_output(['git', 'ls-files', '-z', '--cached', *options])
    if not staged:
        return list(check(filenames(names)))
    with tempfile.TemporaryDirectory() as snapshot:
        subprocess.run(['git', 'checkout-index', '--all', f'--prefix={snapshot}/'], check=True)
        result = subprocess.run(
            [sys.executable, '-B', '-m', 'tools.policy.check', '--snapshot-files'],
            cwd=snapshot, input=names, stderr=subprocess.PIPE,
        )
        if result.returncode:
            return result.stderr.decode().splitlines() or ['staged policy check failed']
        return []


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--staged', action='store_true', help='check the exact Git index')
    mode.add_argument('--snapshot-files', action='store_true', help=argparse.SUPPRESS)
    args = parser.parse_args()
    errors = list(check(filenames(sys.stdin.buffer.read()))) if args.snapshot_files else inspect_tree(args.staged)
    if errors:
        raise SystemExit('\n'.join(errors))
