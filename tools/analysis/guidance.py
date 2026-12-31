import json
import re
from pathlib import Path

from tools.analysis.rust import PARSER, nodes

APP = 'crates/awp-app/src/'
UI = 'crates/awp-ui/src/'
GUIDE = APP + 'guidance.rs'
COPY = UI + 'guide_copy.rs'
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


def phrases(row, count):
    words = [json.loads(text(t)) for t in row if t.type == 'string_literal']
    if len(words) != count or not all(word.strip() for word in words):
        raise ValueError(f'{text(row[0])}: supply English and Spanish text')
    return words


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
        bound = [f'{modifiers[mods]}+{key}' for mods, key in zip(chords[::2], chords[1::2], strict=True)]
        nav = navigation.get(name, [])
        return {'default': bound + nav, 'vim': bound + [aliases.get(k, k) for k in nav]}
    return effective


def extract(root):
    def parse(path):
        tree = PARSER.parse((Path(root) / path).read_bytes()).root_node
        if tree.has_error:
            raise ValueError(f'{path}: cannot parse Rust')
        return tree

    entities, links = {}, {}

    def add(kind, name, path, node, issue='', **data):
        key = f'{kind}:{name}'
        location = {'kind': 'file', 'source': path, 'location': {'line': node.start_point.row + 1}}
        entities[key] = dict(kind=kind, label=name, evidence=[location], data=dict(name=name, issue=issue, **data))
        return key

    def link(source, kind, target):
        links[f'{source}:{kind}:{target}'] = {'kind': kind, 'from': source, 'to': target}

    copy = parse(COPY)
    literal = rows(copy, 'messages')
    messages = {k: phrases(row, 2) for k, row in literal.items()}
    for method in nodes(copy):
        if method.type != 'function_item' or b'format!' not in method.text:
            continue
        key = text(method.child_by_field_name('name'))
        formats = [text(n) for n in nodes(method) if n.type == 'string_literal']
        args = {tuple(sorted(re.findall(r'\{(\w+)\}', f))) for f in formats}
        if len(args) != 1 or any(not f.strip('" ') for f in formats):
            raise ValueError(f'{COPY}: {key}: use matching named parameters in each translation')
        messages[key] = formats

    guide = parse(GUIDE)
    tour = rows(guide, 'tour')
    lessons = parse(STEPS)
    steps = variants(lessons, 'TutorialStep')
    anchors = variants(lessons, 'Anchor')
    terms = rows(parse(TERMS), 'concepts')
    declarations = parse(COMMANDS)
    commands = rows(declarations, 'commands')
    bindings = binding_details(declarations, parse(UI + 'cursor.rs'), parse(APP + 'keyboard.rs'))
    completed = named(parse(APP + 'tutorial.rs'), 'function_item', 'completes')
    outcomes = {text(n.child_by_field_name('pattern')).removeprefix('TutorialStep::')
                for n in nodes(completed) if n.type == 'match_arm'}
    taught = {kind: {} for kind in ('control', 'term', 'command')}
    for order, (step, row) in enumerate(tour.items(), 1):
        if len(row) != 4 or step not in steps:
            raise ValueError(f'{GUIDE}: invalid route for {step}')
        issue = '' if step in outcomes else 'define a completion rule in Seen::completes'
        source = add('lesson', step, GUIDE, row[0], issue, order=order)
        for kind, group in zip(taught, row[1:], strict=True):
            for value in group.named_children:
                key = text(value)
                link(source, 'teaches', f'{kind}:{key}')
                taught[kind].setdefault(key, set()).add(step)
    for step in steps.keys() - tour.keys():
        add('lesson', step, STEPS, steps[step], 'restore the lesson to tour!')

    labels = set()
    menu = named(declarations, 'function_item', 'workspace_commands')
    visible = set(re.findall(r'Command::(\w+)', text(menu)))
    if not visible or visible - commands.keys():
        raise ValueError(f'{COMMANDS}: workspace menu entries must be declared commands: {sorted(visible - commands.keys())}')
    for name, row in commands.items():
        if len(row) < 5:
            raise ValueError(f'{COMMANDS}: incomplete entry for {name}')
        mode = text(row[1])
        if mode not in ('Reference', 'Essential'):
            raise ValueError(f'{COMMANDS}: classify {name}')
        required = text(row[2])[1:-1] if mode == 'Essential' else None
        offset = 3 if required else 2
        label, keys = row[offset:offset + 2]
        labels.add(text(label))
        issue = ''
        if required and required not in taught['command'].get(name, set()):
            issue = f'add {name} to the {required} lesson in tour!'
        add('command', name, COMMANDS, row[0], issue, coverage=mode, lesson=required, menu=name in visible,
            binding=bindings(name, keys), labels=messages[text(label)], action=''.join(map(text, row[offset + 2:])))
    for name, row in terms.items():
        issue = '' if name in taught['term'] else f'link {name} to a guided lesson in tour!'
        add('term', name, TERMS, row[0], issue, identity=''.join(text(t) for t in row[1:-4]), translations=phrases(row, 4))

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

    for method in ('lesson', 'title'):
        remaining = set(steps)
        for arm in nodes(named(lessons, 'function_item', method)):
            if arm.type != 'match_arm':
                continue
            step = text(arm.child_by_field_name('pattern')).removeprefix('Self::')
            remaining.remove(step)
            keys = re.findall(r'\b\w+\.(\w+)\(\)', text(arm))
            keys = [k for k in keys if k not in ('into', 'to_owned')]
            if not keys:
                raise ValueError(f'{STEPS}: cannot resolve the localized {method} for {step}')
            labels.update(keys)
            entities['lesson:' + step]['data'][method] = {k: messages[k] for k in keys}
        if remaining:
            raise ValueError(f'{STEPS}: missing {method} for {sorted(remaining)}')
    for key in sorted(messages.keys() - labels):
        node = literal[key][0] if key in literal else named(copy, 'function_item', key)
        add('message', key, COPY, node, translations=messages[key])
    for edge in links.values():
        if edge['to'] not in entities:
            raise ValueError(f"{edge['from']}: unknown {edge['to']}")
    return entities, links
