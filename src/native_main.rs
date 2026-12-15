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
    use liberty::game::entities::{CarRole, InputState};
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

            // Let the city breathe so traffic and crowds are visible.
            let idle = InputState::default();
            for _ in 0..scene.warmup {
                app.step(1.0 / 30.0, &idle);
            }
            // Re-apply the camera after the warmup (the sim moves the player).
            app.game.camera.yaw = scene.cam_yaw;
            app.game.camera.pitch = scene.cam_pitch;
            app.game.camera.dist = scene.cam_dist;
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
