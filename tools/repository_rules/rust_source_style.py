import re

from tools.source_readers.rust_syntax import nodes, public, tokens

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


def violations(sources):
    bodies = {}
    for source in sources:
        yield from check_source(source, bodies)


def check_source(source, bodies):
    path, crate, root = source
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
