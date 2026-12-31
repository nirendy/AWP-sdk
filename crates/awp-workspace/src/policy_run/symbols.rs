use super::{
    cargo::{Package, Packages, folder_of, join},
    repository::{Globs, Lines, Repository, violation},
    rust::{ModuleFile, Outline, outline},
};
use awp_core::PolicyViolation;
use std::collections::BTreeSet;

struct Declared {
    library: String,
    place: Vec<String>,
    file: String,
    line: usize,
    is_compiled: bool,
}

pub(super) struct Symbols {
    declared: Vec<Declared>,
    pub problems: Vec<PolicyViolation>,
}

impl Symbols {
    pub fn read(repository: &Repository, scope: &Globs, files: &[&str]) -> Self {
        let packages = Packages::read(repository).unwrap_or_default();
        let mut symbols = Self {
            declared: Vec::new(),
            problems: packages.problems,
        };
        for package in &packages.members {
            let owned: Vec<_> = files.iter().filter(|file| package.owns(file)).collect();
            if owned.is_empty() {
                continue;
            }
            let compiled = symbols.compiled(repository, scope, package);
            for file in owned.into_iter().filter(|file| !compiled.contains(**file)) {
                if let Some((outline, lines)) = symbols.open(repository, file) {
                    symbols.record(package, file, &[], (outline, lines), false);
                }
            }
        }
        symbols
            .declared
            .sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
        symbols
    }

    fn compiled(
        &mut self,
        repository: &Repository,
        scope: &Globs,
        package: &Package,
    ) -> BTreeSet<String> {
        let mut visited = BTreeSet::new();
        let mut pending = Vec::new();
        if repository.holds(&package.root) {
            pending.push((package.root.clone(), Vec::new(), true));
        }
        while let Some((file, module, is_folder)) = pending.pop() {
            if !visited.insert(file.clone()) {
                continue;
            }
            let Some((outline, lines)) = self.open(repository, &file) else {
                continue;
            };
            for child in &outline.modules {
                if let Some((path, is_folder)) = locate(repository, &file, is_folder, child) {
                    let mut module = module.clone();
                    module.extend(child.inside.iter().cloned());
                    module.push(child.name.clone());
                    pending.push((path, module, is_folder));
                }
            }
            if scope.covers(&file) {
                self.record(package, &file, &module, (outline, lines), true);
            }
        }
        visited
    }

    fn open(&mut self, repository: &Repository, file: &str) -> Option<(Outline, Lines)> {
        match repository.text(file) {
            Ok(text) => Some((outline(&text), Lines::new(&text))),
            Err(problem) => {
                self.problems.push(problem);
                None
            }
        }
    }

    fn record(
        &mut self,
        package: &Package,
        file: &str,
        module: &[String],
        (outline, lines): (Outline, Lines),
        is_compiled: bool,
    ) {
        for start in outline.nameless {
            let message = "A public declaration has no name";
            let line = Some(lines.at(start));
            self.problems.push(violation(message, file, line));
        }
        for item in outline.items {
            let mut place = module.to_vec();
            place.extend(item.module);
            place.push(item.name);
            self.declared.push(Declared {
                library: package.library.clone(),
                place,
                file: file.to_owned(),
                line: lines.at(item.start),
                is_compiled,
            });
        }
    }

    pub fn problem(&self, symbol: &str) -> Option<String> {
        let mut parts = symbol.split("::").map(str::to_owned);
        let library = parts.next().unwrap_or_default().replace('-', "_");
        let place: Vec<_> = parts.collect();
        let known = self.declared.iter().filter(|item| item.library == library);
        let compiled = known.clone().filter(|item| item.is_compiled);
        let found: Vec<_> = compiled
            .filter(|item| match &place[..] {
                [name] => item.place.last() == Some(name),
                _ => item.place == place,
            })
            .collect();
        match found[..] {
            [_] => None,
            [] => {
                let mut loose = known.filter(|item| !item.is_compiled);
                let loose = loose.find(|item| item.place.last() == place.last());
                Some(match loose {
                    Some(Declared { file, line, .. }) => format!(
                        "No public declaration of {symbol}. No module declaration compiles {file}:{line}"
                    ),
                    None => format!("No public declaration of {symbol}"),
                })
            }
            _ => {
                let places = found
                    .iter()
                    .map(|item| format!("{}:{}", item.file, item.line));
                let places: Vec<_> = places.collect();
                Some(format!(
                    "{symbol} is ambiguous. Found {}",
                    places.join(", ")
                ))
            }
        }
    }
}

fn locate(
    repository: &Repository,
    file: &str,
    is_folder: bool,
    child: &ModuleFile,
) -> Option<(String, bool)> {
    let mut folder = folder_of(file).to_owned();
    if child.path.is_none() || !child.inside.is_empty() {
        if !is_folder {
            folder = file.trim_end_matches(".rs").to_owned();
        }
        folder = join(&folder, &child.inside.join("/"))?;
    }
    if let Some(path) = &child.path {
        let path = join(&folder, path)?;
        return repository.holds(&path).then_some((path, true));
    }
    let name = &child.name;
    [
        (format!("{name}.rs"), false),
        (format!("{name}/mod.rs"), true),
    ]
    .into_iter()
    .filter_map(|(path, is_folder)| Some((join(&folder, &path)?, is_folder)))
    .find(|(path, _)| repository.holds(path))
}
