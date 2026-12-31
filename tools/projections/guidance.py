from projections import fail, request, result
from tools.source_readers.guidance import extract

if not request.subject_exists('crates/awp-app/src/guidance.rs') and not request.subject_exists('crates/awp-app/src/commands.rs'):
    result(schema='architecture/v0')
else:
    try:
        entities, links = extract(request.root, request.files())
    except (ValueError, KeyError, OSError) as error:
        fail(f'Cannot extract Studio guidance: {error}')
    result(entities, links, schema='architecture/v0')
