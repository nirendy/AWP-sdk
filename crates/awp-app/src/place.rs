use awp_core::{DocumentKind, GroupTarget, NavigationTarget, RuleDocument, Scope, SymbolKind};
use awp_ui::{IconKind, tr, tr_delivery, tr_relations, tr_remote, tr_studio, tr_views};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    Delivery,
    Instructions,
    Reasons,
    Projects,
    Findings,
    Changes,
    Tools,
}

impl Place {
    pub const ALL: [Self; 6] = [
        Self::Delivery,
        Self::Instructions,
        Self::Reasons,
        Self::Projects,
        Self::Findings,
        Self::Changes,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Delivery => tr_delivery!(place_delivery),
            Self::Instructions => tr_delivery!(place_instructions),
            Self::Reasons => tr_delivery!(place_reasons),
            Self::Projects => tr_delivery!(place_projects),
            Self::Findings => tr_delivery!(place_findings),
            Self::Changes => tr_delivery!(place_changes),
            Self::Tools => tr_delivery!(workspace),
        }
    }

    pub fn question(self) -> &'static str {
        match self {
            Self::Delivery => tr_delivery!(hint_delivery),
            Self::Instructions => tr_delivery!(hint_instructions),
            Self::Reasons => tr_delivery!(hint_reasons),
            Self::Projects => tr_delivery!(hint_projects),
            Self::Findings => tr_delivery!(hint_findings),
            Self::Changes => tr_delivery!(hint_changes),
            Self::Tools => tr_studio!(sources_page_hint),
        }
    }

    pub fn icon(self) -> IconKind {
        match self {
            Self::Delivery => IconKind::Route,
            Self::Instructions => IconKind::Document,
            Self::Reasons => IconKind::Lineage,
            Self::Projects => IconKind::Folder,
            Self::Findings => IconKind::Warning,
            Self::Changes => IconKind::Refresh,
            Self::Tools => IconKind::Folder,
        }
    }

    pub fn sections(self) -> &'static [Section] {
        match self {
            Self::Delivery => &[
                Section::Profiles,
                Section::Harnesses,
                Section::Advisers,
                Section::Loadouts,
            ],
            Self::Instructions => &[
                Section::Skills,
                Section::Surfaces,
                Section::Workflows,
                Section::Guards,
                Section::Policies,
                Section::Overlays,
                Section::SoftwarePatches,
                Section::Documents,
                Section::Global,
            ],
            Self::Reasons => &[
                Section::Tenets,
                Section::Decisions,
                Section::Glossary,
                Section::WhatIf,
            ],
            Self::Projects => &[Section::Projects],
            Self::Findings => &[Section::Findings],
            Self::Changes => &[Section::Changes],
            Self::Tools => &[Section::Sources, Section::Search, Section::Settings],
        }
    }

    pub fn is_page(self) -> bool {
        matches!(self, Self::Findings | Self::Changes | Self::Tools)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Section {
    Global,
    Projects,
    Advisers,
    #[default]
    Skills,
    Workflows,
    Tenets,
    Decisions,
    Glossary,
    Guards,
    Loadouts,
    Profiles,
    Harnesses,
    Overlays,
    Surfaces,
    SoftwarePatches,
    Documents,
    WhatIf,
    Findings,
    Changes,
    Policies,
    Search,
    Sources,
    Settings,
}

macro_rules! sections {
    ($($name:ident $slug:literal $icon:ident $title:expr
        $(, holds [$($kind:ident $label:expr),+])?
        $(, groups $group:expr)?
        $(, opens $tool:ident)?;)+) => {
        impl Section {
            pub fn slug(self) -> &'static str {
                match self { $(Self::$name => $slug),+ }
            }

            pub fn title(self) -> &'static str {
                match self { $(Self::$name => $title),+ }
            }

            pub fn icon(self) -> IconKind {
                match self { $(Self::$name => IconKind::$icon),+ }
            }

            pub fn kinds(self) -> &'static [(SymbolKind, &'static str)] {
                match self { $(Self::$name => &[$($((SymbolKind::$kind, $label)),+)?]),+ }
            }

            pub fn group(self) -> Option<GroupTarget> {
                match self { $($(Self::$name => Some($group),)?)+ _ => None }
            }

            pub fn tool(self) -> Option<NavigationTarget> {
                match self { $($(Self::$name => Some(NavigationTarget::$tool),)?)+ _ => None }
            }
        }
    };
}

sections! {
    Profiles "profiles" Profile tr!(profiles), holds [Profile tr!(profiles)];
    Harnesses "harnesses" Bolt tr_delivery!(harnesses);
    Advisers "advisers" Profile tr_remote!(scope_advisers), holds [Adviser tr_remote!(scope_advisers)], groups GroupTarget::AllAdvisers;
    Loadouts "loadouts" Loadout tr!(loadouts), holds [Loadout tr!(loadouts)], groups GroupTarget::AllLoadouts;
    Skills "skills" Skill tr!(skills), holds [Skill tr!(skills)], groups GroupTarget::AllSkills;
    Surfaces "surfaces" Split tr_relations!(surfaces), groups GroupTarget::AllSurfaces;
    Workflows "workflows" Workflow tr!(workflows), holds [Workflow tr!(workflows)];
    Guards "guards" Guard tr!(guards), holds [Guard tr!(guards)];
    Policies "policies" Guard tr_relations!(policies), holds [Policy tr_relations!(policies)], groups GroupTarget::AllPolicies;
    Overlays "overlays" Overlay tr_delivery!(external_skills), holds [Overlay tr_delivery!(external_skills)];
    SoftwarePatches "software_patches" Fix tr_relations!(software_patches), holds [SoftwarePatch tr_relations!(software_patches)], groups GroupTarget::AllSoftwarePatches;
    Documents "documents" Document tr_delivery!(documents);
    Global "global" Globe tr_remote!(global_items), groups GroupTarget::Scope(Scope::Global);
    Tenets "tenets" Lineage tr!(tenets), holds [
        Vision tr_views!(visions),
        Premise tr!(premises),
        Principle tr!(principles),
        Outcome tr!(outcomes),
        Bundle tr!(bundles)
    ];
    Decisions "decisions" Decision tr_views!(decisions), holds [Decision tr_views!(decisions)];
    Glossary "glossary" Term tr!(glossary), holds [Term tr!(glossary)];
    WhatIf "what_if" WhatIf tr!(dock_what_if);
    Projects "projects" Folder tr_remote!(scope_projects), holds [Project tr_remote!(scope_projects)], groups GroupTarget::AllProjects;
    Findings "findings" Warning tr_delivery!(place_findings);
    Changes "changes" Refresh tr_delivery!(place_changes);
    Sources "sources" Folder tr_studio!(sources_page), opens WorkspaceSources;
    Search "search" Search tr_studio!(search_text), opens Search;
    Settings "settings" Settings tr_studio!(settings), opens Settings;
}

impl Section {
    pub fn all() -> impl Iterator<Item = Self> {
        let places = Place::ALL.into_iter();
        places.flat_map(|place| place.sections().iter().copied())
    }

    pub fn place(self) -> Place {
        let mut places = Place::ALL.into_iter();
        let place = places.find(|place| place.sections().contains(&self));
        place.unwrap_or(Place::Tools)
    }

    pub fn named(slug: &str) -> Option<Self> {
        Self::all().find(|section| section.slug() == slug)
    }

    pub fn of_group(group: &GroupTarget) -> Option<Self> {
        Self::all().find(|section| section.group().as_ref() == Some(group))
    }

    pub fn holding(kind: SymbolKind) -> Option<Self> {
        Self::all().find(|section| section.kinds().iter().any(|(owned, _)| *owned == kind))
    }

    pub fn owning(scope: &Scope) -> Option<Self> {
        match scope {
            Scope::Workspace => None,
            Scope::Global => Some(Self::Global),
            Scope::Project(_) => Some(Self::Projects),
            Scope::Adviser(_) => Some(Self::Advisers),
            Scope::Loadout(_) => Some(Self::Loadouts),
        }
    }

    pub fn lists(self, document: &RuleDocument) -> bool {
        match self {
            Self::Documents => ![Self::Workflows, Self::Guards, Self::Overlays]
                .into_iter()
                .any(|section| section.lists(document)),
            Self::Global => document.scope == Scope::Global,
            Self::Workflows => matches!(
                document.kind,
                DocumentKind::WorkflowDoc | DocumentKind::WorkflowGraphSource
            ),
            Self::Guards => document.kind == DocumentKind::Budget,
            Self::Overlays => matches!(
                document.kind,
                DocumentKind::PatchSeries
                    | DocumentKind::PatchDiff
                    | DocumentKind::PatchReadme
                    | DocumentKind::Verification
                    | DocumentKind::AddOnContract
                    | DocumentKind::AddOnInteractions
                    | DocumentKind::SkillCoverage
                    | DocumentKind::RetiredSkills
            ),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CenterTab {
    Group,
    Effective,
    #[default]
    Visual,
    Split,
    Source,
    Compiled,
}

impl CenterTab {
    pub const ALL: [Self; 6] = [
        Self::Group,
        Self::Effective,
        Self::Visual,
        Self::Split,
        Self::Source,
        Self::Compiled,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Group => tr_studio!(view_group),
            Self::Effective => tr_delivery!(view_effective),
            Self::Visual => tr_delivery!(view_overview),
            Self::Split => tr!(mode_split),
            Self::Source => tr!(mode_source),
            Self::Compiled => tr!(mode_compiled),
        }
    }

    pub fn icon(self) -> IconKind {
        match self {
            Self::Group => IconKind::Bundle,
            Self::Effective => IconKind::Route,
            Self::Visual => IconKind::Lineage,
            Self::Split => IconKind::Split,
            Self::Source => IconKind::Code,
            Self::Compiled => IconKind::Document,
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Group => tr_studio!(tab_group_hint),
            Self::Effective => tr_studio!(tab_effective_hint),
            Self::Visual => tr_studio!(tab_overview_hint),
            Self::Split => tr_studio!(tab_split_hint),
            Self::Source => tr_studio!(tab_source_hint),
            Self::Compiled => tr_studio!(tab_compiled_hint),
        }
    }

    pub fn shows_source(self) -> bool {
        matches!(self, Self::Split | Self::Source)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Pane {
    #[default]
    Sidebar,
    Workbench,
    Inspector,
}

impl Pane {
    pub const ALL: [Self; 3] = [Self::Sidebar, Self::Workbench, Self::Inspector];

    pub fn id(self) -> egui::Id {
        egui::Id::unique(("awp-pane", self as u8))
    }
}
