import tomllib
from pathlib import Path

import yaml

from tools.source_readers.cargo_dependencies import dependencies


def permitted_imports():
    rules = yaml.safe_load(Path('.github/projections/awp-boundaries/rules.yaml').read_text())
    return {row['key']: row['imports'] for row in rules['tables']['crates']['rows']}


def violations(files, allowed):
    workspace = tomllib.loads(Path('Cargo.toml').read_text())['workspace']
    if sorted(workspace['members']) != sorted(f'crates/{crate}' for crate in allowed):
        yield 'Cargo.toml: workspace members must match the crate boundary table'
    manifests = {file.crate: file.path for file in files if file.path.name == 'Cargo.toml'}
    for crate in allowed:
        if crate not in manifests:
            yield f'crates/{crate}/Cargo.toml: missing crate manifest'
        else:
            yield from check_manifest(manifests[crate], crate, workspace, allowed)


def check_manifest(path, crate, workspace, allowed):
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
