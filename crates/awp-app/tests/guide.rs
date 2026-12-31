use awp_ui::{Concept, tr_tutorial};
use std::process::{Command, Output};

fn guide(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_awp"))
        .arg("guide")
        .args(args)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .unwrap()
}

#[test]
fn guide_exports_only_product_terms_for_each_platform_and_preset() {
    for preset in ["default", "vim"] {
        for platform in ["mac", "linux", "windows"] {
            let output = guide(&[preset, platform]);
            assert!(output.status.success());
            let text = String::from_utf8(output.stdout).unwrap();
            let (_, glossary) = text
                .split_once(&format!("## {}", tr_tutorial!(product_terms)))
                .unwrap();
            assert!(!text.contains(tr_tutorial!(workspace_terms)));
            for term in Concept::ALL {
                let (title, definition) = term.text();
                assert!(glossary.contains(&format!("**{title}**: {definition}")));
                assert_eq!(text.matches(definition).count(), 1);
            }
            assert!(text.contains(&format!(
                "**{}** {}",
                tr_tutorial!(when_empty),
                tr_tutorial!(projects_without)
            )));
            let modifier = if platform == "mac" { "Cmd" } else { "Ctrl" };
            assert!(text.contains(&format!("{modifier}+S")));
            assert_eq!(text.contains(" / K / J"), preset == "vim");
        }
    }
}

#[test]
fn guide_rejects_invalid_arguments_without_starting_studio() {
    for args in [
        &[][..],
        &["vim"],
        &["other", "linux"],
        &["vim", "other"],
        &["default", "mac", "extra"],
    ] {
        let output = guide(args);
        assert!(!output.status.success());
        assert!(
            String::from_utf8(output.stderr)
                .unwrap()
                .contains(tr_tutorial!(usage))
        );
        assert!(output.stdout.is_empty());
    }
}
