import re
from pathlib import Path
from typing import NamedTuple

LIST = Path('tools/repository_rules/allowed_files.txt')
CRATE_PATH = re.compile(
    r'crates/(awp-[a-z]+)/((?:src|tests|benches)/(?:[a-z0-9_]+/)*[a-z0-9_]+\.rs|Cargo\.toml)'
)
EXAMPLE_PATH = re.compile(
    r'examples/(?:[a-z0-9_/-]+\.(?:awp|md|yaml|json|txt)'
    r'|[a-z0-9_/-]+/\.github/projections/[a-z0-9_-]+/(?:projection\.json|rules(?:\.test)?\.yaml))'
)


class CrateFile(NamedTuple):
    path: Path
    crate: str


def listed():
    return set(LIST.read_text().splitlines())


def regular(path):
    return path.is_file() and not path.is_symlink()


def missing(paths):
    if str(LIST) not in paths or not regular(LIST):
        yield f'{LIST}: required regular project file missing'
        return
    for name in sorted(listed()):
        if name not in paths or not regular(Path(name)):
            yield f'{name}: required regular project file missing'


def crate_of(name, allowed):
    match = CRATE_PATH.fullmatch(name)
    return match[1] if match and match[1] in allowed else None


def unexpected(paths, allowed):
    if Path('.gitignore').read_text().splitlines() != ['/target/', '.DS_Store', '/out/']:
        yield 'Unexpected ignore rule'
    for name in sorted(paths - listed()):
        if not regular(Path(name)):
            yield f'{name}: expected a regular file'
        elif not EXAMPLE_PATH.fullmatch(name) and not crate_of(name, allowed):
            yield f'{name}: unexpected project path'


def crate_files(paths, allowed):
    for name in sorted(paths - listed()):
        crate = crate_of(name, allowed)
        if crate and regular(Path(name)):
            yield CrateFile(Path(name), crate)
