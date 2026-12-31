//! Loredrop Xbox Series S Developer Mode entry point.
//!
//! Sets up persistent logging inside UWP `LocalFolder\loredrop_xbox.log`,
//! points `LOREDROP_ASSETS` at the packaged `InstalledLocation\assets` folder,
//! and launches the WinRT `CoreApplication` loop.

#![cfg_attr(target_env = "msvc", windows_subsystem = "windows")]

pub use loredrop_xbox::{console_ui, gamepad, main_menu, modrinth, player_model, xbox_app};
#[cfg(target_os = "windows")]
mod uwp_window;

use log::{LevelFilter, Metadata, Record};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

/// Minimal file logger that writes diagnostics directly to UWP `LocalFolder\loredrop_xbox.log`.
struct FileLogger {
    file: Mutex<File>,
}

impl FileLogger {
    fn init(path: &Path) {
        if let Ok(file) = OpenOptions::new().create(true).write(true).truncate(true).open(path) {
            let logger = Box::leak(Box::new(FileLogger { file: Mutex::new(file) }));
            if log::set_logger(logger).is_ok() {
                log::set_max_level(LevelFilter::Info);
            }
        }
    }
}

impl log::Log for FileLogger {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        let target = metadata.target();
        if target.starts_with("wgpu_core") || target.starts_with("wgpu_hal") || target.starts_with("naga") {
            metadata.level() <= log::Level::Warn
        } else {
            metadata.level() <= log::Level::Info
        }
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        if let Ok(mut f) = self.file.lock() {
            let _ = writeln!(f, "[{}] {}: {}", record.level(), record.target(), record.args());
            let _ = f.flush();
        }
    }

    fn flush(&self) {
        if let Ok(mut f) = self.file.lock() {
            let _ = f.flush();
        }
    }
}

#[cfg(target_os = "windows")]
fn main() {
    let local = uwp_window::uwp_local_folder();
    FileLogger::init(&local.join("loredrop_xbox.log"));
    log::info!("Loredrop Xbox {} starting (LocalFolder={})", env!("CARGO_PKG_VERSION"), local.display());

    if let Some(assets) = uwp_window::uwp_packaged_assets_dir()
        && assets.is_dir()
    {
        // SAFETY: Called once at process startup before any worker threads exist.
        unsafe {
            std::env::set_var("LOREDROP_ASSETS", &assets);
            std::env::set_var("LOREDROP_RESOURCEPACKS", local.join("resourcepacks"));
        }
        log::info!("Packaged assets directory: {}", assets.display());
    }

    if let Err(e) = uwp_window::run_uwp() {
        log::error!("CoreApplication::Run failed: {e:?}");
    }
}

#[cfg(not(target_os = "windows"))]
fn main() {
    eprintln!("loredrop_xbox targets Windows / Xbox Series S Developer Mode (UWP).");
}
