use awp_core::{DiffLine, DiffLineKind};

pub fn diff_lines(old: &str, new: &str) -> (Vec<DiffLine>, usize, usize) {
    let old: Vec<_> = old.split_inclusive('\n').collect();
    let new: Vec<_> = new.split_inclusive('\n').collect();
    let mut changes = Vec::new();
    compare(&old, &new, &mut changes);
    let added = changes.len() - old.len();
    let removed = changes.len() - new.len();
    (changes, added, removed)
}

fn append(out: &mut Vec<DiffLine>, lines: &[&str], kind: DiffLineKind) {
    out.extend(lines.iter().map(|text| DiffLine {
        kind,
        text: text.trim_end_matches(['\n', '\r']).to_owned(),
    }));
}

fn compare(old: &[&str], new: &[&str], out: &mut Vec<DiffLine>) {
    let same = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    append(out, &old[..same], DiffLineKind::Context);
    let (old, new) = (&old[same..], &new[same..]);
    let suffix = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let (old, tail) = old.split_at(old.len() - suffix);
    let new = &new[..new.len() - suffix];
    if old.is_empty() || new.is_empty() || old.len().saturating_mul(new.len()) > 1_000_000 {
        append(out, old, DiffLineKind::Removed);
        append(out, new, DiffLineKind::Added);
    } else if old.len() == 1 {
        if let Some(index) = new.iter().position(|line| line == &old[0]) {
            append(out, &new[..index], DiffLineKind::Added);
            append(out, old, DiffLineKind::Context);
            append(out, &new[index + 1..], DiffLineKind::Added);
        } else {
            append(out, old, DiffLineKind::Removed);
            append(out, new, DiffLineKind::Added);
        }
    } else {
        let mid = old.len() / 2;
        let split = midpoint(old, new, mid);
        compare(&old[..mid], &new[..split], out);
        compare(&old[mid..], &new[split..], out);
    }
    append(out, tail, DiffLineKind::Context);
}

fn midpoint(old: &[&str], new: &[&str], mid: usize) -> usize {
    let left = lengths(old[..mid].iter(), new.iter());
    let right = lengths(old[mid..].iter().rev(), new.iter().rev());
    (0..=new.len())
        .rev()
        .max_by_key(|&i| left[i] + right[new.len() - i])
        .unwrap_or_default()
}

fn lengths<'a, 'b>(
    old: impl Iterator<Item = &'a &'a str>,
    new: impl ExactSizeIterator<Item = &'b &'b str> + Clone,
) -> Vec<usize> {
    let mut row = vec![0; new.len() + 1];
    for line in old {
        let mut diagonal = 0;
        for (i, candidate) in new.clone().enumerate() {
            let length = if line == candidate {
                diagonal + 1
            } else {
                row[i].max(row[i + 1])
            };
            diagonal = std::mem::replace(&mut row[i + 1], length);
        }
    }
    row
}
