//! Shared platform-agnostic Loredrop game runtime.
//!
//! Both the desktop executable (`loredrop`, using `winit`) and the Xbox Series S
//! Developer Mode UWP executable (`loredrop_xbox`, using WinRT `CoreWindow`)
//! build on these exact same simulation, world-streaming, mob, weather,
//! physics, and `egui` HUD/screen modules.

pub mod bootstrap;
pub mod entities;
pub mod frame_stats;
pub mod game;
pub mod hud;
pub mod hud_mods;
pub mod icons;
pub mod interaction;
pub mod mobs;
pub mod overlay;
pub mod screens;
pub mod settings_file;
pub mod sim;
pub mod weather;
pub mod world;
