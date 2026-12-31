use crate::commands::{Bindings, Command};
use crate::keyboard::VIM;
use crate::place::{Place, Section};
use awp_ui::{Anchor, Concept, HelpEntry, Keys, Locale, TutorialStep, cap_text};
use egui::{Context, os::OperatingSystem};

pub struct Route {
    pub targets: &'static [Anchor],
    pub terms: &'static [Concept],
    pub commands: &'static [Command],
}

macro_rules! tour {
    ($($step:ident [$($target:ident),+] [$($term:ident),*] [$($command:ident),+];)+) => {
        pub const TOUR: &[TutorialStep] = &[$(TutorialStep::$step),+];

        pub fn route(step: TutorialStep) -> Route {
            match step {
                $(TutorialStep::$step => Route {
                    targets: &[$(Anchor::$target),+],
                    terms: &[$(Concept::$term),*],
                    commands: &[$(Command::$command),+],
                }),+
            }
        }
    };
}

tour! {
    Places [PlacesList] [Workspace] [Delivery, Instructions, Reasons, Projects, Findings, Changes, Sidebar];
    Delivery [WorkbenchMain] [Profile, Loadout] [Move, Difference];
    Details [InspectorPane] [Skill] [Peek, Open, Details];
    ViewAs [ViewAsBar] [Profile, Loadout] [ChooseView, Add];
    Surfaces [WorkbenchMain] [Skill] [Instructions, Move, Peek];
    Patches [WorkbenchMain, SidebarTree] [Overlay, Skill] [Instructions, Move, Open, Import];
    Policies [WorkbenchMain, SidebarTree] [Guard, Outcome] [Instructions, Move, Open];
    Reasons [WorkbenchMain] [Premise, Principle, Bundle] [Reasons, Source, Uses, PeekUses];
    Projects [WorkbenchMain] [Workspace] [Projects, Move, Peek, Open];
    Tabs [TabStrip] [Module] [Compare, NextTab, Close, Reopen, Back, Forward, Pane, Mode, Save, SaveAll];
    Search [SearchButton, MoreMenu] [Module] [Palette, Search];
    Workspace [WorkspaceButton, StatusBar] [Workspace, Module] [Findings, Changes, Settings, Tour, Compile];
}

pub fn keys(step: TutorialStep, bindings: &Bindings, locale: Locale) -> Vec<Keys> {
    route(step)
        .commands
        .iter()
        .map(|&cmd| bindings.keys(cmd, locale))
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

fn caps(ctx: &Context, group: &Keys) -> String {
    group
        .caps
        .iter()
        .map(|key| cap_text(ctx, key))
        .collect::<Vec<_>>()
        .join(" / ")
}

pub fn entries(ctx: &Context, bindings: &Bindings, locale: Locale) -> Vec<HelpEntry> {
    let commands = Command::ALL.iter().map(|&cmd| {
        let keys = bindings.keys(cmd, locale);
        let step = cmd.lesson().or_else(|| {
            TOUR.iter()
                .copied()
                .find(|&s| route(s).commands.contains(&cmd))
        });
        HelpEntry {
            group: locale.commands(),
            label: keys.label,
            detail: caps(ctx, &keys),
            step,
        }
    });
    let sections = Place::ALL
        .into_iter()
        .chain([Place::Tools])
        .flat_map(Place::sections);
    let sections = sections.map(|&section| HelpEntry {
        group: locale.sections(),
        label: section.title(),
        detail: section.place().title().into(),
        step: section_guide(section),
    });
    commands.chain(sections).collect()
}

pub fn reference(args: &[String]) -> anyhow::Result<()> {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    if matches!(args, [flag] if matches!(flag.as_str(), "--help" | "-h")) {
        writeln!(out, "{}", Locale::En.usage())?;
        return Ok(());
    }
    let [language, preset, platform] = args else {
        anyhow::bail!("{}", Locale::En.usage())
    };
    let locale = Locale::from_tag(language);
    let vim = match preset.as_str() {
        VIM => true,
        "default" => false,
        _ => anyhow::bail!("{}", locale.usage()),
    };
    let ctx = Context::default();
    ctx.set_os(match platform.as_str() {
        "mac" => OperatingSystem::Mac,
        "linux" => OperatingSystem::Nix,
        "windows" => OperatingSystem::Windows,
        _ => anyhow::bail!("{}", locale.usage()),
    });
    let bindings = Bindings::reference(vim);
    writeln!(
        out,
        "# {} · {} · {preset} · {platform}",
        locale.menu(),
        locale.code()
    )?;
    for &step in TOUR {
        let lesson = step.lesson(locale);
        writeln!(out, "\n## {}\n\n{}\n", lesson.title, lesson.what)?;
        for note in lesson.notes {
            writeln!(out, "- {note}")?;
        }
        writeln!(out, "\n**{}** {}\n", locale.click(), lesson.click)?;
        for group in keys(step, &bindings, locale) {
            writeln!(out, "- {}: `{}`", group.label, caps(&ctx, &group))?;
        }
        writeln!(out, "\n**{}** {}", locale.try_now(), lesson.attempt)?;
        if let Some(other) = lesson.without {
            writeln!(out, "\n{other}")?;
        }
        for term in route(step).terms {
            let (title, definition) = term.text(locale);
            writeln!(out, "\n**{title}**: {definition}")?;
        }
    }
    writeln!(out, "\n## {}\n", locale.product_terms())?;
    for term in Concept::ALL {
        let (title, definition) = term.text(locale);
        writeln!(out, "- **{title}**: {definition}")?;
    }
    let mut group = "";
    for item in entries(&ctx, &bindings, locale) {
        if group != item.group {
            group = item.group;
            writeln!(out, "\n## {group}\n")?;
        }
        write!(out, "- {}", item.label)?;
        if !item.detail.is_empty() {
            write!(out, " · {}", item.detail)?;
        }
        if let Some(step) = item.step {
            write!(out, " · {}", step.title(locale))?;
        }
        writeln!(out)?;
    }
    Ok(())
}
