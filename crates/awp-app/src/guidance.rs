use crate::commands::{Bindings, Command};
use crate::keyboard::VIM;
use crate::place::{Place, Section};
use awp_ui::{Anchor, Concept, HelpEntry, Keys, TutorialStep, cap_text, tr_tutorial};
use egui::{Context, os::OperatingSystem};

pub struct Route {
    pub targets: &'static [Anchor],
    pub commands: &'static [Command],
}

macro_rules! tour {
    ($($step:ident [$($target:ident),+] [$($command:ident),+];)+) => {
        pub const TOUR: &[TutorialStep] = &[$(TutorialStep::$step),+];

        pub fn route(step: TutorialStep) -> Route {
            match step {
                $(TutorialStep::$step => Route {
                    targets: &[$(Anchor::$target),+],
                    commands: &[$(Command::$command),+],
                }),+
            }
        }
    };
}

tour! {
    Places [PlacesList] [Delivery, Instructions, Reasons, Projects, Findings, Changes, Sidebar];
    Delivery [WorkbenchMain] [Move, Difference];
    Details [InspectorPane] [Peek, Open, Details];
    ViewAs [ViewAsBar] [ChooseView, Add];
    Surfaces [WorkbenchMain] [Instructions, Move, Peek];
    Patches [WorkbenchMain, SidebarTree] [Instructions, Move, Open, Import];
    Policies [WorkbenchMain, SidebarTree] [Instructions, Move, Open];
    Reasons [WorkbenchMain] [Reasons, Source, Uses, PeekUses];
    Projects [WorkbenchMain] [Projects, Move, Peek, Open];
    Tabs [TabStrip] [Compare, NextTab, Close, Reopen, Back, Forward, Pane, Mode, Save, SaveAll];
    Search [SearchButton, MoreMenu] [Palette, Search];
    Workspace [WorkspaceButton, StatusBar] [Findings, Changes, Settings, Tour, Compile];
}

pub fn keys(step: TutorialStep, bindings: &Bindings) -> Vec<Keys> {
    route(step)
        .commands
        .iter()
        .map(|&cmd| bindings.keys(cmd))
        .filter(|group| !group.caps.is_empty())
        .collect()
}

fn section_guide(section: Section) -> Option<TutorialStep> {
    use TutorialStep::*;
    match section {
        Section::Profiles | Section::Harnesses => Some(Delivery),
        Section::Surfaces => Some(Surfaces),
        Section::SoftwarePatches | Section::Overlays => Some(Patches),
        Section::Policies => Some(Policies),
        Section::Tenets | Section::Glossary | Section::WhatIf => Some(Reasons),
        Section::Projects => Some(Projects),
        Section::Search => Some(Search),
        Section::Sources | Section::Findings | Section::Changes | Section::Settings => {
            Some(Workspace)
        }
        Section::Advisers
        | Section::Loadouts
        | Section::Global
        | Section::Skills
        | Section::Workflows
        | Section::Decisions
        | Section::Guards
        | Section::Documents => None,
    }
}

pub fn command_guide(command: Command) -> Option<TutorialStep> {
    command.lesson().or_else(|| {
        let mut steps = TOUR.iter().copied();
        steps.find(|&step| route(step).commands.contains(&command))
    })
}

fn chords(ctx: &Context, group: &Keys) -> Vec<String> {
    group.caps.iter().map(|key| cap_text(ctx, key)).collect()
}

fn caps(ctx: &Context, group: &Keys) -> String {
    chords(ctx, group).join(" / ")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpAction {
    Command(Command),
    Section(Section),
}

impl HelpAction {
    pub fn key(self) -> String {
        let (kind, name) = match self {
            Self::Command(command) => ("cmd", format!("{command:?}")),
            Self::Section(section) => ("sec", format!("{section:?}")),
        };
        [kind, &name].join(":")
    }
}

pub fn target(bindings: &Bindings, key: &str) -> Option<HelpAction> {
    targets(bindings).find(|target| target.key() == key)
}

pub fn targets(bindings: &Bindings) -> impl Iterator<Item = HelpAction> {
    let commands = Command::ALL
        .iter()
        .copied()
        .filter(|&cmd| bindings.available(cmd))
        .map(HelpAction::Command);
    let sections = Place::ALL
        .into_iter()
        .chain([Place::Tools])
        .flat_map(Place::sections)
        .copied()
        .map(HelpAction::Section);
    commands.chain(sections)
}

pub fn entries(ctx: &Context, bindings: &Bindings) -> Vec<HelpEntry> {
    targets(bindings)
        .map(|target| match target {
            HelpAction::Command(cmd) => HelpEntry {
                key: target.key(),
                group: tr_tutorial!(commands),
                label: cmd.label(),
                caps: chords(ctx, &bindings.keys(cmd)),
                detail: caps(ctx, &bindings.keys(cmd)),
                step: command_guide(cmd),
            },
            HelpAction::Section(section) => HelpEntry {
                key: target.key(),
                group: tr_tutorial!(sections),
                label: section.title(),
                caps: Vec::new(),
                detail: section.place().title().into(),
                step: section_guide(section),
            },
        })
        .collect()
}

pub fn reference(args: &[String]) -> anyhow::Result<()> {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    if matches!(args, [flag] if matches!(flag.as_str(), "--help" | "-h")) {
        writeln!(out, "{}", tr_tutorial!(usage))?;
        return Ok(());
    }
    let [preset, platform] = args else {
        anyhow::bail!("{}", tr_tutorial!(usage))
    };
    let vim = match preset.as_str() {
        VIM => true,
        "default" => false,
        _ => anyhow::bail!("{}", tr_tutorial!(usage)),
    };
    let ctx = Context::default();
    ctx.set_os(match platform.as_str() {
        "mac" => OperatingSystem::Mac,
        "linux" => OperatingSystem::Nix,
        "windows" => OperatingSystem::Windows,
        _ => anyhow::bail!("{}", tr_tutorial!(usage)),
    });
    let bindings = Bindings::reference(vim);
    writeln!(out, "# {} · {preset} · {platform}", tr_tutorial!(menu))?;
    for &step in TOUR {
        let lesson = step.lesson();
        writeln!(out, "\n## {}\n\n{}\n", lesson.title, lesson.what)?;
        for note in &lesson.notes {
            writeln!(out, "- {note}")?;
        }
        writeln!(out, "\n**{}** {}\n", tr_tutorial!(click), lesson.click)?;
        for group in keys(step, &bindings) {
            writeln!(out, "- {}: `{}`", group.label, caps(&ctx, &group))?;
        }
        writeln!(out, "\n**{}** {}", tr_tutorial!(try_now), lesson.attempt)?;
        if let Some(other) = lesson.without {
            writeln!(out, "\n**{}** {other}", tr_tutorial!(when_empty))?;
        }
        let names: Vec<_> = lesson.concepts().iter().map(|term| term.text().0).collect();
        if !names.is_empty() {
            writeln!(out, "\n**{}** {}", tr_tutorial!(terms), names.join(", "))?;
        }
    }
    writeln!(out, "\n## {}\n", tr_tutorial!(product_terms))?;
    for term in Concept::ALL {
        let (title, definition) = term.text();
        writeln!(out, "- **{title}**: {definition}")?;
    }
    let mut group = "";
    for item in entries(&ctx, &bindings) {
        if group != item.group {
            group = item.group;
            writeln!(out, "\n## {group}\n")?;
        }
        write!(out, "- {}", item.label)?;
        if !item.detail.is_empty() {
            write!(out, " · {}", item.detail)?;
        }
        if let Some(step) = item.step {
            write!(out, " · {}", step.title())?;
        }
        writeln!(out)?;
    }
    Ok(())
}
