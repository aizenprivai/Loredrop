//! Full Loredrop v1.0.9 PC Launcher (DirectX 12, Keyboard + Mouse + Xbox Controller).
//!
//! Runs the complete Minecraft-style Main Menu, Modrinth Resource Pack & Iris `.zip`
//! Shader Browser, Mods/Minimap/Vein Miner/Dynamic Torch Light, Skins, and Lore Codex
//! natively on Windows PC with persistent saves in `%LOCALAPPDATA%\Loredrop`.

use loredrop_xbox::xbox_app::XboxApp;
use std::path::PathBuf;
use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

struct PcLauncher {
    local_dir: PathBuf,
    window: Option<Arc<Window>>,
    egui_state: Option<egui_winit::State>,
    app: Option<XboxApp>,
    mouse_grabbed: bool,
    fullscreen: bool,
}

impl PcLauncher {
    fn sync_cursor_grab(&mut self) {
        let (Some(win), Some(app)) = (&self.window, &self.app) else { return };
        let want_grab = !app.is_menu_open();
        if want_grab == self.mouse_grabbed {
            return;
        }
        if want_grab {
            let ok = win
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| win.set_cursor_grab(CursorGrabMode::Confined))
                .is_ok();
            win.set_cursor_visible(!ok);
            self.mouse_grabbed = ok;
        } else {
            let _ = win.set_cursor_grab(CursorGrabMode::None);
            win.set_cursor_visible(true);
            self.mouse_grabbed = false;
        }
    }
}

fn mouse_btn_name(b: MouseButton) -> &'static str {
    match b {
        MouseButton::Left => "MouseLeft",
        MouseButton::Right => "MouseRight",
        MouseButton::Middle => "MouseMiddle",
        _ => "MouseOther",
    }
}

impl ApplicationHandler for PcLauncher {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.app.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title(format!("Loredrop v{} — PC Edition", env!("CARGO_PKG_VERSION")))
            .with_inner_size(LogicalSize::new(1280.0, 720.0));
        let window = Arc::new(event_loop.create_window(attrs).expect("create Loredrop PC window"));
        let size = window.inner_size();
        let mut app = XboxApp::new(Arc::clone(&window), (size.width, size.height), self.local_dir.clone())
            .expect("XboxApp::new on PC DX12");
        app.enable_pc_host(window.scale_factor() as f32);
        let egui_state = egui_winit::State::new(
            app.egui_ctx(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );
        self.window = Some(window);
        self.egui_state = Some(egui_state);
        self.app = Some(app);
    }

    fn device_event(&mut self, _el: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta: (dx, dy) } = event
            && self.mouse_grabbed
            && let Some(app) = &mut self.app
        {
            app.feed_pc_mouse_delta(dx, dy);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let menu_open = self.app.as_ref().is_some_and(|a| a.is_menu_open());
        if menu_open
            && let (Some(win), Some(es)) = (&self.window, &mut self.egui_state)
        {
            let _ = es.on_window_event(win, &event);
        }

        match event {
            WindowEvent::CloseRequested => {
                if let Some(app) = &self.app {
                    app.on_suspend();
                }
                event_loop.exit();
            }
            WindowEvent::Focused(false) => {
                if let Some(app) = &mut self.app {
                    app.release_all_inputs();
                }
                if let Some(win) = &self.window {
                    let _ = win.set_cursor_grab(CursorGrabMode::None);
                    win.set_cursor_visible(true);
                }
                self.mouse_grabbed = false;
            }
            WindowEvent::Resized(sz) => {
                if let Some(app) = &mut self.app {
                    app.resize(sz.width, sz.height);
                }
            }
            WindowEvent::KeyboardInput { event: key, .. } if !key.repeat => {
                let pressed = key.state == ElementState::Pressed;
                if let PhysicalKey::Code(code) = key.physical_key {
                    if pressed && code == KeyCode::F11 {
                        self.fullscreen = !self.fullscreen;
                        if let Some(win) = &self.window {
                            win.set_fullscreen(self.fullscreen.then_some(Fullscreen::Borderless(None)));
                        }
                        return;
                    }
                    if let Some(app) = &mut self.app {
                        // In menus, only forward Escape (and E when Inventory is open and no text box focused)
                        if !menu_open || code == KeyCode::Escape || code == KeyCode::KeyE {
                            let wants_kb = app.egui_ctx().egui_wants_keyboard_input();
                            if !wants_kb || code == KeyCode::Escape {
                                app.feed_pc_input(&format!("{code:?}"), pressed);
                            }
                        }
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } if !menu_open => {
                if let Some(app) = &mut self.app {
                    app.feed_pc_input(mouse_btn_name(button), state == ElementState::Pressed);
                }
            }
            WindowEvent::MouseWheel { delta, .. } if !menu_open => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => (p.y / 32.0) as f32,
                };
                if let Some(app) = &mut self.app {
                    app.feed_pc_scroll(lines);
                }
            }
            WindowEvent::RedrawRequested => {
                self.sync_cursor_grab();
                if let (Some(win), Some(es), Some(app)) =
                    (&self.window, &mut self.egui_state, &mut self.app)
                {
                    if app.is_menu_open() {
                        let raw = es.take_egui_input(win);
                        app.set_pc_raw_input(raw);
                    } else {
                        // Drain stale egui events while playing
                        let _ = es.take_egui_input(win);
                    }
                    if let Err(e) = app.frame() {
                        eprintln!("render error: {e}");
                        event_loop.exit();
                        return;
                    }
                }
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let local_dir = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Loredrop");
    let _ = std::fs::create_dir_all(&local_dir);

    let event_loop = EventLoop::new().expect("create event loop");
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut launcher = PcLauncher {
        local_dir,
        window: None,
        egui_state: None,
        app: None,
        mouse_grabbed: false,
        fullscreen: false,
    };
    event_loop.run_app(&mut launcher).expect("run Loredrop PC");
}
