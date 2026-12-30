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

impl Section {
    pub fn all() -> impl Iterator<Item = Self> {
        let places = Place::ALL.into_iter();
        places.flat_map(|place| place.sections().iter().copied())
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::Projects => "projects",
            Self::Advisers => "advisers",
            Self::Skills => "skills",
            Self::Workflows => "workflows",
            Self::Tenets => "tenets",
            Self::Decisions => "decisions",
            Self::Glossary => "glossary",
            Self::Guards => "guards",
            Self::Loadouts => "loadouts",
            Self::Profiles => "profiles",
            Self::Harnesses => "harnesses",
            Self::Overlays => "overlays",
            Self::Surfaces => "surfaces",
            Self::SoftwarePatches => "software_patches",
            Self::Documents => "documents",
            Self::WhatIf => "what_if",
            Self::Findings => "findings",
            Self::Changes => "changes",
            Self::Policies => "policies",
            Self::Search => "search",
            Self::Sources => "sources",
            Self::Settings => "settings",
        }
    }

    pub fn named(slug: &str) -> Option<Self> {
        Self::all().find(|section| section.slug() == slug)
    }

    pub fn place(self) -> Place {
        match self {
            Self::Profiles | Self::Harnesses | Self::Advisers | Self::Loadouts => Place::Delivery,
            Self::Skills
            | Self::Workflows
            | Self::Guards
            | Self::Policies
            | Self::Overlays
            | Self::Surfaces
            | Self::SoftwarePatches
            | Self::Documents
            | Self::Global => Place::Instructions,
            Self::Tenets | Self::Decisions | Self::Glossary | Self::WhatIf => Place::Reasons,
            Self::Projects => Place::Projects,
            Self::Findings => Place::Findings,
            Self::Changes => Place::Changes,
            Self::Search | Self::Sources | Self::Settings => Place::Tools,
        }
    }

    pub fn group(self) -> Option<GroupTarget> {
        Some(match self {
            Self::Projects => GroupTarget::AllProjects,
            Self::Advisers => GroupTarget::AllAdvisers,
            Self::Loadouts => GroupTarget::AllLoadouts,
            Self::Skills => GroupTarget::AllSkills,
            Self::Surfaces => GroupTarget::AllSurfaces,
            Self::SoftwarePatches => GroupTarget::AllSoftwarePatches,
            Self::Policies => GroupTarget::AllPolicies,
            Self::Global => GroupTarget::Scope(Scope::Global),
            _ => return None,
        })
    }

    pub fn of_group(group: &GroupTarget) -> Option<Self> {
        Self::all().find(|section| section.group().as_ref() == Some(group))
    }

    pub fn tool(self) -> Option<NavigationTarget> {
        Some(match self {
            Self::Search => NavigationTarget::Search,
            Self::Sources => NavigationTarget::WorkspaceSources,
            Self::Settings => NavigationTarget::Settings,
            _ => return None,
        })
    }

    pub fn kinds(self) -> &'static [(SymbolKind, &'static str)] {
        match self {
            Self::Projects => &[(SymbolKind::Project, tr_remote!(scope_projects))],
            Self::Advisers => &[(SymbolKind::Adviser, tr_remote!(scope_advisers))],
            Self::Skills => &[(SymbolKind::Skill, tr!(skills))],
            Self::Workflows => &[(SymbolKind::Workflow, tr!(workflows))],
            Self::Tenets => &[
                (SymbolKind::Vision, tr_views!(visions)),
                (SymbolKind::Premise, tr!(premises)),
                (SymbolKind::Principle, tr!(principles)),
                (SymbolKind::Outcome, tr!(outcomes)),
                (SymbolKind::Bundle, tr!(bundles)),
            ],
            Self::Decisions => &[(SymbolKind::Decision, tr_views!(decisions))],
            Self::Glossary => &[(SymbolKind::Term, tr!(glossary))],
            Self::Guards => &[(SymbolKind::Guard, tr!(guards))],
            Self::Policies => &[(SymbolKind::Policy, tr_relations!(policies))],
            Self::Loadouts => &[(SymbolKind::Loadout, tr!(loadouts))],
            Self::Profiles => &[(SymbolKind::Profile, tr!(profiles))],
            Self::Overlays => &[(SymbolKind::Overlay, tr_delivery!(external_skills))],
            Self::SoftwarePatches => {
                &[(SymbolKind::SoftwarePatch, tr_relations!(software_patches))]
            }
            Self::Global
            | Self::Surfaces
            | Self::Harnesses
            | Self::Documents
            | Self::WhatIf
            | Self::Findings
            | Self::Changes
            | Self::Search
            | Self::Sources
            | Self::Settings => &[],
        }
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

    pub fn title(self) -> &'static str {
        match self {
            Self::Global => tr_remote!(global_items),
            Self::Tenets => tr!(tenets),
            Self::Harnesses => tr_delivery!(harnesses),
            Self::Surfaces => tr_relations!(surfaces),
            Self::Documents => tr_delivery!(documents),
            Self::WhatIf => tr!(dock_what_if),
            Self::Findings => tr_delivery!(place_findings),
            Self::Changes => tr_delivery!(place_changes),
            Self::Search => tr_studio!(search_text),
            Self::Sources => tr_studio!(sources_page),
            Self::Settings => tr_studio!(settings),
            _ => self.kinds()[0].1,
        }
    }

    pub fn icon(self) -> IconKind {
        match self {
            Self::Global => IconKind::Globe,
            Self::Tenets => IconKind::Lineage,
            Self::Harnesses => IconKind::Bolt,
            Self::Surfaces => IconKind::Split,
            Self::Documents => IconKind::Document,
            Self::WhatIf => IconKind::WhatIf,
            Self::Search => IconKind::Search,
            Self::Settings => IconKind::Settings,
            Self::Findings | Self::Changes | Self::Sources => self.place().icon(),
            _ => IconKind::for_symbol(self.kinds()[0].0),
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
