import json
from pathlib import Path

from .allowed_files import listed


def violations():
    allowed = listed()
    for name in ('awp-boundaries', 'awp-guidance'):
        definition = Path('.github/projections') / name / 'projection.json'
        extractor = json.loads(definition.read_text())['extractor']
        for source in extractor['sources']:
            if source not in allowed or not source.startswith(('tools/source_readers/', 'tools/projections/')):
                yield f'{definition}: {source} must belong to source_readers or projections'
