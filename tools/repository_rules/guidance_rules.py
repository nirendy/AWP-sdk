from tools.source_readers.display_text import catalog
from tools.source_readers.guidance import guidance

from . import display_text_location


def violations(sources):
    trees = {str(source.path): source.root for source in sources}

    def parse(path):
        if path not in trees:
            raise ValueError(f'{path}: required source missing')
        if trees[path].has_error:
            raise ValueError(f'{path}: cannot parse Rust')
        return trees[path]

    try:
        messages = catalog(parse)
        yield from display_text_location.violations(parse, trees, messages)
        entities, _ = guidance(parse, messages)
    except (ValueError, KeyError, OSError) as error:
        yield f'Cannot extract Studio guidance: {error}'
        return
    for item in entities.values():
        if issue := item['data']['issue']:
            evidence = item['evidence'][0]
            location = f"{evidence['source']}:{evidence['location']['line']}"
            yield f"{location}: {item['label']}: {issue}"
