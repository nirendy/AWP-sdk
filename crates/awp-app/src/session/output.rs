use super::Session;
use awp_core::OutputTarget;
use awp_remote::RemoteSourceSpec;

impl Session {
    pub fn outputs(&self) -> &[OutputTarget] {
        let manifest = self.manifest.as_ref();
        manifest.map_or(&[], |manifest| &manifest.output_targets)
    }

    pub fn declared_output(&self) -> Option<&OutputTarget> {
        let outputs = self.outputs();
        outputs.iter().find(|item| item.default).or(outputs.first())
    }

    pub fn chosen_output(&self) -> Option<&OutputTarget> {
        let chosen = self.output.as_ref()?;
        self.outputs().iter().find(|item| item.id == *chosen)
    }

    pub fn output(&self) -> Option<&OutputTarget> {
        self.chosen_output().or_else(|| self.declared_output())
    }

    pub fn choose_output(&mut self, id: Option<String>) {
        let declared = self.declared_output().map(|item| item.id.clone());
        self.output = id.filter(|id| Some(id) != declared.as_ref());
    }

    pub fn has_local_source(&self) -> bool {
        let mut sources = self.manifest.iter().flat_map(|item| &item.sources);
        self.snapshot.root_path.is_some()
            || sources.any(|item| matches!(item, RemoteSourceSpec::Local { .. }))
    }
}
