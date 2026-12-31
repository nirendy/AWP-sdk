use std::path::PathBuf;

mod app;
mod commands;
mod guidance;
mod history;
mod keyboard;
mod layout;
mod loading;
mod place;
mod ready;
mod scope;
mod session;
pub mod session_store;
pub mod settings;
mod state;
mod tabs;
mod task;
mod tutorial;
mod views;

#[cfg(test)]
mod tests;

fn main() -> anyhow::Result<std::process::ExitCode> {
    let args: Vec<_> = std::env::args_os()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    if args.get(1).is_some_and(|value| value == "guide") {
        return guidance::reference(&args[2..]).map(|()| std::process::ExitCode::SUCCESS);
    }
    if let Some(result) = awp_cli::try_run_cli_from_args(&args) {
        if let Err(error) = &result
            && awp_cli::usage_error(error)
        {
            eprintln!("{error}");
            return Ok(std::process::ExitCode::from(2));
        }
        return result.map(|_| std::process::ExitCode::SUCCESS);
    }
    let settings_path = settings::default_path();
    let settings = settings_path
        .as_deref()
        .map(settings::Settings::load)
        .unwrap_or_default();
    let root = initial_root(args.get(1), settings.workspace.clone());
    let options = eframe::NativeOptions {
        multisampling: 4,
        viewport: egui::ViewportBuilder::default()
            .with_title(awp_ui::tr!(app_title))
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([480.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native(
        awp_ui::tr!(app_title),
        options,
        Box::new(move |cc| {
            Ok(Box::new(app::StudioApp::new(
                &cc.egui_ctx,
                root,
                settings,
                settings_path,
            )))
        }),
    )?;
    Ok(std::process::ExitCode::SUCCESS)
}

fn initial_root(argument: Option<&String>, recent: Option<PathBuf>) -> PathBuf {
    let starter = PathBuf::from("examples/starter");
    argument
        .map(PathBuf::from)
        .or_else(|| {
            [Some(starter), recent]
                .into_iter()
                .flatten()
                .find(|path| loading::is_workspace(path))
        })
        .unwrap_or_else(|| PathBuf::from("."))
}
