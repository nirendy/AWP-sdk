import re
from pathlib import Path

from tools.source_readers.display_text import DISPLAY_ISSUE, catalog, violations
from tools.source_readers.rust_syntax import PARSER, nodes

APP = 'crates/awp-app/src/'
UI = 'crates/awp-ui/src/'
GUIDE = APP + 'guidance.rs'
COMMANDS = APP + 'commands.rs'
TERMS = UI + 'guide_terms.rs'
STEPS = UI + 'tutorial_steps.rs'


def text(node):
    return node.text.decode()


def named(tree, kind, name):
    def identifier(n):
        if kind == 'macro_invocation':
            return text(n.named_children[0])
        return text(n.child_by_field_name('name'))

    found = [n for n in nodes(tree) if n.type == kind and identifier(n) == name]
    if len(found) != 1:
        raise ValueError(f'expected one {kind} for {name}, found {len(found)}')
    return found[0]


def rows(tree, name):
    body = named(tree, 'macro_invocation', name).named_children[1]
    result = {}
    row = []
    for token in body.children[1:-1]:
        if token.type != ';':
            if token.is_named:
                row.append(token)
            continue
        if not row:
            raise ValueError(f'{name}: empty declaration')
        key = text(row[0])
        if key in result:
            raise ValueError(f'{name}: duplicate {key}')
        result[key] = row
        row = []
    if row or not result:
        raise ValueError(f'{name}: incomplete declaration')
    return result


def variants(tree, name):
    body = named(tree, 'enum_item', name).child_by_field_name('body')
    return {text(v.child_by_field_name('name')): v for v in body.named_children if v.type == 'enum_variant'}


def binding_details(commands, cursor, keyboard):
    modifiers = {}
    for item in commands.named_children:
        if item.type != 'const_item' or text(item.child_by_field_name('type')) != 'Modifiers':
            continue
        value = text(item.child_by_field_name('value'))
        parts = value.replace('Modifiers::', '').replace(')', '').split('.plus(')
        modifiers[text(item.child_by_field_name('name'))] = '+'.join(modifiers.get(p, p) for p in parts)

    def pairs(tree, name):
        items = named(tree, 'const_item', name).child_by_field_name('value')
        return {text(second).split('::')[-1]: text(first).split('::')[-1]
                for first, second in (pair.named_children for pair in items.named_children)}

    keys = pairs(cursor, 'BOUND')
    aliases = pairs(keyboard, 'VIM_KEYS')
    navigation = {}
    for arm in nodes(named(commands, 'function_item', 'keys')):
        if arm.type == 'match_arm' and text(arm).startswith('Command::'):
            command = text(arm.child_by_field_name('pattern')).removeprefix('Command::')
            names = re.findall(r'NavKey::(\w+)', text(arm.child_by_field_name('value')))
            if not names:
                raise ValueError(f'{COMMANDS}: cannot read navigation for {command}')
            navigation[command] = [keys[name] for name in names]

    def effective(name, group):
        chords = [text(t) for t in group.named_children]
        bound = []
        for mods, key in zip(chords[::2], chords[1::2], strict=True):
            prefix = modifiers[mods]
            bound.append(key if prefix == 'NONE' else f'{prefix}+{key}')
        nav = navigation.get(name, [])
        return {'default': bound + nav, 'vim': bound + nav + [aliases[k] for k in nav if k in aliases]}

    claimed = {key for held in navigation.values() for key in held}
    free = [key for key in keys.values() if key not in claimed]
    reserved = {'default': free, 'vim': free + [aliases[k] for k in free if k in aliases]}
    return effective, reserved, set(keys.values()) | set(aliases) | set(aliases.values())


def menu_commands(declarations):
    menu = named(declarations, 'function_item', 'workspace_commands')
    array, = (n for n in nodes(menu) if n.type == 'array_expression')
    result = set()
    for entry in array.named_children:
        command, _ = entry.named_children
        if entry.type != 'tuple_expression' or not re.fullmatch(r'Command::\w+', text(command)):
            raise ValueError(f'{COMMANDS}: expected a command and icon in workspace_commands')
        result.add(text(command).removeprefix('Command::'))
    return result


def dispatch_paths(declarations, menu):
    resolve = named(declarations, 'function_item', 'resolve')
    modes = set()
    for arm in nodes(resolve):
        if arm.type != 'match_arm' or 'Action::Tab(' not in text(arm.child_by_field_name('value')):
            continue
        modes.update(re.findall(r'Command::(PreviousMode|Mode)\b', text(arm.child_by_field_name('pattern'))))
    arrows = named(menu, 'function_item', 'arrows')
    local = any(n.type == 'scoped_identifier' and text(n) == 'Command::Add' for n in nodes(arrows))

    def classify(name, action, binding, in_menu):
        if re.fullmatch(r'Some\(Action::\w+(?:\(.*\))?\)', action, re.S):
            return 'menu' if in_menu and not binding else 'global'
        if action == 'None' and not in_menu:
            if name in modes:
                return 'mode-cycle'
            if name in {'Move', 'Peek', 'Open'} and binding:
                return 'navigation'
            if name == 'Add' and local:
                return 'local'
        return None
    return classify


def check_chords(entities, reserved):
    used = {(preset, frozenset(), key): {'name': f'{key} navigation'}
            for preset, keys in reserved.items() for key in keys}
    for item in entities.values():
        if item['kind'] != 'command':
            continue
        data = item['data']
        for preset, chords in data['binding'].items():
            for chord in chords:
                *mods, key = chord.split('+')
                physical = frozenset('CTRL' if m == 'COMMAND' else m for m in mods)
                identity = preset, physical, key
                previous = used.get(identity)
                if previous is None:
                    used[identity] = data
                elif previous is data:
                    data['issue'] = f'duplicate binding {chord} in {preset}'
                else:
                    for owner, other in [(previous, data), (data, previous)]:
                        owner['issue'] = f"binding collision with {other['name']} on {chord} in {preset}"


def completes(arm):
    value = arm.child_by_field_name('value')
    while value.type in {'block', 'parenthesized_expression', 'expression_statement', 'return_expression'}:
        if not value.named_children:
            return False
        value = value.named_children[-1]
    return value.text != b'false'


def extract(root, paths):
    def parse(path):
        source = Path(root) / path
        if source.is_symlink():
            raise ValueError(f'{path}: expected a regular file')
        tree = PARSER.parse(source.read_bytes()).root_node
        if tree.has_error:
            raise ValueError(f'{path}: cannot parse Rust')
        return tree

    messages = catalog(parse)
    entities, links = guidance(parse, messages)
    for path, node in violations(parse, paths, messages):
        at = f'{path}:{node.start_point.row + 1}:{node.start_point.column + 1}'
        entities[f'display-text:{at}'] = entity('display-text', at, path, node, DISPLAY_ISSUE)
    return entities, links


def entity(kind, name, path, node, issue='', **data):
    location = {'kind': 'file', 'source': path, 'location': {'line': node.start_point.row + 1}}
    return dict(kind=kind, label=name, evidence=[location], data=dict(name=name, issue=issue, **data))


def guidance(parse, messages):
    entities, links = {}, {}

    def add(kind, name, path, node, issue='', **data):
        key = f'{kind}:{name}'
        entities[key] = entity(kind, name, path, node, issue, **data)
        return key

    def link(source, kind, target):
        links[f'{source}:{kind}:{target}'] = {'kind': kind, 'from': source, 'to': target}

    labels = set()

    def message(name):
        if name not in messages:
            raise ValueError(f'{name}: define the English message in awp-ui/src/en/')
        labels.add(name)
        return messages[name][0]

    guide = parse(GUIDE)
    tour = rows(guide, 'tour')
    lessons = parse(STEPS)
    steps = variants(lessons, 'TutorialStep')
    anchors = variants(lessons, 'Anchor')
    terms = rows(parse(TERMS), 'concepts')
    declarations = parse(COMMANDS)
    commands = rows(declarations, 'commands')
    bindings, reserved, navigation = binding_details(declarations, parse(UI + 'cursor.rs'), parse(APP + 'keyboard.rs'))
    completed = named(parse(APP + 'tutorial.rs'), 'function_item', 'completes')
    outcomes = {text(n.child_by_field_name('pattern')).removeprefix('TutorialStep::')
                for n in nodes(completed) if n.type == 'match_arm' and completes(n)}
    taught = {kind: {} for kind in ('control', 'command')}
    for order, (step, row) in enumerate(tour.items(), 1):
        if len(row) != 3 or step not in steps:
            raise ValueError(f'{GUIDE}: invalid route for {step}')
        issue = '' if step in outcomes else 'define a completion rule in Seen::completes'
        source = add('lesson', step, GUIDE, row[0], issue, order=order)
        for kind, group in zip(taught, row[1:], strict=True):
            for value in group.named_children:
                key = text(value)
                if step in taught[kind].get(key, set()):
                    entities[source]['data']['issue'] = f'duplicate {kind} {key} in tour!'
                link(source, 'teaches', f'{kind}:{key}')
                taught[kind].setdefault(key, set()).add(step)
    for step in steps.keys() - tour.keys():
        add('lesson', step, STEPS, steps[step], 'restore the lesson to tour!')

    visible = menu_commands(declarations)
    dispatch = dispatch_paths(declarations, parse(APP + 'views/menu.rs'))
    if not visible or visible - commands.keys():
        raise ValueError(f'{COMMANDS}: workspace menu entries must be declared commands: {sorted(visible - commands.keys())}')
    for name, row in commands.items():
        if len(row) < 6:
            raise ValueError(f'{COMMANDS}: incomplete entry for {name}')
        mode = text(row[1])
        if mode not in ('Reference', 'Essential'):
            raise ValueError(f'{COMMANDS}: classify {name}')
        required = text(row[2])[1:-1] if mode == 'Essential' else None
        offset = 3 if required else 2
        macro, label, keys = row[offset:offset + 3]
        name_key = text(macro) + '!' + text(label)
        issue = ''
        if required and required not in taught['command'].get(name, set()):
            issue = f'add {name} to the {required} lesson in tour!'
        binding = bindings(name, keys)
        action = ''.join(map(text, row[offset + 3:]))
        path = dispatch(name, action, binding['default'], name in visible)
        if not path:
            issue = 'define a command dispatch path'
        elif not binding['default'] and name not in visible:
            issue = 'provide a binding or a workspace menu entry'
        add('command', name, COMMANDS, row[0], issue, coverage=mode, lesson=required, menu=name in visible,
            binding=binding, label=message(name_key), action=action, dispatch=path)
    check_chords(entities, reserved)
    page_commands = named(declarations, 'const_item', 'PAGE').child_by_field_name('value')
    paging = [text(cmd).removeprefix('Self::') for cmd in page_commands.named_children]
    pages = set()
    for name in paging:
        data = entities['command:' + name]['data']
        data['dispatch'] = 'page'
        keys = data['binding']['default']
        if len(keys) != 1 or keys[0] in pages:
            data['issue'] = 'choose one distinct tutorial page shortcut'
        elif keys[0].split('+')[-1] in navigation:
            data['issue'] = f'{keys[0]} conflicts with app navigation; choose an unused key'
        else:
            pages.add(keys[0])
    for name in commands.keys() - set(paging):
        data = entities['command:' + name]['data']
        for key in data['binding']['default'] + data['binding']['vim']:
            if any(key.split('+')[-1] == chord.split('+')[-1] for chord in pages):
                data['issue'] = f'{key} conflicts with tutorial paging; choose an unused key'

    definitions = {key for key in messages if key.startswith('tr_tutorial!(define_')}
    vocabulary = {}
    for name, row in terms.items():
        macro, label, definition = row[-3:]
        title = message(text(macro) + '!' + text(label))
        key = f'tr_tutorial!({text(definition)})'
        meaning = message(key)
        if key not in definitions or not re.fullmatch('[A-Za-z]+', title):
            raise ValueError(f'{TERMS}: give {name} a distinct define_ key and a single English word')
        definitions.remove(key)
        for word in (title.lower(), title.lower() + 's'):
            if word in vocabulary:
                raise ValueError(f'{TERMS}: {name} and {vocabulary[word]} both match {word}')
            vocabulary[word] = name
        add('term', name, TERMS, row[0], identity=''.join(text(t) for t in row[1:-3]),
            label=title, definition=meaning)
    if definitions:
        raise ValueError(f'{TERMS}: register unused glossary definitions in concepts!: {sorted(definitions)}')

    producers = {}
    for path in ['app.rs', 'views/sidebar.rs', 'views/workbench.rs', 'views/title_bar.rs', 'views/view_as.rs']:
        for call in nodes(parse(APP + path)):
            if call.type == 'call_expression' and text(call.child_by_field_name('function')).endswith('.mark'):
                argument = call.child_by_field_name('arguments').named_children[0]
                if text(argument).startswith('Anchor::'):
                    producers[text(argument).split('::')[1]] = (APP + path, call)
    for key in taught['control']:
        issue = '' if key in producers else f'mark {key} on a live widget response'
        path, node = producers.get(key, (STEPS, anchors[key]))
        add('control', key, path, node, issue)

    places = parse(APP + 'place.rs')
    sections = variants(places, 'Section')
    menus = named(places, 'function_item', 'sections')
    listed = set(re.findall(r'Section::(\w+)', text(menus)))
    classification = named(guide, 'function_item', 'section_guide')
    for arm in nodes(classification):
        if arm.type != 'match_arm':
            continue
        target = re.search(r'Some\((\w+)\)', text(arm.child_by_field_name('value')))
        for name in re.findall(r'Section::(\w+)', text(arm.child_by_field_name('pattern'))):
            issue = '' if name in listed else 'include section in Place::sections'
            key = add('section', name, GUIDE, arm, issue, coverage='Essential' if target else 'Reference')
            if target:
                link(key, 'guided-by', 'lesson:' + target[1])
            sections.pop(name)
    if sections:
        raise ValueError(f'{GUIDE}: classify sections explicitly: {sorted(sections)}')

    def mentions(line):
        for word in re.findall(r'\w+', re.sub(r'\{[^{}]*\}', ' ', line)):
            if term := vocabulary.get(word.lower()):
                yield term

    explained = set()
    for method in ('lesson', 'title'):
        remaining = set(steps)
        for arm in nodes(named(lessons, 'function_item', method)):
            if arm.type != 'match_arm':
                continue
            step = text(arm.child_by_field_name('pattern')).removeprefix('Self::')
            remaining.remove(step)
            keys = re.findall(r'\btr(?:_\w+)?!\(\w+\)', text(arm))
            if not keys:
                raise ValueError(f'{STEPS}: cannot resolve the English {method} for {step}')
            copy = {k: message(k) for k in keys}
            entities['lesson:' + step]['data'][method] = copy
            if step not in tour:
                continue
            fields = {'title': arm} if method == 'title' else {
                text(n.child_by_field_name('field')): n for n in nodes(arm) if n.type == 'field_initializer'}
            for field, item in fields.items():
                if field not in ('title', 'what', 'notes', 'click'):
                    continue
                for key in re.findall(r'\btr(?:_\w+)?!\(\w+\)', text(item)):
                    for term in mentions(copy[key]):
                        link('lesson:' + step, 'teaches', 'term:' + term)
                        if field in ('what', 'notes') and key.startswith('tr_tutorial!'):
                            explained.add(term)
        if remaining:
            raise ValueError(f'{STEPS}: missing {method} for {sorted(remaining)}')
    for name in terms.keys() - explained:
        entities['term:' + name]['data']['issue'] = f'use {name} in the explanation or notes of a reachable lesson'
    for key, (value, path, node) in messages.items():
        if key.startswith('tr_tutorial!') and key not in labels:
            add('message', key, path, node, english=value)
    for edge in links.values():
        if edge['to'] not in entities:
            raise ValueError(f"{edge['from']}: unknown {edge['to']}")
    return entities, links
