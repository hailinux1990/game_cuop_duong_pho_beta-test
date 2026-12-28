//! Headless native build: renders the real game through Mesa/llvmpipe and
//! writes PNG screenshots. Used to verify the visuals without a browser.
//!
//! ```text
//! cargo run --release --bin liberty-native -- --out shots --all
//! cargo run --release --bin liberty-native -- --out shot.png --scene night
//! ```

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    imp::run();
}

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use std::io::Write;
    use std::path::PathBuf;

    use liberty::app::App;
    use liberty::game::entities::{CarRole, InputState, NpcKind};
    use liberty::game::Weather;
    use liberty::gfx::gl::{self, Gl};
    use liberty::math::Vec3;

    // ---------------------------------------------------------------
    // A minimal PNG writer (zlib stored blocks, no external crates)
    // ---------------------------------------------------------------

    fn crc32(data: &[u8]) -> u32 {
        let mut table = [0u32; 256];
        for (n, slot) in table.iter_mut().enumerate() {
            let mut c = n as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            *slot = c;
        }
        let mut crc = 0xFFFF_FFFFu32;
        for &b in data {
            crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
        }
        crc ^ 0xFFFF_FFFF
    }

    fn adler32(data: &[u8]) -> u32 {
        let mut a = 1u32;
        let mut b = 0u32;
        for &x in data {
            a = (a + x as u32) % 65521;
            b = (b + a) % 65521;
        }
        (b << 16) | a
    }

    /// zlib stream built from uncompressed (stored) deflate blocks.
    fn zlib_store(raw: &[u8]) -> Vec<u8> {
        let mut out = vec![0x78u8, 0x01];
        let mut i = 0usize;
        while i < raw.len() {
            let n = (raw.len() - i).min(65535);
            let last = if i + n >= raw.len() { 1u8 } else { 0u8 };
            out.push(last);
            out.extend_from_slice(&(n as u16).to_le_bytes());
            out.extend_from_slice(&(!(n as u16)).to_le_bytes());
            out.extend_from_slice(&raw[i..i + n]);
            i += n;
        }
        out.extend_from_slice(&adler32(raw).to_be_bytes());
        out
    }

    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = Vec::with_capacity(4 + data.len());
        body.extend_from_slice(kind);
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc32(&body).to_be_bytes());
    }

    /// Write RGBA8 pixels (already top-down) as a PNG.
    fn write_png(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) -> std::io::Result<()> {
        let mut raw = Vec::with_capacity((w * h * 4 + h) as usize);
        for y in 0..h {
            raw.push(0u8); // filter type: none
            let row = (y * w * 4) as usize;
            raw.extend_from_slice(&rgba[row..row + (w * 4) as usize]);
        }
        let mut out = Vec::new();
        out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&w.to_be_bytes());
        ihdr.extend_from_slice(&h.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
        chunk(&mut out, b"IHDR", &ihdr);
        chunk(&mut out, b"IDAT", &zlib_store(&raw));
        chunk(&mut out, b"IEND", &[]);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut f = std::fs::File::create(path)?;
        f.write_all(&out)
    }

    // ---------------------------------------------------------------
    // Scenes
    // ---------------------------------------------------------------

    struct Scene {
        name: &'static str,
        hour: f32,
        weather: Weather,
        at: Option<Vec3>,
        cam_yaw: f32,
        cam_pitch: f32,
        cam_dist: f32,
        in_car: bool,
        warmup: u32,
        /// Wanted level to set before the warm-up.
        wanted: f32,
        /// Frame the shot on the nearest car so the seated driver is visible.
        closeup: bool,
        /// Stand in front of a thug with the pistol so the reticle locks.
        aim: bool,
        /// Open the controls / settings overlay.
        menu: bool,
    }

    const SCENES: &[Scene] = &[
        Scene {
            name: "street",
            hour: 12.5,
            weather: Weather::Overcast,
            at: None,
            cam_yaw: 0.9,
            cam_pitch: 0.24,
            cam_dist: 7.0,
            in_car: false,
            warmup: 90,
            wanted: 0.0,
            closeup: false,
            aim: false,
            menu: false,
        },
        Scene {
            name: "dusk",
            hour: 19.6,
            weather: Weather::Overcast,
            at: Some(Vec3::new(0.0, 0.0, 88.0)),
            cam_yaw: 2.4,
            cam_pitch: 0.16,
            cam_dist: 7.5,
            in_car: false,
            warmup: 60,
            wanted: 0.0,
            closeup: false,
            aim: false,
            menu: false,
        },
        Scene {
            name: "night",
            hour: 22.5,
            weather: Weather::Clear,
            at: Some(Vec3::new(0.0, 0.0, 88.0)),
            cam_yaw: 0.6,
            cam_pitch: 0.3,
            cam_dist: 7.5,
            in_car: false,
            warmup: 60,
            wanted: 0.0,
            closeup: false,
            aim: false,
            menu: false,
        },
        Scene {
            name: "portland",
            hour: 15.0,
            weather: Weather::Clear,
            at: Some(Vec3::new(256.0, 0.0, 96.0)),
            cam_yaw: 1.2,
            cam_pitch: 0.22,
            cam_dist: 8.0,
            in_car: false,
            warmup: 60,
            wanted: 0.0,
            closeup: false,
            aim: false,
            menu: false,
        },
        Scene {
            name: "bridge",
            hour: 17.5,
            weather: Weather::Overcast,
            at: Some(Vec3::new(-96.0, 0.0, 6.0)),
            cam_yaw: 4.5,
            cam_pitch: 0.14,
            cam_dist: 9.0,
            in_car: false,
            warmup: 60,
            wanted: 0.0,
            closeup: false,
            aim: false,
            menu: false,
        },
        Scene {
            name: "docks",
            hour: 11.0,
            weather: Weather::Clear,
            at: Some(Vec3::new(214.0, 0.0, -196.0)),
            cam_yaw: 3.6,
            cam_pitch: 0.2,
            cam_dist: 9.0,
            in_car: false,
            warmup: 60,
            wanted: 0.0,
            closeup: false,
            aim: false,
            menu: false,
        },
        Scene {
            name: "chase",
            hour: 20.5,
            weather: Weather::Rain,
            at: Some(Vec3::new(0.0, 0.0, 88.0)),
            cam_yaw: 0.4,
            cam_pitch: 0.3,
            cam_dist: 9.0,
            in_car: true,
            warmup: 120,
            wanted: 0.0,
            closeup: false,
            aim: false,
            menu: false,
        },
        Scene {
            name: "aerial",
            hour: 14.0,
            weather: Weather::Clear,
            at: Some(Vec3::new(0.0, 0.0, 88.0)),
            cam_yaw: 0.8,
            cam_pitch: 0.9,
            cam_dist: 11.5,
            in_car: false,
            warmup: 60,
            wanted: 0.0,
            closeup: false,
            aim: false,
            menu: false,
        },
        Scene {
            name: "driver",
            hour: 10.0,
            weather: Weather::Clear,
            at: None,
            cam_yaw: 0.9,
            cam_pitch: 0.24,
            cam_dist: 7.0,
            in_car: false,
            warmup: 90,
            wanted: 0.0,
            closeup: true,
            aim: false,
            menu: false,
        },
        Scene {
            name: "aim",
            hour: 11.0,
            weather: Weather::Clear,
            at: None,
            cam_yaw: 0.0,
            cam_pitch: 0.12,
            cam_dist: 5.0,
            in_car: false,
            warmup: 40,
            wanted: 0.0,
            closeup: false,
            aim: true,
            menu: false,
        },
        Scene {
            name: "menu",
            hour: 20.0,
            weather: Weather::Clear,
            at: Some(Vec3::new(0.0, 0.0, 88.0)),
            cam_yaw: 0.7,
            cam_pitch: 0.26,
            cam_dist: 8.5,
            in_car: false,
            warmup: 30,
            wanted: 3.0,
            closeup: false,
            aim: false,
            menu: true,
        },
        Scene {
            name: "cheat",
            hour: 18.0,
            weather: Weather::Clear,
            at: Some(Vec3::new(0.0, 0.0, 88.0)),
            cam_yaw: 0.7,
            cam_pitch: 0.26,
            cam_dist: 8.5,
            in_car: false,
            warmup: 40,
            wanted: 0.0,
            closeup: false,
            aim: false,
            menu: false,
        },
        Scene {
            name: "shootout",
            hour: 20.0,
            weather: Weather::Clear,
            at: Some(Vec3::new(0.0, 0.0, 88.0)),
            cam_yaw: 0.7,
            cam_pitch: 0.26,
            cam_dist: 8.5,
            in_car: false,
            warmup: 260,
            wanted: 3.0,
            closeup: false,
            aim: false,
            menu: false,
        },
    ];

    pub fn run() {
        let args: Vec<String> = std::env::args().collect();
        let mut out = PathBuf::from("shots");
        let mut only: Option<String> = None;
        let mut all = false;
        let mut width = 1280i32;
        let mut height = 720i32;
        let mut seed = 20240615u32;
        let mut no_hud = false;
        let mut no_drivers = false;
        let mut closeup_car = false;
        let mut open_menu = false;
        let mut aim_demo = false;
        let mut no_aim = false;
        let mut no_weapon = false;
        let mut open_cheat = false;

        let mut i = 1;
        while i < args.len() {
            match args[i].as_str() {
                "--out" => {
                    i += 1;
                    if i < args.len() {
                        out = PathBuf::from(&args[i]);
                    }
                }
                "--scene" => {
                    i += 1;
                    if i < args.len() {
                        only = Some(args[i].clone());
                    }
                }
                "--all" => all = true,
                "--nohud" => no_hud = true,
                "--nodrivers" => no_drivers = true,
                "--closeup" => closeup_car = true,
                "--menu" => open_menu = true,
                "--aim" => aim_demo = true,
                "--noaim" => no_aim = true,
                "--noweapon" => no_weapon = true,
                "--cheat" => open_cheat = true,
                "--width" => {
                    i += 1;
                    width = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(width);
                }
                "--height" => {
                    i += 1;
                    height = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(height);
                }
                "--seed" => {
                    i += 1;
                    seed = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(seed);
                }
                other => eprintln!("unknown arg: {other}"),
            }
            i += 1;
        }

        if let Err(e) = gl::native::init_headless(width, height) {
            eprintln!("failed to create a headless GL context: {e}");
            std::process::exit(1);
        }
        let gl = Gl;

        let mut app = match App::new(gl, width, height, seed) {
            Ok(a) => a,
            Err(e) => {
                eprintln!("renderer init failed: {e}");
                std::process::exit(1);
            }
        };

        if no_hud {
            app.show_hud = false;
        }
        println!(
            "world: {} batches ({} glow), {} colliders, {} road nodes, {} static verts",
            app.stats.world_batches,
            app.stats.world_glow_batches,
            app.stats.colliders,
            app.stats.road_nodes,
            app.stats.lcg_batches
        );
        println!("life:  {} npcs, {} cars", app.stats.npcs, app.stats.cars);

        let selected: Vec<&Scene> = SCENES
            .iter()
            .filter(|s| all || only.as_deref().map(|o| o == s.name).unwrap_or(true))
            .collect();

        for scene in selected {
            app.game.clock = scene.hour;
            app.game.weather = scene.weather;
            if let Some(p) = scene.at {
                app.game.player.pos = p;
                app.game.snap_camera();
            }
            app.game.camera.yaw = scene.cam_yaw;
            app.game.camera.pitch = scene.cam_pitch;
            app.game.camera.dist = scene.cam_dist;
            app.game.snap_camera();

            // Every scene starts on foot unless it asks for a car.
            if !scene.in_car {
                app.game.player.car = None;
            }
            if scene.in_car {
                let p = app.game.player.pos;
                let mut best = None;
                let mut bd = f32::INFINITY;
                for (ci, c) in app.game.cars.iter().enumerate() {
                    if c.dead {
                        continue;
                    }
                    let d = c.pos.dist_xz(p);
                    if d < bd {
                        bd = d;
                        best = Some(ci);
                    }
                }
                if let Some(ci) = best {
                    app.game.cars[ci].role = CarRole::Player;
                    app.game.player.car = Some(ci);
                }
            }

            app.game.wanted = scene.wanted;

            // Let the city breathe so traffic and crowds are visible.
            let idle = InputState::default();
            for _ in 0..scene.warmup {
                app.step(1.0 / 30.0, &idle);
            }
            app.game.wanted = scene.wanted;

            // Optional close-up: stand the hero beside a car so the seated
            // driver (and the glass over him) can be inspected.
            if closeup_car || scene.closeup {
                let p = app.game.player.pos;
                let mut best: Option<(f32, usize)> = None;
                for (ci, c) in app.game.cars.iter().enumerate() {
                    if c.dead || c.driver_look.is_none() {
                        continue;
                    }
                    let d = c.pos.dist_xz(p);
                    if best.map(|(bd, _)| d < bd).unwrap_or(true) {
                        best = Some((d, ci));
                    }
                }
                if let Some((_, ci)) = best {
                    let c = app.game.cars[ci].clone();
                    let f = c.forward();
                    let right = Vec3::new(f.z, 0.0, -f.x);
                    // Stand on the driver's side and look straight at the cabin.
                    app.game.player.pos = c.pos - right * (c.half_width() + 1.9);
                    app.game.player.yaw = c.yaw - 1.6;
                    for _ in 0..3 {
                        app.step(1.0 / 60.0, &InputState::default());
                    }
                    app.game.camera.yaw = right.x.atan2(right.z);
                    app.game.camera.pitch = 0.06;
                    app.game.camera.dist = 2.2;
                    // The orbit position is smoothed by update_camera, so snap
                    // it once here or the view matrix keeps the old eye point.
                    app.game.snap_camera();
                    eprintln!(
                        "closeup: {} at {:?} h={} | player {:?} | cam yaw {:.2}",
                        c.spec.kind.label(),
                        c.pos,
                        c.spec.kind.height(),
                        app.game.player.pos,
                        app.game.camera.yaw
                    );
                }
            }

            // Re-apply the scene camera after the warmup (the sim moves the
            // player) — unless a close-up already framed the shot.
            if !closeup_car {
                app.game.camera.yaw = scene.cam_yaw;
                app.game.camera.pitch = scene.cam_pitch;
                app.game.camera.dist = scene.cam_dist;
            }
            // Stand in front of a thug with the pistol so the reticle locks.
            if aim_demo || scene.aim {
                // Nearest thug with clear ground in front of him, so the demo
                // never ends up framed against the inside of a building.
                let mut pick: Option<(f32, usize, Vec3)> = None;
                for (i, n) in app.game.npcs.iter().enumerate() {
                    if n.kind != NpcKind::Gang || n.dead {
                        continue;
                    }
                    let want = Vec3::new(n.pos.x, 0.0, n.pos.z - 6.0);
                    if app.game.world.blocked(want.x, want.z, 0.8) {
                        continue;
                    }
                    let d = n.pos.dist_xz(app.game.player.pos);
                    if pick.map(|(bd, _, _)| d < bd).unwrap_or(true) {
                        pick = Some((d, i, want));
                    }
                }
                if let Some((_, i, want)) = pick {
                    let _npc = app.game.npcs[i].pos;
                    app.game.player.pos = want;
                    app.game.player.vel = Vec3::ZERO;
                    app.game.player.weapon = 2;
                    app.game.player.aim_blend = 0.0;
                    app.game.camera.yaw = 0.0;
                    app.game.camera.pitch = 0.12;
                    app.game.camera.dist = 5.0;
                    app.game.snap_camera();
                    for _ in 0..2 {
                        app.step(1.0 / 60.0, &InputState::default());
                    }
                    app.game.camera.yaw = 0.0;
                    app.game.snap_camera();
                    eprintln!("aim demo: target {:?}", app.game.aim_target);
                }
            }
            if no_aim {
                app.game.aim_target = None;
            }
            if no_weapon {
                app.game.player.weapon = 0;
            }
            if open_cheat {
                app.game.cheat_open = true;
                app.game.cheat_text = "armor".to_string();
            }
            if open_cheat || scene.name == "cheat" { app.game.cheat_open = true; app.game.cheat_text = "armor".to_string(); }
            if open_menu || scene.menu {
                app.game.menu_open = true;
                app.game.menu_sel = 0;
            }
            if no_drivers {
                for c in app.game.cars.iter_mut() {
                    c.driver_look = None;
                }
            }
            app.render();
            app.render();

            let pixels = app.renderer.gl().read_pixels_rgba(width, height);
            // GL is bottom-up; flip into image order.
            let row = (width * 4) as usize;
            let mut flipped = vec![0u8; pixels.len()];
            for y in 0..height as usize {
                let src = (height as usize - 1 - y) * row;
                flipped[y * row..(y + 1) * row].copy_from_slice(&pixels[src..src + row]);
            }
            let path = if all || out.extension().is_none() {
                out.join(format!("{}.png", scene.name))
            } else {
                out.clone()
            };
            match write_png(&path, width as u32, height as u32, &flipped) {
                Ok(()) => println!("wrote {}", path.display()),
                Err(e) => eprintln!("failed to write {}: {e}", path.display()),
            }
        }
    }
}
