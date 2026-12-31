import argparse
import os
import subprocess
import sys
import tempfile


def violations(paths):
    from . import (
        allowed_files,
        crate_dependencies,
        diagram_sources,
        glossary_terms,
        guidance_rules,
        rust_files,
        rust_source_style,
    )

    missing = list(allowed_files.missing(paths))
    if missing:
        yield from missing
        return
    allowed = crate_dependencies.permitted_imports()
    yield from allowed_files.unexpected(paths, allowed)
    yield from diagram_sources.violations()
    files = list(allowed_files.crate_files(paths, allowed))
    yield from crate_dependencies.violations(files, allowed)
    sources = [rust_files.parse(file) for file in files if file.path.suffix == '.rs']
    yield from guidance_rules.violations(sources)
    yield from rust_source_style.violations(sources)
    yield from glossary_terms.violations(sources)


def main():
    parser = argparse.ArgumentParser(prog='tools.repository_rules')
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--staged', action='store_true', help='check the exact Git index')
    mode.add_argument('--snapshot-files', action='store_true', help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.snapshot_files:
        names = sys.stdin.buffer.read()
    else:
        options = [] if args.staged else ['--others', '--exclude-standard']
        names = subprocess.check_output(['git', 'ls-files', '-z', '--cached', *options])
    if args.staged:
        with tempfile.TemporaryDirectory() as snapshot:
            subprocess.run(['git', 'checkout-index', '--all', f'--prefix={snapshot}/'], check=True)
            return subprocess.run(
                [sys.executable, '-P', '-B', '-m', 'tools.repository_rules', '--snapshot-files'],
                cwd=snapshot, input=names, env={**os.environ, 'PYTHONPATH': snapshot},
            ).returncode
    paths = set(filter(None, names.decode().split('\0')))
    if not args.snapshot_files:
        paths = {name for name in paths if os.path.lexists(name)}
    errors = list(violations(paths))
    if errors:
        return '\n'.join(errors)


if __name__ == '__main__':
    sys.exit(main())
