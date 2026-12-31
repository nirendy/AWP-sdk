use super::{AppliedFilePatch, parse};
use similar::TextDiff;
use std::ops::Range;

pub struct PatchEdit {
    patch: String,
    section: Range<usize>,
    header: String,
    pub file: AppliedFilePatch,
}

impl PatchEdit {
    pub fn new(patch: &str, saved: &str, file: AppliedFilePatch) -> Option<Self> {
        if file.failed_hunks != 0 {
            return None;
        }
        let removed = !super::patch_target_paths(patch).contains(&file.path);
        let template = if removed { saved } else { patch };
        let mut matches = parse(template)
            .into_iter()
            .filter(|(path, hunks)| *path == file.path && !hunks.is_empty());
        let (_, hunks) = matches.next()?;
        if matches.next().is_some() {
            return None;
        }
        let start = hunks.first()?.bytes.start;
        let end = hunks.last()?.bytes.end;
        if hunks
            .windows(2)
            .any(|pair| pair[0].bytes.end != pair[1].bytes.start)
        {
            return None;
        }
        let prefix = &template[..start];
        let mut lines = prefix.split_inclusive('\n').rev();
        let right = lines.next()?;
        let left = lines.next()?;
        if !right.starts_with("+++ ")
            || right.starts_with("+++ /dev/null")
            || !left.starts_with("--- ")
        {
            return None;
        }
        let mut offset = start - left.len() - right.len();
        let mut header = String::new();
        for line in lines {
            if line.starts_with("diff --git ") {
                offset -= line.len();
                header.insert_str(0, line);
                break;
            }
            if !line.starts_with("index ") && !line.starts_with("new file mode ") {
                break;
            }
            offset -= line.len();
            if line.starts_with("new file mode ") {
                header.push_str(line);
            }
        }
        header.push_str(left);
        header.push_str(right);
        let section = if removed {
            patch.len()..patch.len()
        } else {
            offset..end
        };
        Some(Self {
            patch: patch.to_owned(),
            section,
            header,
            file,
        })
    }

    pub fn derive(&self, edited: &str) -> String {
        let mut output = self.patch[..self.section.start].to_owned();
        if edited != self.file.before_selected {
            output.push_str(&self.header);
            let diff = TextDiff::from_lines(self.file.before_selected.as_str(), edited);
            output.push_str(&diff.unified_diff().to_string());
        }
        output.push_str(&self.patch[self.section.end..]);
        output
    }
}
