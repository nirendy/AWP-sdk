use awp_core::{DiffLine, DiffLineKind, compare_lines};

pub fn diff_lines(old: &str, new: &str) -> (Vec<DiffLine>, usize, usize) {
    let lines = compare_lines(old, new);
    let count = |kind| lines.iter().filter(|line| line.kind == kind).count();
    let added = count(DiffLineKind::Added);
    let removed = count(DiffLineKind::Removed);
    (lines, added, removed)
}
