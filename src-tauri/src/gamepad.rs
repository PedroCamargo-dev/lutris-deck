use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use gilrs::{Axis, Button, EventType, Gilrs};
use lutris_core::GamepadStatus;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::deck_settings::{self, ControllerMap, PhysicalButton, map_button};

/// Evento normalizado enviado à UI. A UI nunca fala com o `gilrs`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum GamepadMessage {
    Nav {
        direction: String,
    },
    Button {
        button: String,
        physical: PhysicalButton,
    },
    /// Guide segurado com um jogo em execução: o Deck foi reaberto.
    Return,
    Connected {
        name: String,
        family: String,
        vendor: Option<u16>,
        product: Option<u16>,
    },
    Disconnected,
    Unavailable {
        reason: String,
    },
}

#[derive(Clone)]
pub struct GamepadState {
    pub status: Arc<Mutex<GamepadStatus>>,
    /// Fica `true` enquanto um jogo roda: o Deck solta o controle.
    pub paused: Arc<AtomicBool>,
    /// Mapeamento atual; a thread do `gilrs` lê a cada evento, então salvar
    /// os ajustes aplica na hora, sem reiniciar o Deck.
    pub mapping: Arc<RwLock<ControllerMap>>,
}

impl GamepadState {
    pub fn new() -> Self {
        Self {
            status: Arc::new(Mutex::new(GamepadStatus::default())),
            paused: Arc::new(AtomicBool::new(false)),
            mapping: Arc::new(RwLock::new(deck_settings::load_deck_settings().controller)),
        }
    }
}

impl Default for GamepadState {
    fn default() -> Self {
        Self::new()
    }
}

/// Lê o controle no Rust (evdev/udev via gilrs), não no WebKit.
pub fn start(app: AppHandle, state: GamepadState) {
    std::thread::Builder::new()
        .name("lutris-deck-gamepad".into())
        .spawn(move || run(app, state))
        .expect("não foi possível iniciar a thread do controle");
}

fn run(app: AppHandle, state: GamepadState) {
    let mut gilrs = match Gilrs::new() {
        Ok(gilrs) => gilrs,
        Err(error) => {
            let _ = app.emit(
                "gamepad://event",
                GamepadMessage::Unavailable {
                    reason: error.to_string(),
                },
            );
            return;
        }
    };

    refresh_status(&gilrs, &state.status, &app);

    let mut nav = Repeater::new();
    let mut axis_x = 0.0_f32;
    let mut axis_y = 0.0_f32;
    let mut dpad_state = DPad::default();
    let mut dpad_latch: Option<&'static str> = None;
    let mut guide_since: Option<Instant> = None;
    let mut guide_consumed = false;

    loop {
        let paused = state.paused.load(Ordering::SeqCst);
        if !paused {
            guide_since = None;
            guide_consumed = false;
        }

        while let Some(event) = gilrs.next_event() {
            if paused {
                // Com o jogo em execução, o Deck não navega nem rouba input.
                // Só observa o Guide para reabrir/fechar o Deck.
                match event.event {
                    EventType::ButtonPressed(Button::Mode, _) => {
                        guide_since = Some(Instant::now());
                        guide_consumed = false;
                    }
                    EventType::ButtonReleased(Button::Mode, _) => {
                        guide_since = None;
                        guide_consumed = false;
                    }
                    _ => {}
                }
                continue;
            }
            match event.event {
                EventType::Connected => {
                    refresh_status(&gilrs, &state.status, &app);
                }
                EventType::Disconnected => {
                    nav.reset();
                    axis_x = 0.0;
                    axis_y = 0.0;
                    dpad_state = DPad::default();
                    dpad_latch = None;
                    refresh_status(&gilrs, &state.status, &app);
                    if !state.status.lock().unwrap().connected {
                        let _ = app.emit("gamepad://event", GamepadMessage::Disconnected);
                    }
                }
                EventType::ButtonPressed(button, _) => {
                    let mapped = {
                        let mapping = state.mapping.read().unwrap();
                        map_button(button, &mapping)
                    };
                    if let Some((action, physical)) = mapped {
                        let _ = app.emit(
                            "gamepad://event",
                            GamepadMessage::Button {
                                button: action.to_string(),
                                physical,
                            },
                        );
                    } else if let Some(direction) = dpad_press(button) {
                        dpad_state.set(direction, true);
                        // Um toque rápido pode chegar junto com o release no
                        // mesmo lote; o latch garante que ele não se perca.
                        dpad_latch = Some(direction);
                    }
                }
                EventType::ButtonReleased(button, _) => {
                    if let Some(direction) = dpad_press(button) {
                        dpad_state.set(direction, false);
                    }
                }
                EventType::AxisChanged(axis, value, _) => match axis {
                    Axis::LeftStickX => axis_x = value,
                    Axis::LeftStickY => axis_y = value,
                    Axis::DPadX => {
                        dpad_state.left = value < -0.5;
                        dpad_state.right = value > 0.5;
                    }
                    Axis::DPadY => {
                        dpad_state.up = value < -0.5;
                        dpad_state.down = value > 0.5;
                    }
                    _ => {}
                },
                _ => {}
            }
        }

        if paused {
            if let Some(since) = guide_since {
                if !guide_consumed && since.elapsed() >= Duration::from_millis(1_200) {
                    guide_consumed = true;
                    if let Some(window) = app.get_webview_window("main") {
                        let visible = window.is_visible().unwrap_or(false);
                        if visible {
                            let _ = window.hide();
                        } else {
                            let _ = window.show();
                            let _ = window.set_focus();
                            let _ = app.emit("gamepad://event", GamepadMessage::Return);
                        }
                    }
                }
            }
            axis_x = 0.0;
            axis_y = 0.0;
            nav.reset();
            dpad_state = DPad::default();
            dpad_latch = None;
        } else {
            let direction = axis_direction(axis_x, axis_y)
                .or(dpad_latch)
                .or_else(|| dpad_state.direction())
                .map(str::to_string);
            if let Some(direction) = nav.input(direction.as_deref()) {
                emit_nav(&app, &direction);
            }
            dpad_latch = None;
        }

        std::thread::sleep(Duration::from_millis(if paused { 30 } else { 8 }));
    }
}

fn emit_nav(app: &AppHandle, direction: &str) {
    let _ = app.emit(
        "gamepad://event",
        GamepadMessage::Nav {
            direction: direction.to_string(),
        },
    );
}

fn refresh_status(gilrs: &Gilrs, status: &Arc<Mutex<GamepadStatus>>, app: &AppHandle) {
    if let Some((_, gamepad)) = gilrs.gamepads().find(|(_, gamepad)| gamepad.is_connected()) {
        let name = gamepad.name().to_string();
        let family = family_of(&name).to_string();
        let vendor = gamepad.vendor_id();
        let product = gamepad.product_id();
        {
            let mut guard = status.lock().unwrap();
            guard.connected = true;
            guard.name = Some(name.clone());
            guard.family = Some(family.clone());
        }
        let _ = app.emit(
            "gamepad://event",
            GamepadMessage::Connected {
                name,
                family,
                vendor,
                product,
            },
        );
    } else {
        let mut guard = status.lock().unwrap();
        guard.connected = false;
        guard.name = None;
        guard.family = None;
    }
}

fn dpad_press(button: Button) -> Option<&'static str> {
    Some(match button {
        Button::DPadUp => "up",
        Button::DPadDown => "down",
        Button::DPadLeft => "left",
        Button::DPadRight => "right",
        _ => return None,
    })
}

fn axis_direction(x: f32, y: f32) -> Option<&'static str> {
    const DEADZONE: f32 = 0.55;
    if x.abs() < DEADZONE && y.abs() < DEADZONE {
        return None;
    }
    if x.abs() >= y.abs() {
        Some(if x > 0.0 { "right" } else { "left" })
    } else {
        Some(if y > 0.0 { "down" } else { "up" })
    }
}

fn family_of(name: &str) -> &'static str {
    let name = name.to_lowercase();
    if name.contains("xbox") || name.contains("x-box") {
        "xbox"
    } else if name.contains("dualsense")
        || name.contains("dualshock")
        || name.contains("playstation")
        || name.contains("sony")
        || name.contains("ps4")
        || name.contains("ps5")
    {
        "playstation"
    } else if name.contains("switch")
        || name.contains("joy-con")
        || name.contains("joycon")
        || name.contains("nintendo")
        || name.contains("pro controller")
    {
        "switch"
    } else {
        "generic"
    }
}

#[derive(Default)]
struct DPad {
    up: bool,
    down: bool,
    left: bool,
    right: bool,
}

impl DPad {
    fn set(&mut self, direction: &str, value: bool) {
        match direction {
            "up" => self.up = value,
            "down" => self.down = value,
            "left" => self.left = value,
            "right" => self.right = value,
            _ => {}
        }
    }

    fn direction(&self) -> Option<&'static str> {
        if self.up {
            Some("up")
        } else if self.down {
            Some("down")
        } else if self.left {
            Some("left")
        } else if self.right {
            Some("right")
        } else {
            None
        }
    }
}

struct Repeater {
    direction: Option<String>,
    next_at: Instant,
}

impl Repeater {
    fn new() -> Self {
        Self {
            direction: None,
            next_at: Instant::now(),
        }
    }

    fn input(&mut self, direction: Option<&str>) -> Option<String> {
        match direction {
            None => {
                self.direction = None;
                None
            }
            Some(direction) => {
                if self.direction.as_deref() != Some(direction) {
                    self.direction = Some(direction.to_string());
                    self.next_at = Instant::now() + Duration::from_millis(330);
                    Some(direction.to_string())
                } else if Instant::now() >= self.next_at {
                    self.next_at = Instant::now() + Duration::from_millis(110);
                    Some(direction.to_string())
                } else {
                    None
                }
            }
        }
    }

    fn reset(&mut self) {
        self.direction = None;
    }
}
