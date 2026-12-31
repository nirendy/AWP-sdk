import re

from tools.source_readers.rust_syntax import nodes

DISPLAY_ISSUE = 'put display text in awp-ui/src/en/ and use tr!(key) or its feature macro'
EN = 'crates/awp-ui/src/en/'
SOURCES = ('crates/awp-app/src/', 'crates/awp-ui/src/', 'crates/awp-spotlight/src/')


ESCAPES = {'n': '\n', 'r': '\r', 't': '\t', '0': '\0', '\\': '\\', "'": "'", '"': '"'}
ESCAPE = re.compile(r'\\(x[0-7][a-fA-F0-9]|u\{(?:[a-fA-F0-9]_*){1,6}\}|\n[ \t\n\r]*|.|\Z)')


def rust_string(literal):
    def decode(match):
        value = match[1]
        if value.startswith('\n'):
            return ''
        if value in ESCAPES:
            return ESCAPES[value]
        if value.startswith('x') and len(value) == 3:
            return chr(int(value[1:], 16))
        if value.startswith('u{'):
            code = int(value[2:-1].replace('_', ''), 16)
            if code <= 0x10ffff and not 0xd800 <= code <= 0xdfff:
                return chr(code)
        raise ValueError(f'invalid Rust string escape: {match[0]!r}')

    value = literal.decode().replace('\r\n', '\n')
    if not value.startswith('"') or not value.endswith('"') or '\r' in value:
        raise ValueError('expected a Rust string literal')
    return ESCAPE.sub(decode, value[1:-1])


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
                message = rust_string(literal.text)
                if not message.strip() or name in messages:
                    raise ValueError(f'{path}: {name}: supply a unique key and nonempty English text')
                messages[name] = (message, path, rule)
    return messages


DISPLAY_CALL = re.compile(
    rb'\b(?:\w*(?:label|button|text|hint|heading|link|badge|caption|title|tooltip)|weak|strong|'
    rb'checkbox|collapsing|radio|radio_value|run_native|empty_state|search_field|meta|section_header|token_meter|'
    rb'(?:RichText|Label|Button|Window|Hyperlink|ComboBox)::new)$'
)


DISPLAY_POSITIONS = {
    b'radio_value': {2}, b'selectable_value': {2}, b'radio': {1}, b'checkbox': {1},
    b'selectable_label': {1}, b'colored_label': {1}, b'hyperlink_to': {0},
    b'empty_state': {2, 3}, b'search_field': {2}, b'section_header': {2},
    b'token_meter': {1}, b'pill_button': {2}, b'ComboBox::new': {1},
    b'badge': {1}, b'caption': {1}, b'run_native': {0}, b'text': {2},
}


def argument_role(function, index):
    name = function.split(b'.')[-1].removeprefix(b'egui::')
    if name in DISPLAY_POSITIONS:
        return index in DISPLAY_POSITIONS[name]
    if name in {b'expect', b'get', b'get_mut'} or name.endswith((b'Id::new', b'Id::unique', b'Path::new', b'PathBuf::from')):
        return False
    if DISPLAY_CALL.search(function):
        method = b'.' in function or b'::' in name
        first = name in {b'meta', b'label', b'button', b'heading', b'weak', b'strong'}
        return index == (0 if method or first else 1)
    return None


def local_role(declaration):
    name = declaration.child_by_field_name('pattern')
    if name.type != 'identifier':
        return None
    if name.text in {b'path', b'id', b'key'} or name.text.endswith((b'_key', b'_id', b'_path')):
        return False
    role = None
    statement = declaration.next_named_sibling
    while statement:
        for use in nodes(statement):
            if use.type == 'identifier' and use.text == name.text:
                use_role = display_argument(use, follow_local=False)
                if use_role is not None:
                    role = use_role
                    if role:
                        return True
        if statement.type == 'let_declaration' and statement.child_by_field_name('pattern').text == name.text:
            break
        statement = statement.next_named_sibling
    return role


def display_argument(node, follow_local=True):
    while parent := node.parent:
        if parent.type in {'closure_expression', 'function_item', 'source_file'}:
            break
        if parent.type == 'arguments' and parent.parent.type == 'call_expression':
            function = parent.parent.child_by_field_name('function').text
            return argument_role(function, parent.named_children.index(node))
        if parent.type == 'token_tree' and parent.text.startswith(b'('):
            function = parent.prev_sibling
            if function and function.type == 'identifier':
                index = sum(t.type == ',' for t in parent.children if t.end_byte <= node.start_byte)
                name = function.text
                separator = function.prev_sibling
                if separator and separator.type == '::' and separator.prev_sibling:
                    name = separator.prev_sibling.text + b'::' + name
                role = argument_role(name, index)
                if role is not None:
                    return role
        if parent.type == 'let_declaration':
            return local_role(parent) if follow_local else None
        if parent.type == 'block' and node != parent.named_children[-1]:
            break
        if parent.type in {'match_pattern', 'or_pattern'}:
            return False
        if parent.type == 'if_expression' and node == parent.child_by_field_name('condition'):
            return False
        node = parent
    return None


FORMATTERS = {b'format', b'format_args', b'write', b'writeln', b'print', b'println', b'eprint', b'eprintln'}


def format_string(node):
    arguments = node.parent
    bang = arguments.prev_sibling if arguments.type == 'token_tree' else None
    if not bang or bang.type != '!' or bang.prev_sibling.text.split(b'::')[-1] not in FORMATTERS:
        return False
    literals = (n for n in arguments.children if n.type in {'string_literal', 'raw_string_literal'})
    return next(literals) == node


def display_copy(node):
    literal = node.text.decode()
    content = rust_string(node.text) if literal.startswith('"') else literal[literal.find('"') + 1:literal.rfind('"')]
    text = re.sub(r'[\n\r\t]', '', content)
    if format_string(node):
        text = re.sub(r'(\{\{|\}\})|\{[^{}]*\}', lambda match: match[1][0] if match[1] else '{}', text)
    if not any(c.isalpha() for c in text):
        return False
    role = display_argument(node)
    if role is not None:
        return role
    if re.search(r'[^\W\d_][\s,:!?…]+(?:[^\W\d_]|\{)|\}[\s,:!?…]+[^\W\d_]|[^\W\d_]…', text):
        return True
    parent = node.parent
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
