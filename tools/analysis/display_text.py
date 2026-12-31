import json
import re

EN = 'crates/awp-ui/src/en/'
SOURCES = ('crates/awp-app/src/', 'crates/awp-ui/src/', 'crates/awp-spotlight/src/')


def catalog(parse):
    root = parse(EN + 'mod.rs')
    parts = [n.child_by_field_name('name').text.decode() for n in root.named_children if n.type == 'mod_item']
    messages = {}
    for part in ['mod', *parts]:
        path = EN + part + '.rs'
        tree = root if part == 'mod' else parse(path)
        macro = 'tr' if part == 'mod' else 'tr_' + part
        for node in tree.named_children:
            if node.text == b'#[macro_export]' or (part == 'mod' and re.fullmatch(rb'mod \w+;', node.text)):
                continue
            if node.type != 'macro_definition' or node.child_by_field_name('name').text.decode() != macro:
                raise ValueError(f'{path}: keep only the {macro}! English catalog here')
            for rule in node.named_children[1:]:
                key, value = rule.named_children
                name = macro + '!' + key.text.decode()
                literal = value.named_children[0] if value.named_child_count == 1 else None
                if not re.fullmatch(rb'\(\w+\)', key.text) or not literal or literal.type != 'string_literal':
                    raise ValueError(f'{path}: {name}: use one English string per key')
                message = json.loads(literal.text)
                if not message.strip() or name in messages:
                    raise ValueError(f'{path}: {name}: supply a unique key and nonempty English text')
                messages[name] = (message, path, rule)
    return messages


DISPLAY_CALL = re.compile(
    rb'\b(?:\w*(?:label|button|text|hint|heading|link|badge|caption|title|tooltip)|weak|strong|'
    rb'checkbox|collapsing|radio|radio_value|run_native|empty_state|search_field|meta|section_header|token_meter|'
    rb'(?:RichText|Label|Button|Window|Hyperlink|ComboBox)::new)$'
)


def display_argument(node):
    parent = node.parent
    while parent and parent.type not in {'block', 'closure_expression', 'function_item', 'source_file'}:
        if parent.type == 'arguments' and parent.parent.type == 'call_expression':
            function = parent.parent.child_by_field_name('function').text
            if DISPLAY_CALL.search(function):
                return True
        parent = parent.parent
    return False


def display_copy(node):
    literal = node.text.decode()
    content = literal[literal.find('"') + 1:literal.rfind('"')]
    text = re.sub(r'\{[^{}]*\}', '{}', re.sub(r'\\[nrt]', '', content))
    if not any(c.isalpha() for c in text):
        return False
    if display_argument(node):
        return True
    if re.search(r'[^\W\d_][\s,:!?…]+(?:[^\W\d_]|\{)|\}[\s,:!?…]+[^\W\d_]|[^\W\d_]…', text):
        return True
    parent = node.parent
    if parent.type == 'arguments' and parent.parent.type == 'call_expression':
        if parent.parent.child_by_field_name('function').text.endswith(b'.expect'):
            return False
    if parent.type == 'field_expression' and parent.parent.type == 'call_expression':
        owner = parent.parent.parent
        if owner.type == 'let_declaration':
            return True
    if parent.type in {'let_declaration', 'return_expression', 'block', 'field_initializer', 'static_item'}:
        return True
    if parent.type == 'const_item' and text.isalpha():
        return text != parent.child_by_field_name('name').text.decode().lower()
    if parent.type == 'match_arm':
        while parent and parent.type != 'function_item':
            parent = parent.parent
        if not parent or not parent.child_by_field_name('name').text.endswith((b'slug', b'_key')):
            return True
    if parent.type == 'token_tree' and parent.parent.type == 'macro_invocation':
        if parent.parent.child_by_field_name('macro').text in {b'format', b'write', b'writeln', b'concat'}:
            return bool(re.fullmatch(r'[\w\s{}:,!?…]+', text))
    return not text.isascii() or (text[0].isupper() and not re.fullmatch(r'[A-Z]+\.\w+', text))


def production(node):
    if node.type == 'mod_item':
        attr = node.prev_named_sibling
        if attr and re.match(rb'#\[cfg\((?:all\()?test\b', attr.text):
            return
    if node.type in {'string_literal', 'raw_string_literal'}:
        yield node
    for child in node.named_children:
        yield from production(child)


def violations(parse, paths, messages):
    catalogs = {path for _, path, _ in messages.values()}
    for path in sorted(paths):
        if not path.startswith(SOURCES) or not path.endswith('.rs') or path in catalogs:
            continue
        if '/tests/' in path or path.endswith('/tests.rs'):
            continue
        for node in production(parse(path)):
            if display_copy(node):
                yield path, node
