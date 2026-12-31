from collections import Counter

from tools.source_readers.glossary import GLOSSARY, public_types, terms


def violations(sources, path=GLOSSARY):
    available = Counter(public_types(sources))
    try:
        for term, symbol in terms(path):
            if available[symbol] != 1:
                yield f'{term} ({symbol}): expected one public Rust type, found {available[symbol]}'
    except ValueError as error:
        yield f'{path}: {error}'
