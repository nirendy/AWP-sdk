from tools.source_readers.display_text import DISPLAY_ISSUE, violations as misplaced_text


def violations(parse, paths, messages):
    for path, node in misplaced_text(parse, paths, messages):
        line, column = node.start_point
        yield f'{path}:{line + 1}:{column + 1}: {DISPLAY_ISSUE}'
