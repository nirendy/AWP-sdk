use super::*;
use crate::commands::{Bindings, Command};
use crate::keyboard::neighbours;
use egui::{Context, KeyboardShortcut, os::OperatingSystem};

fn dispatch(ctx: &Context, studio: &Studio, key: Key, modifiers: Modifiers) -> Vec<Action> {
    ctx.input_mut(|input| {
        input.events = vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }];
    });
    Bindings::active(ctx, studio).pressed(ctx, studio)
}

#[test]
fn vim_reference_keeps_arrows_and_lists_navigation_aliases() {
    let arrows = Bindings::reference(false).keys(Command::Move).caps;
    let vim = Bindings::reference(true).keys(Command::Move).caps;
    assert!(vim.starts_with(&arrows));
    for key in [Key::ArrowUp, Key::ArrowDown, Key::K, Key::J] {
        assert!(vim.contains(&KeyboardShortcut::new(Modifiers::NONE, key)));
    }
}

#[test]
fn single_page_view_has_no_cycle_shortcut() {
    let mut studio = studio(&starter_path());
    studio.open_section(Section::Profiles);
    assert_eq!(neighbours(&studio), None);
    studio.open_section(Section::Settings);
    assert_eq!(neighbours(&studio), None);
    let ctx = Context::default();
    for command in [Command::Mode, Command::PreviousMode] {
        assert!(
            Bindings::active(&ctx, &studio)
                .keys(command)
                .caps
                .is_empty()
        );
        for chord in command.shortcuts() {
            assert!(dispatch(&ctx, &studio, chord.logical_key, chord.modifiers).is_empty());
        }
    }
}

#[test]
fn each_advertised_global_chord_dispatches_its_command_once() {
    let ctx = Context::default();
    let mut studio = studio(&starter_path());
    studio.open_section(Section::Skills);
    let (next, prev) = neighbours(&studio).unwrap();
    for os in [
        OperatingSystem::Mac,
        OperatingSystem::Nix,
        OperatingSystem::Windows,
    ] {
        ctx.set_os(os);
        let physical = |mut held: Modifiers| {
            if os == OperatingSystem::Mac {
                held.mac_cmd = held.command;
            } else {
                held.ctrl |= held.command;
                held.command = held.ctrl;
            }
            held
        };
        let bindings = Bindings::active(&ctx, &studio);
        for &cmd in Command::ALL {
            let expected = match cmd {
                Command::Move | Command::Peek | Command::Open | Command::Add => continue,
                cmd if Command::PAGE.contains(&cmd) => continue,
                Command::Mode => Action::Tab(next),
                Command::PreviousMode => Action::Tab(prev),
                _ => cmd.action().unwrap(),
            };
            for chord in bindings.keys(cmd).caps {
                let held = physical(chord.modifiers);
                let actions = dispatch(&ctx, &studio, chord.logical_key, held);
                assert_eq!(
                    actions,
                    std::slice::from_ref(&expected),
                    "{os:?} {cmd:?} {held:?}"
                );
                assert!(bindings.pressed(&ctx, &studio).is_empty());
            }
        }
        for (key, modifiers) in [
            (Key::F1, Modifiers::ALT),
            (Key::S, Modifiers::ALT | Modifiers::COMMAND),
            (Key::F12, Modifiers::SHIFT | Modifiers::ALT),
        ] {
            assert!(
                dispatch(&ctx, &studio, key, physical(modifiers)).is_empty(),
                "{key:?}"
            );
        }
    }
}

#[test]
fn lookup_bindings_hide_unavailable_commands_and_block_close_tab() {
    use crate::guidance::{self, HelpAction};
    use awp_ui::TutorialAction;
    let mut studio = studio(&starter_path());
    studio.open_section(Section::Settings);
    studio.tutorial.is_open = true;
    studio.tutorial.lookup = true;
    let ctx = Context::default();
    ctx.run_ui(RawInput::default(), |ui| {
        ui.text_edit_singleline(&mut String::new()).request_focus();
    })
    .drop_without_applying_deltas();
    assert!(ctx.text_edit_focused());
    let lookup = Bindings::for_lookup(&ctx, &studio);
    let entries = guidance::entries(&ctx, &lookup);
    let targets: Vec<_> = guidance::targets(&lookup).collect();
    for cmd in [
        Command::Refresh,
        Command::Close,
        Command::Mode,
        Command::PreviousMode,
        Command::PreviousLesson,
    ] {
        assert!(!targets.contains(&HelpAction::Command(cmd)));
    }
    for cmd in [
        Command::Source,
        Command::Uses,
        Command::PeekUses,
        Command::Tour,
        Command::NextLesson,
    ] {
        let index = targets
            .iter()
            .position(|t| *t == HelpAction::Command(cmd))
            .unwrap();
        assert_eq!(entries[index].label, cmd.label());
        assert!(!entries[index].detail.is_empty());
    }
    assert!(dispatch(&ctx, &studio, Key::W, Modifiers::COMMAND).is_empty());
    assert_eq!(
        dispatch(&ctx, &studio, Key::F1, Modifiers::NONE),
        [Action::Tutorial(TutorialAction::Toggle)]
    );
    studio.tutorial.is_open = false;
    assert_eq!(
        dispatch(&ctx, &studio, Key::W, Modifiers::COMMAND),
        [Action::Tabs(awp_ui::TabAction::CloseActive)]
    );
}

impl Stage {
    pub(super) fn peek_hint(&self) -> String {
        let open = self.cap(Command::Open);
        format!(awp_ui::tr_delivery!(peek_keys_fmt), open = open)
    }

    pub(super) fn cap(&self, command: Command) -> String {
        Bindings::active(&self.ctx, &self.app.studio)
            .hint(&self.ctx, command)
            .unwrap()
    }
}
