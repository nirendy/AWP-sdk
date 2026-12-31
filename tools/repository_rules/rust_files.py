from pathlib import Path
from typing import NamedTuple

from tree_sitter import Node

from tools.source_readers.rust_syntax import PARSER


class RustFile(NamedTuple):
    path: Path
    crate: str
    root: Node


def parse(file):
    return RustFile(file.path, file.crate, PARSER.parse(file.path.read_bytes()).root_node)
