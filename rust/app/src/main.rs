#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

mod camera;
#[cfg(target_os = "macos")]
mod mac_overlay;
mod overlay;
mod prefs;
mod prompter;
mod shortcuts;
mod text_field;
mod tray;
#[cfg(not(target_os = "macos"))]
mod win32_overlay;

use std::path::PathBuf;
use std::time::Instant;

use camframe_core::single_start::{self, Start};
use camframe_core::store::{APP_FOLDER, config_root};
use overlay::LaunchConfig;

/// Command-line options. Normal starts need none; the automated checks use them.
/// - `--demo-pattern`: a moving test picture instead of the camera (also turns on the 1 to 4 keys).
/// - `--position x,y`: open there and do not save the place.
/// - `--metrics-file path`: write the time to the first frame.
/// - `--settings-dir path`: keep Preferences under this folder instead of the app-data folder.
fn parse_args(launch_instant: Instant, starts: async_channel::Receiver<()>) -> LaunchConfig {
    let mut config = LaunchConfig {
        demo_pattern: false,
        position: None,
        metrics_file: None,
        launch_instant,
        settings_dir: None,
        settings_panel: None,
        starts,
    };

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--demo-pattern" => config.demo_pattern = true,
            "--position" => {
                if let Some(value) = args.next()
                    && let Some((x, y)) = value.split_once(',')
                    && let (Ok(x), Ok(y)) = (x.trim().parse::<i32>(), y.trim().parse::<i32>())
                {
                    config.position = Some((x, y));
                }
            }
            "--metrics-file" => config.metrics_file = args.next().map(PathBuf::from),
            "--settings-dir" => config.settings_dir = args.next().map(PathBuf::from),
            "--settings-panel" => config.settings_panel = args.next(),
            _ => {}
        }
    }
    config
}

fn main() {
    let launch_instant = Instant::now();
    let (start_again, starts) = async_channel::unbounded();
    let config = parse_args(launch_instant, starts);
    let root = config.settings_dir.clone().or_else(|| config_root(|name| std::env::var(name).ok()));
    // Held until the app ends. Without a folder nothing is saved, so two copies cannot harm each other.
    let mut running = None;
    match root.map(|root| single_start::start(&root.join(APP_FOLDER), single_start::REACH)) {
        Some(Ok(Start::First(first))) => running = Some(first),
        Some(Ok(Start::Second { shown })) => {
            eprintln!("CamFrame is already running{}", if shown { "" } else { ", but did not answer" });
            return;
        }
        Some(Err(error)) => eprintln!("CamFrame: cannot tell whether another copy runs: {error}"),
        None => {}
    }
    if let Some(running) = &mut running {
        let start_again = start_again.clone();
        running.on_start_again(move || {
            let _ = start_again.try_send(());
        });
    }

    // On macOS the camera permission is asked for by the capture thread (`camera.rs`), so the demo
    // pattern never touches AVFoundation.
    let app = gpui_platform::application().with_assets(overlay::Icons);
    // On a Mac, opening CamFrame again starts no second copy: the running one hears of it here.
    app.on_reopen(move |_| {
        let _ = start_again.try_send(());
    });
    app.run(move |cx| {
        #[cfg(target_os = "macos")]
        cx.set_activation_policy(gpui::ActivationPolicy::Accessory);
        if config.demo_pattern {
            overlay::bind_test_keys(cx);
        }
        if let Err(err) = overlay::open(config, cx) {
            eprintln!("CamFrame could not open the camera bubble: {err:#}");
            cx.quit();
        }
    });
    drop(running);
}
