//! WinRT `CoreApplication` / `CoreWindow` host and `raw-window-handle` bridge
//! for `wgpu` DirectX 12 on Xbox Series S Developer Mode (UWP).

#![cfg(target_os = "windows")]

use crate::xbox_app::XboxApp;
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle,
    WinRtWindowHandle, WindowHandle, WindowsDisplayHandle,
};
use std::cell::RefCell;
use std::path::PathBuf;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use windows::ApplicationModel::Activation::IActivatedEventArgs;
use windows::ApplicationModel::Core::{
    CoreApplication, CoreApplicationView, IFrameworkView, IFrameworkView_Impl, IFrameworkViewSource,
    IFrameworkViewSource_Impl,
};
use windows::ApplicationModel::{Package, SuspendingEventArgs};
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Display::DisplayInformation;
use windows::Storage::ApplicationData;
use windows::UI::Core::{
    BackRequestedEventArgs, CoreProcessEventsOption, CoreWindow, CoreWindowEventArgs,
    SystemNavigationManager, WindowSizeChangedEventArgs,
};
use windows_core::{Interface, Ref, Result, implement};

/// Wrapper around a WinRT `CoreWindow` that implements `raw-window-handle`
/// (`WinRtWindowHandle`) so `ld_render::Renderer` can create a DX12 swapchain
/// directly on the UWP `CoreWindow`.
#[derive(Debug, Clone)]
pub struct CoreWindowHandle {
    window: CoreWindow,
}

// SAFETY: CoreWindow is an agile WinRT COM object owned by the UI thread; wgpu
// only reads its raw IUnknown pointer during surface creation on that thread.
unsafe impl Send for CoreWindowHandle {}
unsafe impl Sync for CoreWindowHandle {}

impl CoreWindowHandle {
    pub fn new(window: CoreWindow) -> Self {
        Self { window }
    }
}

impl HasWindowHandle for CoreWindowHandle {
    fn window_handle(&self) -> std::result::Result<WindowHandle<'_>, HandleError> {
        let raw = self.window.as_raw();
        let ptr = NonNull::new(raw).ok_or(HandleError::Unavailable)?;
        let handle = WinRtWindowHandle::new(ptr);
        // SAFETY: `self.window` keeps the COM reference alive for the lifetime of `&self`.
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::WinRt(handle)) })
    }
}

impl HasDisplayHandle for CoreWindowHandle {
    fn display_handle(&self) -> std::result::Result<DisplayHandle<'_>, HandleError> {
        let handle = WindowsDisplayHandle::new();
        // SAFETY: WindowsDisplayHandle carries no pointers and is always valid.
        Ok(unsafe { DisplayHandle::borrow_raw(RawDisplayHandle::Windows(handle)) })
    }
}

/// Returns the writable UWP `LocalFolder` path (or `.` as fallback).
pub fn uwp_local_folder() -> PathBuf {
    ApplicationData::Current()
        .and_then(|d| d.LocalFolder())
        .and_then(|f| f.Path())
        .map(|s| PathBuf::from(s.to_string()))
        .unwrap_or_else(|_| PathBuf::from("."))
}

/// Returns the read-only packaged `InstalledLocation\game_assets` path, if available.
pub fn uwp_packaged_assets_dir() -> Option<PathBuf> {
    let root = Package::Current().ok()?.InstalledLocation().ok()?.Path().ok()?;
    let base = PathBuf::from(root.to_string());
    let game_assets = base.join("game_assets");
    if game_assets.is_dir() { Some(game_assets) } else { Some(base.join("assets")) }
}

fn core_window_physical_size(window: &CoreWindow) -> (u32, u32) {
    let bounds = window.Bounds().unwrap_or_default();
    let dpi_scale =
        DisplayInformation::GetForCurrentView().and_then(|d| d.RawPixelsPerViewPixel()).unwrap_or(1.0) as f32;
    let w = (bounds.Width * dpi_scale).round().max(1.0) as u32;
    let h = (bounds.Height * dpi_scale).round().max(1.0) as u32;
    (w, h)
}

#[implement(IFrameworkViewSource)]
pub struct LoredropViewSource;

impl IFrameworkViewSource_Impl for LoredropViewSource_Impl {
    fn CreateView(&self) -> Result<IFrameworkView> {
        Ok(LoredropView {
            window: RefCell::new(None),
            app: RefCell::new(None),
            closed: Arc::new(AtomicBool::new(false)),
            suspend_requested: Arc::new(AtomicBool::new(false)),
            pending_size: Arc::new(Mutex::new(None)),
        }
        .into())
    }
}

#[implement(IFrameworkView)]
struct LoredropView {
    window: RefCell<Option<CoreWindow>>,
    app: RefCell<Option<XboxApp>>,
    closed: Arc<AtomicBool>,
    suspend_requested: Arc<AtomicBool>,
    pending_size: Arc<Mutex<Option<(u32, u32)>>>,
}

impl IFrameworkView_Impl for LoredropView_Impl {
    fn Initialize(&self, application_view: Ref<'_, CoreApplicationView>) -> Result<()> {
        if let Some(view) = application_view.as_ref() {
            let _ = view.Activated(&TypedEventHandler::<CoreApplicationView, IActivatedEventArgs>::new(
                move |_, _| {
                    if let Ok(win) = CoreWindow::GetForCurrentThread() {
                        let _ = win.Activate();
                    }
                    Ok(())
                },
            ));
        }

        let suspend_flag = Arc::clone(&self.suspend_requested);
        let _ = CoreApplication::Suspending(&windows::Foundation::EventHandler::<SuspendingEventArgs>::new(
            move |_, args| {
                let deferral = args
                    .as_ref()
                    .and_then(|a| a.SuspendingOperation().ok())
                    .and_then(|o| o.GetDeferral().ok());
                suspend_flag.store(true, Ordering::SeqCst);
                if let Some(d) = deferral {
                    let _ = d.Complete();
                }
                Ok(())
            },
        ));
        Ok(())
    }

    fn SetWindow(&self, window: Ref<'_, CoreWindow>) -> Result<()> {
        let Some(win) = window.as_ref() else {
            return Ok(());
        };
        *self.window.borrow_mut() = Some(win.clone());

        let closed = Arc::clone(&self.closed);
        let _ = win.Closed(&TypedEventHandler::<CoreWindow, CoreWindowEventArgs>::new(move |_, _| {
            closed.store(true, Ordering::SeqCst);
            Ok(())
        }));

        let pending_size = Arc::clone(&self.pending_size);
        let _ = win.SizeChanged(&TypedEventHandler::<CoreWindow, WindowSizeChangedEventArgs>::new(
            move |sender, _| {
                if let Some(w) = sender.as_ref()
                    && let Ok(mut slot) = pending_size.lock()
                {
                    *slot = Some(core_window_physical_size(w));
                }
                Ok(())
            },
        ));
        Ok(())
    }

    fn Load(&self, _entry_point: &windows_core::HSTRING) -> Result<()> {
        Ok(())
    }

    fn Run(&self) -> Result<()> {
        let Some(win) = self.window.borrow().clone() else {
            return Ok(());
        };
        let _ = win.Activate();

        // Intercept Xbox OS "Back" navigation (the controller B button) so pressing
        // B in-game (sneak / descend / close menu) NEVER suspends or exits the app.
        if let Ok(nav) = SystemNavigationManager::GetForCurrentView() {
            let _ = nav.BackRequested(&windows::Foundation::EventHandler::<BackRequestedEventArgs>::new(
                move |_, args| {
                    if let Some(a) = args.as_ref() {
                        let _ = a.SetHandled(true);
                    }
                    Ok(())
                },
            ));
            log::info!("Registered SystemNavigationManager::BackRequested handler (B-button protected)");
        }

        let size = core_window_physical_size(&win);
        let local_folder = uwp_local_folder();
        let handle = CoreWindowHandle::new(win.clone());

        match XboxApp::new(handle, size, local_folder) {
            Ok(app) => {
                *self.app.borrow_mut() = Some(app);
            }
            Err(e) => {
                log::error!("Fatal: failed to initialize XboxApp: {e}");
                return Ok(());
            }
        }

        let dispatcher = win.Dispatcher()?;
        while !self.closed.load(Ordering::SeqCst) {
            let _ = dispatcher.ProcessEvents(CoreProcessEventsOption::ProcessAllIfPresent);
            if self.suspend_requested.swap(false, Ordering::SeqCst)
                && let Some(app) = self.app.borrow().as_ref()
            {
                app.on_suspend();
            }
            let new_size = self.pending_size.lock().ok().and_then(|mut s| s.take());
            if let Some((w, h)) = new_size
                && let Some(app) = self.app.borrow_mut().as_mut()
            {
                app.resize(w, h);
            }
            if let Some(app) = self.app.borrow_mut().as_mut()
                && let Err(e) = app.frame()
            {
                log::error!("Render error on Xbox: {e}");
                break;
            }
        }
        Ok(())
    }

    fn Uninitialize(&self) -> Result<()> {
        if let Some(app) = self.app.borrow().as_ref() {
            app.on_suspend();
        }
        *self.app.borrow_mut() = None;
        Ok(())
    }
}

/// Launches the UWP `CoreApplication` event loop.
pub fn run_uwp() -> Result<()> {
    let source: IFrameworkViewSource = LoredropViewSource.into();
    CoreApplication::Run(&source)
}
