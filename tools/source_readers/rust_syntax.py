import tree_sitter_rust
from tree_sitter import Language, Parser

PARSER = Parser(Language(tree_sitter_rust.language()))


def nodes(node):
    yield node
    for child in node.named_children:
        yield from nodes(child)


def public(item):
    return any(n.type == 'visibility_modifier' and n.text == b'pub' for n in item.children)


def tokens(node):
    if not node.child_count or node.type in {'string_literal', 'raw_string_literal'}:
        yield node.text
    else:
        for child in node.children:
            yield from tokens(child)


def exports(node, prefix=''):
    group = node.child_by_field_name('list')
    if group:
        module = node.child_by_field_name('path')
        yield from exports(group, prefix + (module.text.decode() + '::' if module else ''))
    elif node.type == 'use_list':
        for child in node.named_children:
            yield from exports(child, prefix)
    else:
        path, _, alias = node.text.decode().partition(' as ')
        yield alias or path.split('::')[-1], prefix + path
