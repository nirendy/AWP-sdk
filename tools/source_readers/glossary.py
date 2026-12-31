import re
import tomllib
from pathlib import Path

from .rust_syntax import exports, public

GLOSSARY = Path('tools/source_readers/glossary.toml')
TYPES = {'struct_item', 'enum_item', 'type_item'}
TEST_CFG = re.compile(rb'#\[cfg\((?:all\()?test\b')


def test_only(item):
    sibling = item.prev_named_sibling
    while sibling and sibling.type == 'attribute_item':
        if TEST_CFG.match(sibling.text):
            return True
        sibling = sibling.prev_named_sibling
    return False


def terms(path=GLOSSARY):
    model = tomllib.loads(path.read_text())
    if not model:
        raise ValueError(f'{path}: expected glossary terms')
    seen = set()
    for term, spec in model.items():
        if not isinstance(spec, dict) or spec.keys() != {'public'}:
            raise ValueError(f'{term}: expected public type bindings')
        paths = spec['public']
        if not isinstance(paths, list) or not paths or not all(isinstance(p, str) and p for p in paths):
            raise ValueError(f'{term}: expected a nonempty list of public type paths')
        for symbol in paths:
            if symbol in seen:
                raise ValueError(f'{term}: duplicate binding {symbol}')
            seen.add(symbol)
            yield term, symbol


def collect_modules(root, source_path, directory, roots, mod_path, modules):
    own_types = {}
    reexports = []
    pub_children = set()
    for item in root.named_children:
        if test_only(item):
            continue
        if item.type in TYPES and public(item):
            name = item.child_by_field_name('name').text.decode()
            own_types.setdefault(name, set()).add((source_path, name))
        elif item.type == 'mod_item':
            name = item.child_by_field_name('name').text.decode()
            body = item.child_by_field_name('body')
            if body:
                child, child_file, child_dir = body, source_path, directory / name
            elif (candidate := directory / f'{name}.rs') in roots:
                child, child_file, child_dir = roots[candidate], candidate, directory / name
            elif (candidate := directory / name / 'mod.rs') in roots:
                child, child_file, child_dir = roots[candidate], candidate, directory / name
            else:
                continue
            if public(item):
                pub_children.add(name)
            collect_modules(child, child_file, child_dir, roots, (*mod_path, name), modules)
        elif item.type == 'use_declaration' and public(item):
            reexports.extend(exports(item.child_by_field_name('argument')))
    modules[mod_path] = {'types': own_types, 'reexports': reexports, 'pub_children': pub_children}


def resolve_module_path(current, segments):
    if not segments:
        return None
    if segments[0] == 'crate':
        return tuple(segments[1:])
    if segments[0] == 'self':
        return current + tuple(segments[1:])
    if segments[0] == 'super':
        pos = list(current)
        i = 0
        while i < len(segments) and segments[i] == 'super':
            if not pos:
                return None
            pos.pop()
            i += 1
        return tuple(pos) + tuple(segments[i:])
    if (current + (segments[0],)) in _CURRENT_MODULES:
        return current + tuple(segments)
    return tuple(segments)


_CURRENT_MODULES = {}


def public_types(sources):
    roots = {source.path: source.root for source in sources}
    for source in sources:
        if source.path != Path('crates') / source.crate / 'src/lib.rs':
            continue
        crate = source.crate.replace('-', '_')
        modules = {}
        collect_modules(source.root, source.path, source.path.parent, roots, (), modules)
        global _CURRENT_MODULES
        _CURRENT_MODULES = modules
        try:
            changed = True
            while changed:
                changed = False
                for mod_path, info in modules.items():
                    types = info['types']
                    for alias, origin in info['reexports']:
                        parts = origin.split('::')
                        target_mod = resolve_module_path(mod_path, parts[:-1])
                        target = modules.get(target_mod) if target_mod is not None else None
                        if not target:
                            continue
                        leaf = parts[-1]
                        if leaf == '*':
                            for name, ids in target['types'].items():
                                bucket = types.setdefault(name, set())
                                before = len(bucket)
                                bucket.update(ids)
                                changed |= len(bucket) != before
                        elif leaf in target['types']:
                            bucket = types.setdefault(alias, set())
                            before = len(bucket)
                            bucket.update(target['types'][leaf])
                            changed |= len(bucket) != before
        finally:
            _CURRENT_MODULES = {}
        emitted = []
        pending = [()]
        visited = set()
        while pending:
            mod_path = pending.pop()
            if mod_path in visited:
                continue
            visited.add(mod_path)
            info = modules[mod_path]
            prefix = '::'.join((crate, *mod_path))
            for name, ids in sorted(info['types'].items()):
                for _ in ids:
                    emitted.append(f'{prefix}::{name}')
            for child in sorted(info['pub_children']):
                if (*mod_path, child) in modules:
                    pending.append((*mod_path, child))
        yield from emitted
