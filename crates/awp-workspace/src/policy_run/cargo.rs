use super::repository::{Globs, Repository, line_at, violation};
use awp_core::PolicyViolation;
use std::collections::BTreeMap;
use toml_edit::{Document, Item, TableLike};

const SECTIONS: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

pub(super) struct Dependency {
    pub package: String,
    pub is_member: bool,
    pub is_inherited: bool,
    pub line: Option<usize>,
}

pub(super) struct Package {
    pub name: String,
    pub library: String,
    pub root: String,
    pub file: String,
    pub has_shared_lints: bool,
    pub dependencies: Vec<Dependency>,
}

#[derive(Default)]
pub(super) struct Packages {
    pub members: Vec<Package>,
    pub problems: Vec<PolicyViolation>,
}

struct Manifest {
    file: String,
    folder: String,
    text: String,
    document: Document<String>,
}

impl Manifest {
    fn read(repository: &Repository, folder: &str) -> Result<Self, PolicyViolation> {
        let file = join(folder, "Cargo.toml").unwrap_or_default();
        let text = repository.text(&file)?;
        let document = Document::parse(text.clone()).map_err(|error| {
            let line = error.span().map(|span| line_at(&text, span.start));
            violation(error.message().to_owned(), &file, line)
        })?;
        Ok(Self {
            file,
            folder: folder.to_owned(),
            text,
            document,
        })
    }

    fn table(&self, keys: &[&str]) -> Option<&dyn TableLike> {
        let mut table: &dyn TableLike = self.document.as_table();
        for key in keys {
            table = table.get(key)?.as_table_like()?;
        }
        Some(table)
    }

    fn text(&self, keys: &[&str], name: &str) -> Option<&str> {
        self.table(keys)?.get(name)?.as_str()
    }

    fn patterns(&self, name: &str) -> Vec<String> {
        let list = self.table(&["workspace"]).and_then(|table| table.get(name));
        let list = list.and_then(Item::as_array);
        let items = list.into_iter().flat_map(|list| list.iter());
        items
            .filter_map(|item| item.as_str().map(str::to_owned))
            .collect()
    }

    fn sections(&self) -> Vec<&dyn TableLike> {
        let targets = self.table(&["target"]).into_iter();
        let targets = targets.flat_map(|targets| targets.iter());
        let targets = targets.filter_map(|(_, target)| target.as_table_like());
        std::iter::once(self.document.as_table() as &dyn TableLike)
            .chain(targets)
            .flat_map(|group| SECTIONS.map(|section| group.get(section)?.as_table_like()))
            .flatten()
            .collect()
    }
}

pub(super) fn join(folder: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

pub(super) fn folder_of(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(folder, _)| folder)
}

struct Declared {
    name: String,
    folder: Option<String>,
    is_inherited: bool,
    line: Option<usize>,
}

fn declared(manifest: &Manifest, root: &Manifest) -> Vec<Declared> {
    let mut found = Vec::new();
    for section in manifest.sections() {
        for (key, item) in section.iter() {
            let field = |item: &Item, name: &str| {
                let value = item.as_table_like()?.get(name)?;
                value.as_str().map(str::to_owned)
            };
            let is_inherited = item
                .as_table_like()
                .and_then(|table| table.get("workspace")?.as_bool())
                .unwrap_or_default();
            let shared = root.table(&["workspace", "dependencies"]);
            let shared = shared.and_then(|table| table.get(key));
            let (item, base) = match shared.filter(|_| is_inherited) {
                Some(shared) => (shared, &root.folder),
                None => (item, &manifest.folder),
            };
            let span = section.get_key_value(key).and_then(|(key, _)| key.span());
            found.push(Declared {
                name: field(item, "package").unwrap_or_else(|| key.to_owned()),
                folder: field(item, "path").and_then(|path| join(base, &path)),
                is_inherited,
                line: span.map(|span| line_at(&manifest.text, span.start)),
            });
        }
    }
    found
}

impl Packages {
    pub fn read(repository: &Repository) -> Option<Self> {
        if !repository.holds("Cargo.toml") {
            return None;
        }
        let mut packages = Self::default();
        let root = match Manifest::read(repository, "") {
            Ok(root) => root,
            Err(problem) => {
                packages.problems.push(problem);
                return Some(packages);
            }
        };
        let globs = [root.patterns("members"), root.patterns("exclude")].map(|p| Globs::new(&p));
        let [members, exclude] = match globs {
            [Ok(members), Ok(exclude)] => [members, exclude],
            [Err(error), _] | [_, Err(error)] => {
                let problem = violation(error, &root.file, None);
                packages.problems.push(problem);
                return Some(packages);
            }
        };
        let is_excluded = |folder: &str| !exclude.is_empty() && exclude.covers(folder);
        let manifests = repository
            .paths()
            .filter(|path| path.rsplit('/').next() == Some("Cargo.toml"));
        let mut pending: Vec<String> = manifests
            .map(folder_of)
            .filter(|folder| folder.is_empty() || (members.matches(folder) && !is_excluded(folder)))
            .map(str::to_owned)
            .collect();
        let folders: Vec<_> = pending.iter().map(String::as_str).collect();
        for pattern in members.unmatched(&folders) {
            let message = format!("No crate matches the workspace member {pattern}");
            packages.problems.push(violation(message, &root.file, None));
        }
        let mut known: BTreeMap<String, Manifest> = BTreeMap::new();
        while let Some(folder) = pending.pop() {
            if known.contains_key(&folder) {
                continue;
            }
            match Manifest::read(repository, &folder) {
                Ok(manifest) => {
                    let linked = declared(&manifest, &root).into_iter();
                    pending.extend(linked.filter_map(|item| item.folder).filter(|folder| {
                        let file = join(folder, "Cargo.toml").unwrap_or_default();
                        !is_excluded(folder) && repository.holds(&file)
                    }));
                    known.insert(folder, manifest);
                }
                Err(problem) => packages.problems.push(problem),
            }
        }
        for manifest in known.values() {
            let Some(name) = manifest.text(&["package"], "name") else {
                continue;
            };
            let library = manifest.text(&["lib"], "name").unwrap_or(name);
            let place = |path: &str| join(&manifest.folder, path).unwrap_or_default();
            let declared_root = manifest.text(&["lib"], "path").map(place);
            let root_file = declared_root.unwrap_or_else(|| {
                let known = ["src/lib.rs", "src/main.rs"].map(place);
                let found = known.iter().find(|file| repository.holds(file));
                found.unwrap_or(&known[0]).clone()
            });
            let lints = manifest.table(&["lints"]);
            packages.members.push(Package {
                name: name.to_owned(),
                library: library.replace('-', "_"),
                root: root_file,
                file: manifest.file.clone(),
                has_shared_lints: lints
                    .and_then(|table| table.get("workspace")?.as_bool())
                    .unwrap_or_default(),
                dependencies: declared(manifest, &root)
                    .into_iter()
                    .map(|item| Dependency {
                        is_member: item
                            .folder
                            .is_some_and(|folder| known.contains_key(&folder)),
                        package: item.name,
                        is_inherited: item.is_inherited,
                        line: item.line,
                    })
                    .collect(),
            });
        }
        Some(packages)
    }
}

impl Package {
    pub fn owns(&self, file: &str) -> bool {
        let source = join(folder_of(&self.file), "src").unwrap_or_default();
        let inside = file
            .strip_prefix(source.as_str())
            .and_then(|rest| rest.strip_prefix('/'));
        file == self.root
            || inside.is_some_and(|path| path != "main.rs" && !path.starts_with("bin/"))
    }
}
