//! Browser entry point: binds the canvas, feeds DOM input into the simulation
//! and drives one `requestAnimationFrame` step per call.
//!
//! The JavaScript shell only forwards events; every decision is made in Rust.

#![cfg(target_arch = "wasm32")]

use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use crate::app::App;
use crate::game::entities::InputState;
use crate::game::input::{Action, Bindings, KeyResult};
use crate::gfx::gl::Gl;

/// Held-key bitmask: one bit per [`Action`], so the binding map is the only
/// place that knows which physical keys drive the game.
#[inline]
fn bit(a: Action) -> u32 {
    1u32 << a.index()
}

/// One-shot events queued between frames.
#[derive(Default)]
struct Pending {
    fire: bool,
    reload: bool,
    enter: bool,
    toggle_hud: bool,
    toggle_weather: bool,
    weapon_sel: Option<usize>,
    cycle: i32,
    mouse_dx: f32,
    mouse_dy: f32,
    wheel: f32,
    restart: bool,
}

#[wasm_bindgen]
pub struct Liberty {
    app: App,
    keys: u32,
    left_mouse: bool,
    right_mouse: bool,
    pending: Pending,
    sfx: Sfx,
    /// Bindings version already written to localStorage.
    saved_version: u32,
}

#[wasm_bindgen]
impl Liberty {
    /// Create the game on `canvas`. Throws a JS error when WebGL2 is missing.
    #[wasm_bindgen(constructor)]
    pub fn new(canvas: HtmlCanvasElement, width: u32, height: u32) -> Result<Liberty, JsValue> {
        console_error_panic_hook_once();
        let gl = Gl::from_canvas(&canvas).map_err(|e| JsValue::from_str(&e))?;
        let app = App::new(gl, width.max(1) as i32, height.max(1) as i32, 20240615)
            .map_err(|e| JsValue::from_str(&e))?;
        let mut app = app;
        if let Some(b) = load_bindings() {
            app.game.bindings = b;
        }
        Ok(Liberty {
            app,
            keys: 0,
            left_mouse: false,
            right_mouse: false,
            pending: Pending::default(),
            sfx: Sfx::new(),
            saved_version: 0,
        })
    }

    /// Resize the render target (canvas backing-store pixels).
    pub fn resize(&mut self, width: u32, height: u32) {
        self.app.resize(width.max(1) as i32, height.max(1) as i32);
    }

    /// Key down/up. `code` is a `KeyboardEvent.code` value.
    pub fn key(&mut self, code: &str, down: bool) {
        // Number keys pick a weapon directly (not rebindable).
        if down
            && !self.app.game.menu_open
            && !self.app.game.cheat_open
            && self.app.game.rebinding.is_none()
            && code.starts_with("Digit")
        {
            if let Ok(n) = code["Digit".len()..].parse::<usize>() {
                if (1..=6).contains(&n) {
                    self.pending.weapon_sel = Some(n - 1);
                }
            }
        }

        match self.app.game.map_key(code, down) {
            KeyResult::Action(action) => {
                if action.is_one_shot() {
                    if down {
                        match action {
                            Action::Reload => self.pending.reload = true,
                            Action::EnterCar => self.pending.enter = true,
                            Action::PrevWeapon => self.pending.cycle = -1,
                            Action::NextWeapon => self.pending.cycle = 1,
                            Action::ToggleHud => self.pending.toggle_hud = true,
                            Action::ToggleWeather => self.pending.toggle_weather = true,
                            _ => {}
                        }
                    }
                } else if down {
                    self.keys |= bit(action);
                } else {
                    self.keys &= !bit(action);
                }
            }
            KeyResult::Consumed => {
                // The menu took the event; drop held movement so the hero stops.
                self.keys = 0;
            }
            KeyResult::None => {}
        }

        // Persist any rebinding immediately.
        if self.app.game.bindings_version != self.saved_version {
            self.saved_version = self.app.game.bindings_version;
            save_bindings(&self.app.game.bindings);
        }
    }

    /// Mouse button down/up (0 = left, 2 = right).
    pub fn mouse_button(&mut self, button: i32, down: bool) {
        // Menus and the cheat console swallow clicks.
        if self.app.game.menu_open || self.app.game.cheat_open {
            self.left_mouse = false;
            self.right_mouse = false;
            return;
        }
        match button {
            0 => {
                self.left_mouse = down;
                if down {
                    self.pending.fire = true;
                }
            }
            2 => self.right_mouse = down,
            _ => {}
        }
    }

    /// Relative pointer motion while pointer-locked.
    pub fn mouse_move(&mut self, dx: f32, dy: f32) {
        self.pending.mouse_dx += dx;
        self.pending.mouse_dy += dy;
    }

    /// Mouse wheel: zoom the camera / the sniper scope.
    pub fn wheel(&mut self, delta: f32) {
        self.pending.wheel += delta;
    }

    /// Create and resume the audio context. Call this from a user gesture
    /// (the Start button), otherwise browsers keep audio suspended.
    pub fn unlock_audio(&mut self) {
        self.sfx.unlock();
    }

    /// Open the controls / settings overlay (touch devices have no Esc key).
    pub fn open_settings(&mut self) {
        self.app.game.menu_open = true;
        self.app.game.menu_sel = 0;
        self.keys = 0;
    }

    /// Start a fresh city.
    pub fn restart(&mut self) {
        self.pending.restart = true;
    }

    pub fn paused(&self) -> bool {
        self.app.game.menu_open
    }

    /// Advance and draw one frame. `dt` is seconds since the previous frame.
    pub fn tick(&mut self, dt: f32) {
        // The settings overlay pauses the world but keeps drawing.
        if self.app.game.menu_open {
            self.app.render();
            self.pending.mouse_dx = 0.0;
            self.pending.mouse_dy = 0.0;
            return;
        }

        let held = |a: Action| (self.keys & bit(a)) != 0;
        let mut input = InputState {
            forward: 0.0,
            strafe: 0.0,
            jump: held(Action::Jump),
            sprint: held(Action::Sprint),
            crouch: held(Action::Crouch),
            crawl: held(Action::Crawl),
            roll: held(Action::Roll),
            fire: self.left_mouse || self.pending.fire,
            aim: self.right_mouse,
            reload: self.pending.reload,
            enter: self.pending.enter,
            mouse_dx: self.pending.mouse_dx,
            mouse_dy: self.pending.mouse_dy,
            wheel: self.pending.wheel,
            weapon_sel: self.pending.weapon_sel,
            cycle: self.pending.cycle,
            toggle_hud: self.pending.toggle_hud,
            toggle_weather: self.pending.toggle_weather,
            toggle_map: false,
            pause: false,
        };
        if held(Action::Forward) {
            input.forward += 1.0;
        }
        if held(Action::Back) {
            input.forward -= 1.0;
        }
        if held(Action::Right) {
            input.strafe += 1.0;
        }
        if held(Action::Left) {
            input.strafe -= 1.0;
        }

        self.app.step(dt, &input);

        // Drain this frame's sound cues into the synthesiser.
        if !self.app.game.sounds.is_empty() {
            self.sfx.budget = 6;
            let cues: Vec<crate::game::Sound> = self.app.game.sounds.drain(..).collect();
            for cue in cues {
                self.sfx.play(cue);
            }
        }

        self.app.render();

        // Clear one-shots; keep held keys and mouse buttons.
        self.pending.fire = false;
        self.pending.reload = false;
        self.pending.enter = false;
        self.pending.toggle_hud = false;
        self.pending.toggle_weather = false;
        self.pending.weapon_sel = None;
        self.pending.cycle = 0;
        self.pending.mouse_dx = 0.0;
        self.pending.mouse_dy = 0.0;
        self.pending.wheel = 0.0;
    }

    /// A compact status line for the page chrome (not the in-game HUD).
    pub fn status(&self) -> String {
        let g = &self.app.game;
        format!(
            "{} | ${} | {} hp | {}* | {} npcs {} cars | {} tris",
            g.hud.clock,
            g.player.money as i64,
            g.player.health as i64,
            g.hud.wanted,
            g.npcs.len(),
            g.cars.len(),
            self.app.dm.solid.tri_count()
        )
    }
}

const BINDINGS_KEY: &str = "liberty.bindings.v1";

fn load_bindings() -> Option<Bindings> {
    let storage = web_sys::window()?.local_storage().ok()??;
    let raw = storage.get_item(BINDINGS_KEY).ok()??;
    Some(Bindings::decode(&raw))
}

fn save_bindings(b: &Bindings) {
    if let Some(win) = web_sys::window() {
        if let Ok(Some(storage)) = win.local_storage() {
            let _ = storage.set_item(BINDINGS_KEY, &b.encode());
        }
    }
}

/// Install a panic hook that logs to the browser console exactly once.
fn console_error_panic_hook_once() {
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        std::panic::set_hook(Box::new(|info| {
            let msg = format!("liberty panic: {info}");
            web_sys::console::error_1(&JsValue::from_str(&msg));
        }));
    });
}

/// Touch control hook: feed a virtual joystick and fire button.
#[wasm_bindgen]
impl Liberty {
    /// Left stick: `x`/`y` in -1..1 (y up = forward).
    pub fn stick(&mut self, x: f32, y: f32) {
        let movement = bit(Action::Forward) | bit(Action::Back) | bit(Action::Left) | bit(Action::Right);
        let mut keys = self.keys & !movement;
        if y > 0.35 {
            keys |= bit(Action::Forward);
        } else if y < -0.35 {
            keys |= bit(Action::Back);
        }
        if x > 0.35 {
            keys |= bit(Action::Right);
        } else if x < -0.35 {
            keys |= bit(Action::Left);
        }
        self.keys = keys;
    }

    /// On-screen directional pad: hold one action by name.
    ///
    /// `name` is one of `forward`, `back`, `left`, `right`, `jump`, `sprint`,
    /// `roll`, `crouch`, `crawl`. The pad is independent of the key bindings,
    /// so rebinding the keyboard never breaks the touch controls.
    pub fn hold_action(&mut self, name: &str, down: bool) {
        let action = match name {
            "forward" => Action::Forward,
            "back" => Action::Back,
            "left" => Action::Left,
            "right" => Action::Right,
            "jump" => Action::Jump,
            "sprint" => Action::Sprint,
            "roll" => Action::Roll,
            "crouch" => Action::Crouch,
            "crawl" => Action::Crawl,
            _ => return,
        };
        if down {
            self.keys |= bit(action);
        } else {
            self.keys &= !bit(action);
        }
    }

    /// Tap-to-fire from touch devices.
    pub fn tap_fire(&mut self) {
        self.pending.fire = true;
    }

    /// True when the browser context has been lost (the shell reloads the page).
    pub fn context_lost(&self) -> bool {
        self.app.renderer.gl().context_lost()
    }
}

// ---------------------------------------------------------------------------
// Procedural sound
// ---------------------------------------------------------------------------

/// A tiny WebAudio synthesiser. Every cue is generated from filtered noise and
/// short envelopes, so the game still ships with no audio files.
///
/// All calls swallow JS errors: if audio is blocked the game simply stays quiet.
struct Sfx {
    ctx: Option<web_sys::AudioContext>,
    noise: Option<web_sys::AudioBuffer>,
    master: Option<web_sys::GainNode>,
    rng: crate::rng::Rng,
    /// Cues are dropped once we exceed this many voices in a single frame.
    budget: u32,
}

impl Sfx {
    fn new() -> Sfx {
        Sfx { ctx: None, noise: None, master: None, rng: crate::rng::Rng::new(0xC0FFEE), budget: 0 }
    }

    /// Create the context. Must be called from a user gesture.
    fn unlock(&mut self) {
        if self.ctx.is_some() {
            return;
        }
        let ctx = match web_sys::AudioContext::new() {
            Ok(c) => c,
            Err(_) => return,
        };
        let _ = ctx.resume();

        // One second of white noise, reused by every noisy cue.
        let rate = ctx.sample_rate();
        let len = (rate * 1.0) as u32;
        if let Ok(buf) = ctx.create_buffer(1, len, rate) {
            let mut samples = vec![0.0f32; len as usize];
            let mut rng = crate::rng::Rng::new(0x51F7);
            for s in samples.iter_mut() {
                *s = rng.range(-1.0, 1.0);
            }
            let _ = buf.copy_to_channel(&mut samples, 0);
            self.noise = Some(buf);
        }

        if let Ok(master) = ctx.create_gain() {
            master.gain().set_value(0.55);
            let _ = master.connect_with_audio_node(&ctx.destination());
            self.master = Some(master);
        }

        self.ctx = Some(ctx);
    }

    /// Play one cue. Silently does nothing when audio is unavailable.
    fn play(&mut self, cue: crate::game::Sound) {
        if self.budget == 0 {
            return;
        }
        self.budget -= 1;
        let Some(ctx) = self.ctx.as_ref() else { return };
        let Some(master) = self.master.as_ref() else { return };
        let now = ctx.current_time();

        // (noise playback rate, filter cutoff, attack, decay, peak gain)
        let (rate, cutoff, attack, decay, peak) = match cue {
            crate::game::Sound::Gunshot => (1.0, 2200.0, 0.002, 0.085, 0.55),
            crate::game::Sound::Sniper => (0.62, 950.0, 0.002, 0.30, 0.85),
            crate::game::Sound::MeleeHit => (1.3, 4200.0, 0.001, 0.045, 0.30),
            crate::game::Sound::Explosion => (0.34, 320.0, 0.006, 0.85, 1.0),
            crate::game::Sound::BodyHit => (0.8, 900.0, 0.002, 0.09, 0.28),
            crate::game::Sound::CarCrash => (0.5, 1400.0, 0.003, 0.28, 0.6),
            crate::game::Sound::PlayerHurt => (0.7, 620.0, 0.004, 0.22, 0.5),
            crate::game::Sound::Pickup => (1.6, 5200.0, 0.001, 0.05, 0.22),
            crate::game::Sound::Siren => (1.0, 1500.0, 0.01, 0.35, 0.4),
            crate::game::Sound::Success => (1.0, 3000.0, 0.01, 0.60, 0.4),
        };

        // --- noise burst through a low-pass -------------------------------
        if let (Some(buf), Ok(src)) = (self.noise.as_ref(), ctx.create_buffer_source()) {
            if let Ok(filter) = ctx.create_biquad_filter() {
                if let Ok(gain) = ctx.create_gain() {
                    src.set_buffer(Some(buf));
                    let jitter = self.rng.range(0.92, 1.08);
                    src.playback_rate().set_value(rate * jitter);
                    let _ = src.start_with_when(now);

                    filter.set_type(web_sys::BiquadFilterType::Lowpass);
                    filter.frequency().set_value(cutoff);
                    filter.q().set_value(0.9);

                    let g = gain.gain();
                    let _ = g.set_value_at_time(0.0001, now);
                    let peak = peak * self.rng.range(0.85, 1.0);
                    let _ = g.linear_ramp_to_value_at_time(peak, now + attack);
                    let _ = g.exponential_ramp_to_value_at_time(0.0001, now + attack + decay);

                    let _ = src.connect_with_audio_node(&filter);
                    let _ = filter.connect_with_audio_node(&gain);
                    let _ = gain.connect_with_audio_node(master);
                }
            }
        }

        // --- tonal layer --------------------------------------------------
        // A pitched thump for explosions, a bright chirp for pickups and
        // a rising triad for a completed mission.
        let tone: Option<(f32, f32, f64, f64)> = match cue {
            crate::game::Sound::Explosion => Some((78.0, 28.0, 0.03, 0.7)),
            crate::game::Sound::Sniper => Some((240.0, 60.0, 0.005, 0.25)),
            crate::game::Sound::Gunshot => Some((300.0, 110.0, 0.004, 0.12)),
            crate::game::Sound::Pickup => Some((880.0, 1320.0, 0.004, 0.13)),
            crate::game::Sound::Success => Some((523.25, 1046.5, 0.02, 0.55)),
            _ => None,
        };
        if let Some((f0, f1, a, d)) = tone {
            if let Ok(osc) = ctx.create_oscillator() {
                if let Ok(gain) = ctx.create_gain() {
                    osc.set_type(web_sys::OscillatorType::Triangle);
                    let freq = osc.frequency();
                    let _ = freq.set_value_at_time(f0, now);
                    let _ = freq.exponential_ramp_to_value_at_time(f1.max(1.0), now + a + d * 0.7);
                    let g = gain.gain();
                    let _ = g.set_value_at_time(0.0001, now);
                    let _ = g.linear_ramp_to_value_at_time(peak * 0.5, now + a);
                    let _ = g.exponential_ramp_to_value_at_time(0.0001, now + a + d);
                    let _ = osc.connect_with_audio_node(&gain);
                    let _ = gain.connect_with_audio_node(master);
                    let _ = osc.start_with_when(now);
                    let _ = osc.stop_with_when(now + a + d + 0.05);
                }
            }
        }
    }
}
