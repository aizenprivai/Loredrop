//! Runs the exact `XboxApp` UI, Iris `.zip` shader loader, Minimap, Mods, and
//! 13-screenshot visual autotest directly on Windows PC (DirectX 12) without
//! interrupting the physical Xbox TV screen!

use loredrop_xbox::xbox_app::XboxApp;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

struct PcAutotestRunner {
    local_dir: PathBuf,
    window: Option<Arc<Window>>,
    app: Option<XboxApp>,
}

impl ApplicationHandler for PcAutotestRunner {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.app.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Loredrop Xbox Edition — PC Visual Autotest")
            .with_inner_size(PhysicalSize::new(1280, 720));
        let window = Arc::new(event_loop.create_window(attrs).expect("create PC autotest window"));
        let size = window.inner_size();
        let app = XboxApp::new(Arc::clone(&window), (size.width, size.height), self.local_dir.clone())
            .expect("XboxApp::new on PC DX12");
        self.window = Some(window);
        self.app = Some(app);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(sz) => {
                if let Some(app) = &mut self.app {
                    app.resize(sz.width, sz.height);
                }
            }
            WindowEvent::RedrawRequested => {
                if let Some(app) = &mut self.app {
                    if let Err(e) = app.frame() {
                        eprintln!("frame error: {e}");
                        event_loop.exit();
                        return;
                    }
                    if app.autotest_finished() {
                        println!("PC visual autotest complete! Shots in: {}", self.local_dir.join("test_shots").display());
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

/// Seeds a minimal valid Iris `.zip` shaderpack in `shaderpacks/` so the PC autotest
/// exercises real `.zip` discovery, `shaders.properties`, `naga` GLSL->WGSL, and 2048px shadows.
fn seed_sample_iris_zip(shaderpacks_dir: &std::path::Path) {
    let _ = std::fs::create_dir_all(shaderpacks_dir);
    let zip_path = shaderpacks_dir.join("sample-iris-pack.zip");
    if zip_path.is_file() {
        return;
    }
    if let Ok(f) = std::fs::File::create(&zip_path) {
        let mut zw = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default();
        let _ = zw.start_file("SampleIris/shaders/shaders.properties", opts);
        let _ = zw.write_all(b"clouds=fancy\nambientOcclusionLevel=0.90\n");
        let _ = zw.start_file("SampleIris/shaders/final.fsh", opts);
        let _ = zw.write_all(
            br#"#version 150
uniform sampler2D colortex0;
varying vec2 texcoord;
const int shadowMapResolution = 2048;
const float shadowDistance = 96.0;
const float sunPathRotation = -35.0;
#define SATURATION 1.15
#define EXPOSURE 1.20
void main() {
    vec3 c = texture2D(colortex0, texcoord).rgb;
    gl_FragColor = vec4(c, 1.0);
}
"#,
        );
        let _ = zw.finish();
    }
}

fn main() {
    let local_dir = std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("target")
        .join("pc_autotest");
    let _ = std::fs::create_dir_all(&local_dir);
    let _ = std::fs::write(local_dir.join("autotest.cmd"), "run\n");
    seed_sample_iris_zip(&local_dir.join("shaderpacks"));

    let event_loop = EventLoop::new().expect("create event loop");
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut runner = PcAutotestRunner { local_dir, window: None, app: None };
    event_loop.run_app(&mut runner).expect("run PC autotest");
}
