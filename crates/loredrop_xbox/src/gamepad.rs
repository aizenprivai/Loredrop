//! Xbox controller input translation for Loredrop.
//!
//! Translates raw gamepad state (sticks, triggers, buttons) into:
//! * `ld_input::InputState` gameplay actions (movement, jump, sneak, sprint,
//!   break/place, hotbar cycling, inventory, journal, F3 overlay),
//! * smooth right-stick camera look with radial deadzone and response curve,
//! * virtual cursor + click synthesis for `egui` screens (inventory, crafting,
//!   furnace, lore tablets, journal, death screen) so every Loredrop screen is
//!   playable from the couch with an Xbox controller.

use ld_input::{Action, Bindings, InputState};

/// Radial deadzone for left and right thumbsticks.
pub const STICK_DEADZONE: f32 = 0.15;
/// Trigger press threshold (0.0..=1.0).
pub const TRIGGER_THRESHOLD: f32 = 0.35;
/// Look speed in equivalent mouse-delta counts per second at full deflection.
pub const LOOK_COUNTS_PER_SEC: f64 = 1600.0;
/// Virtual cursor speed in egui points per second at full stick deflection.
pub const CURSOR_SPEED_PTS_PER_SEC: f32 = 720.0;

/// Platform-independent snapshot of a single Xbox controller.
#[derive(Debug, Clone, Copy, Default)]
pub struct GamepadSnapshot {
    pub connected: bool,
    /// Left stick X (-1 left .. +1 right), Y (-1 down .. +1 up).
    pub left_x: f32,
    pub left_y: f32,
    /// Right stick X (-1 left .. +1 right), Y (-1 down .. +1 up).
    pub right_x: f32,
    pub right_y: f32,
    /// Left and right triggers (0.0 .. 1.0).
    pub left_trigger: f32,
    pub right_trigger: f32,
    pub a: bool,
    pub b: bool,
    pub x: bool,
    pub y: bool,
    pub lb: bool,
    pub rb: bool,
    pub l3: bool,
    pub r3: bool,
    pub menu: bool,
    pub view: bool,
    pub dpad_up: bool,
    pub dpad_down: bool,
    pub dpad_left: bool,
    pub dpad_right: bool,
}

/// Applies a radial deadzone and quadratic response curve to a 2D stick vector.
pub fn filter_stick(x: f32, y: f32, deadzone: f32) -> (f32, f32) {
    let mag = (x * x + y * y).sqrt();
    if mag <= deadzone || !mag.is_finite() {
        return (0.0, 0.0);
    }
    let clamped = mag.min(1.0);
    let norm = ((clamped - deadzone) / (1.0 - deadzone)).clamp(0.0, 1.0);
    // Quadratic curve gives fine precision near center and fast turns at the edge.
    let curved = norm * norm;
    let scale = curved / mag;
    (x * scale, y * scale)
}

/// Menu interaction events synthesized from the Xbox controller for `egui`.
#[derive(Debug, Default)]
pub struct MenuGamepadOutput {
    pub cursor_pos: egui::Pos2,
    pub primary_down: bool,
    pub primary_changed: bool,
    pub secondary_down: bool,
    pub secondary_changed: bool,
    pub scroll_y: f32,
    pub close_requested: bool,
    /// True on the frame the Menu (Start) button is pressed while in-world.
    pub pause_requested: bool,
    /// True on the frame the View (Back) button is pressed while in-world (cycles F5 3rd-person camera).
    pub camera_toggle_requested: bool,
    /// Smooth 360° analog left-stick movement (+1 forward, -1 backward).
    pub move_forward: f32,
    /// Smooth 360° analog left-stick strafe (+1 left, -1 right, Minecraft convention).
    pub move_strafe: f32,
}

/// Tracks previous controller state to emit clean edge-triggered actions and
/// drives the console virtual cursor when a menu is open.
pub struct GamepadDriver {
    prev: GamepadSnapshot,
    cursor: egui::Pos2,
    cursor_initialized: bool,
    bindings: Bindings,
}

impl Default for GamepadDriver {
    fn default() -> Self {
        Self::new()
    }
}

impl GamepadDriver {
    pub fn new() -> Self {
        let mut bindings = Bindings::defaults();
        // Bind Xbox-specific virtual input tokens so InputState edge/hold queues
        // work identically to keyboard/mouse.
        bindings.bind(Action::MoveForward, "PadMoveForward");
        bindings.bind(Action::MoveBackward, "PadMoveBackward");
        bindings.bind(Action::StrafeLeft, "PadStrafeLeft");
        bindings.bind(Action::StrafeRight, "PadStrafeRight");
        bindings.bind(Action::Jump, "PadA");
        bindings.bind(Action::Sneak, "PadB");
        bindings.bind(Action::Sprint, "PadL3");
        bindings.bind(Action::Attack, "PadRT");
        bindings.bind(Action::UseItem, "PadLT");
        bindings.bind(Action::Inventory, "PadY");
        bindings.bind(Action::DropItem, "PadX");
        bindings.bind(Action::Journal, "PadDpadLeft");
        bindings.bind(Action::ToggleDebugOverlay, "PadDpadUp");
        bindings.bind(Action::SwitchGameMode, "PadDpadRight");
        bindings.bind(Action::PickBlock, "PadDpadDown");
        Self {
            prev: GamepadSnapshot::default(),
            cursor: egui::Pos2::new(640.0, 360.0),
            cursor_initialized: false,
            bindings,
        }
    }

    /// Current virtual cursor position (in egui logical points).
    pub fn cursor_pos(&self) -> egui::Pos2 {
        self.cursor
    }

    /// Feeds one frame's `GamepadSnapshot` into `InputState` (in-world) or
    /// produces `MenuGamepadOutput` (when an egui screen is open).
    pub fn update(
        &mut self,
        snap: GamepadSnapshot,
        dt_secs: f32,
        menu_open: bool,
        screen_size_pts: egui::Vec2,
        input: &mut InputState,
    ) -> MenuGamepadOutput {
        if !self.cursor_initialized {
            self.cursor = egui::Pos2::new(screen_size_pts.x * 0.5, screen_size_pts.y * 0.5);
            self.cursor_initialized = true;
        }

        let mut menu_out = MenuGamepadOutput { cursor_pos: self.cursor, ..Default::default() };

        if !snap.connected {
            if self.prev.connected {
                input.release_all();
            }
            self.prev = snap;
            return menu_out;
        }

        let (lx, ly) = filter_stick(snap.left_x, snap.left_y, STICK_DEADZONE);
        let (rx, ry) = filter_stick(snap.right_x, snap.right_y, STICK_DEADZONE);

        if menu_open {
            // Move virtual cursor smoothly with left stick or D-pad.
            let mut dx = lx;
            let mut dy = -ly; // WinRT Y is up; egui Y is down
            if snap.dpad_left {
                dx -= 0.7;
            }
            if snap.dpad_right {
                dx += 0.7;
            }
            if snap.dpad_up {
                dy -= 0.7;
            }
            if snap.dpad_down {
                dy += 0.7;
            }
            self.cursor.x = (self.cursor.x + dx * CURSOR_SPEED_PTS_PER_SEC * dt_secs)
                .clamp(0.0, screen_size_pts.x.max(1.0));
            self.cursor.y = (self.cursor.y + dy * CURSOR_SPEED_PTS_PER_SEC * dt_secs)
                .clamp(0.0, screen_size_pts.y.max(1.0));

            menu_out.cursor_pos = self.cursor;
            menu_out.primary_down = snap.a;
            menu_out.primary_changed = snap.a != self.prev.a;
            menu_out.secondary_down = snap.x;
            menu_out.secondary_changed = snap.x != self.prev.x;
            menu_out.scroll_y = ry * 320.0 * dt_secs;
            menu_out.close_requested =
                (snap.b && !self.prev.b) || (snap.menu && !self.prev.menu) || (snap.y && !self.prev.y);
        } else {
            // Smooth 360° analog movement (fixes 4-way snapping & enables smooth diagonals!)
            menu_out.move_forward = ly;
            menu_out.move_strafe = -lx;
            // Also feed digital bindings for tests & sprint triggers.
            let b = &self.bindings;
            input.handle_input(b, "PadMoveForward", ly > 0.15);
            input.handle_input(b, "PadMoveBackward", ly < -0.15);
            input.handle_input(b, "PadStrafeRight", lx > 0.15);
            input.handle_input(b, "PadStrafeLeft", lx < -0.15);

            input.handle_input(b, "PadA", snap.a);
            input.handle_input(b, "PadB", snap.b);
            input.handle_input(b, "PadL3", snap.l3);
            input.handle_input(b, "PadRT", snap.right_trigger >= TRIGGER_THRESHOLD);
            input.handle_input(b, "PadLT", snap.left_trigger >= TRIGGER_THRESHOLD);
            input.handle_input(b, "PadY", snap.y);
            input.handle_input(b, "PadX", snap.x);
            input.handle_input(b, "PadDpadLeft", snap.dpad_left);
            input.handle_input(b, "PadDpadUp", snap.dpad_up);
            input.handle_input(b, "PadDpadRight", snap.dpad_right);
            input.handle_input(b, "PadDpadDown", snap.dpad_down || snap.r3);

            // Hotbar cycling with LB (previous) / RB (next).
            if snap.lb && !self.prev.lb {
                input.add_scroll(1.0);
            }
            if snap.rb && !self.prev.rb {
                input.add_scroll(-1.0);
            }
            if snap.menu && !self.prev.menu {
                menu_out.pause_requested = true;
            }
            if snap.view && !self.prev.view {
                menu_out.camera_toggle_requested = true;
            }

            // Smooth right-stick camera look.
            if rx != 0.0 || ry != 0.0 {
                let dt = dt_secs as f64;
                // WinRT right_y positive is up; mouse_delta dy positive looks down.
                input.add_mouse_delta(
                    rx as f64 * LOOK_COUNTS_PER_SEC * dt,
                    -ry as f64 * LOOK_COUNTS_PER_SEC * dt,
                );
            }
        }

        self.prev = snap;
        menu_out
    }
}

/// Polls the primary connected Xbox controller via `Windows.Gaming.Input.Gamepad`.
#[cfg(target_os = "windows")]
pub fn poll_primary_gamepad() -> GamepadSnapshot {
    use windows::Gaming::Input::{Gamepad, GamepadButtons};

    let Ok(pads) = Gamepad::Gamepads() else {
        return GamepadSnapshot::default();
    };
    let Ok(count) = pads.Size() else {
        return GamepadSnapshot::default();
    };
    if count == 0 {
        return GamepadSnapshot::default();
    }
    let Ok(pad) = pads.GetAt(0) else {
        return GamepadSnapshot::default();
    };
    let Ok(r) = pad.GetCurrentReading() else {
        return GamepadSnapshot::default();
    };
    let btn = |flag: GamepadButtons| (r.Buttons.0 & flag.0) != 0;
    GamepadSnapshot {
        connected: true,
        left_x: r.LeftThumbstickX as f32,
        left_y: r.LeftThumbstickY as f32,
        right_x: r.RightThumbstickX as f32,
        right_y: r.RightThumbstickY as f32,
        left_trigger: r.LeftTrigger as f32,
        right_trigger: r.RightTrigger as f32,
        a: btn(GamepadButtons::A),
        b: btn(GamepadButtons::B),
        x: btn(GamepadButtons::X),
        y: btn(GamepadButtons::Y),
        lb: btn(GamepadButtons::LeftShoulder),
        rb: btn(GamepadButtons::RightShoulder),
        l3: btn(GamepadButtons::LeftThumbstick),
        r3: btn(GamepadButtons::RightThumbstick),
        menu: btn(GamepadButtons::Menu),
        view: btn(GamepadButtons::View),
        dpad_up: btn(GamepadButtons::DPadUp),
        dpad_down: btn(GamepadButtons::DPadDown),
        dpad_left: btn(GamepadButtons::DPadLeft),
        dpad_right: btn(GamepadButtons::DPadRight),
    }
}

#[cfg(not(target_os = "windows"))]
pub fn poll_primary_gamepad() -> GamepadSnapshot {
    GamepadSnapshot::default()
}

/// Phase 15 #15: Tactile Xbox Controller Rumble driver using WinRT `Gamepad::SetVibration`.
#[derive(Debug, Default)]
pub struct RumbleDriver {
    left_motor: f64,
    right_motor: f64,
    remaining_secs: f32,
    active: bool,
}

impl RumbleDriver {
    pub fn pulse(&mut self, left: f64, right: f64, duration_secs: f32) {
        self.left_motor = self.left_motor.max(left.clamp(0.0, 1.0));
        self.right_motor = self.right_motor.max(right.clamp(0.0, 1.0));
        self.remaining_secs = self.remaining_secs.max(duration_secs.max(0.0));
        self.active = true;
        set_primary_vibration(self.left_motor, self.right_motor);
    }

    pub fn update(&mut self, dt_secs: f32, enabled: bool) {
        if !enabled {
            if self.active {
                self.stop();
            }
            return;
        }
        if !self.active {
            return;
        }
        self.remaining_secs -= dt_secs;
        if self.remaining_secs <= 0.0 {
            self.stop();
        }
    }

    pub fn stop(&mut self) {
        self.left_motor = 0.0;
        self.right_motor = 0.0;
        self.remaining_secs = 0.0;
        self.active = false;
        set_primary_vibration(0.0, 0.0);
    }
}

#[cfg(target_os = "windows")]
pub fn set_primary_vibration(left_motor: f64, right_motor: f64) {
    use windows::Gaming::Input::{Gamepad, GamepadVibration};

    let Ok(pads) = Gamepad::Gamepads() else { return };
    let Ok(count) = pads.Size() else { return };
    if count == 0 {
        return;
    }
    let Ok(pad) = pads.GetAt(0) else { return };
    let vib = GamepadVibration {
        LeftMotor: left_motor.clamp(0.0, 1.0),
        RightMotor: right_motor.clamp(0.0, 1.0),
        LeftTrigger: 0.0,
        RightTrigger: 0.0,
    };
    let _ = pad.SetVibration(vib);
}

#[cfg(not(target_os = "windows"))]
pub fn set_primary_vibration(_left_motor: f64, _right_motor: f64) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deadzone_suppresses_small_drift_and_preserves_full_deflection() {
        assert_eq!(filter_stick(0.05, -0.08, STICK_DEADZONE), (0.0, 0.0));
        let (x, y) = filter_stick(1.0, 0.0, STICK_DEADZONE);
        assert!((x - 1.0).abs() < 1e-5);
        assert!(y.abs() < 1e-5);
    }

    #[test]
    fn gameplay_buttons_and_hotbar_bumpers_map_to_actions() {
        let mut drv = GamepadDriver::new();
        let mut input = InputState::new();
        let snap = GamepadSnapshot {
            connected: true,
            left_y: 0.9,
            right_x: 0.5,
            right_trigger: 0.8,
            a: true,
            rb: true,
            ..Default::default()
        };
        drv.update(snap, 1.0 / 60.0, false, egui::Vec2::new(1280.0, 720.0), &mut input);
        assert!(input.is_held(Action::MoveForward));
        assert!(input.is_held(Action::Jump));
        assert!(input.is_held(Action::Attack));
        assert_eq!(input.take_scroll(), -1);
        let (dx, dy) = input.take_mouse_delta();
        assert!(dx > 0.0);
        assert!(dy.abs() < 1e-6);
    }

    #[test]
    fn menu_mode_moves_virtual_cursor_and_emits_clicks() {
        let mut drv = GamepadDriver::new();
        let mut input = InputState::new();
        let screen = egui::Vec2::new(1280.0, 720.0);
        let snap = GamepadSnapshot { connected: true, left_x: 1.0, a: true, ..Default::default() };
        let out = drv.update(snap, 0.1, true, screen, &mut input);
        assert!(out.cursor_pos.x > 640.0);
        assert!(out.primary_down && out.primary_changed);
        assert!(!out.close_requested);

        let close_snap = GamepadSnapshot { connected: true, b: true, ..Default::default() };
        let out2 = drv.update(close_snap, 0.016, true, screen, &mut input);
        assert!(out2.close_requested);
    }
}
