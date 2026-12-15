//! The WebGL2 / GLES3 renderer.
//!
//! Passes: sun shadow map → sky dome → opaque city → additive glow → HUD.
//! The same code renders the browser build and the headless native build.

pub mod gl;
pub mod shaders;

use crate::math::{lerp, Mat4, Vec3};
use crate::mesh::{MeshBuilder, MeshData, Vertex, VERTEX_STRIDE};
use crate::prefab::DynMesh;
use crate::texture::{Mat, Texture};

use gl::*;

pub const SHADOW_SIZE: i32 = 2048;

/// Per-frame lighting and atmosphere, derived from the clock and weather.
#[derive(Clone, Debug)]
pub struct Palette {
    pub zenith: [f32; 3],
    pub horizon: [f32; 3],
    pub ground: [f32; 3],
    pub fog: [f32; 3],
    pub sun_dir: [f32; 3],
    pub sun_col: [f32; 3],
    pub amb: [f32; 3],
    pub sky_fill: [f32; 3],
    pub night: f32,
    pub fog_density: f32,
    pub fog_start: f32,
    pub cloud: f32,
    pub glow: f32,
    pub wet: f32,
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}

/// Sky/light keyframes through the Liberty City day.
struct Key {
    hour: f32,
    zenith: [f32; 3],
    horizon: [f32; 3],
    sun: [f32; 3],
    amb: [f32; 3],
    fog: [f32; 3],
}

const KEYS: [Key; 7] = [
    Key {
        hour: 0.0,
        zenith: [0.045, 0.065, 0.13],
        horizon: [0.12, 0.15, 0.23],
        sun: [0.26, 0.30, 0.46],
        amb: [0.13, 0.15, 0.22],
        fog: [0.07, 0.09, 0.14],
    },
    Key {
        hour: 5.0,
        zenith: [0.10, 0.13, 0.22],
        horizon: [0.34, 0.28, 0.33],
        sun: [0.42, 0.34, 0.36],
        amb: [0.14, 0.15, 0.20],
        fog: [0.20, 0.20, 0.26],
    },
    Key {
        hour: 7.5,
        zenith: [0.38, 0.47, 0.60],
        horizon: [0.72, 0.72, 0.72],
        sun: [0.95, 0.84, 0.68],
        amb: [0.30, 0.32, 0.36],
        fog: [0.66, 0.68, 0.70],
    },
    Key {
        hour: 12.0,
        zenith: [0.47, 0.55, 0.66],
        horizon: [0.76, 0.78, 0.79],
        sun: [1.0, 0.95, 0.86],
        amb: [0.36, 0.39, 0.44],
        fog: [0.72, 0.75, 0.78],
    },
    Key {
        hour: 16.5,
        zenith: [0.44, 0.51, 0.62],
        horizon: [0.80, 0.76, 0.70],
        sun: [1.0, 0.86, 0.68],
        amb: [0.34, 0.35, 0.38],
        fog: [0.74, 0.72, 0.70],
    },
    Key {
        hour: 19.5,
        zenith: [0.24, 0.23, 0.38],
        horizon: [0.78, 0.47, 0.28],
        sun: [1.0, 0.56, 0.28],
        amb: [0.22, 0.24, 0.28],
        fog: [0.44, 0.32, 0.30],
    },
    Key {
        hour: 22.0,
        zenith: [0.06, 0.08, 0.16],
        horizon: [0.14, 0.17, 0.27],
        sun: [0.28, 0.32, 0.50],
        amb: [0.14, 0.16, 0.23],
        fog: [0.09, 0.11, 0.17],
    },
];

/// Build the palette for a given clock hour and weather gloom.
pub fn palette_for(hour: f32, gloomy: f32, wet: f32) -> Palette {
    let h = ((hour % 24.0) + 24.0) % 24.0;

    // Locate the keyframe pair surrounding `h` (wrapping past midnight).
    let mut a = &KEYS[KEYS.len() - 1];
    let mut b = &KEYS[0];
    let mut span = (24.0 - KEYS[KEYS.len() - 1].hour) + KEYS[0].hour;
    let mut local = if h < KEYS[0].hour {
        h + 24.0 - KEYS[KEYS.len() - 1].hour
    } else {
        0.0
    };
    for i in 0..KEYS.len() {
        let k0 = &KEYS[i];
        let k1 = &KEYS[(i + 1) % KEYS.len()];
        let h0 = k0.hour;
        let mut h1 = k1.hour;
        if h1 <= h0 {
            h1 += 24.0;
        }
        let hh = if h < h0 { h + 24.0 } else { h };
        if hh >= h0 && hh < h1 {
            a = k0;
            b = k1;
            span = h1 - h0;
            local = hh - h0;
            break;
        }
    }
    let t = (local / span.max(1e-4)).clamp(0.0, 1.0);

    let mut zenith = lerp3(a.zenith, b.zenith, t);
    let mut horizon = lerp3(a.horizon, b.horizon, t);
    let mut sun = lerp3(a.sun, b.sun, t);
    let mut amb = lerp3(a.amb, b.amb, t);
    let mut fog = lerp3(a.fog, b.fog, t);

    // Sun elevation over the day.
    let day_angle = (h - 6.0) / 12.0 * core::f32::consts::PI;
    let elevation = day_angle.sin();
    let day = elevation.clamp(0.0, 1.0);
    let night = (1.0 - (day * 2.2).clamp(0.0, 1.0)).clamp(0.0, 1.0);

    let sun_dir = if elevation > -0.05 {
        Vec3::new(day_angle.cos() * 0.62, elevation.max(0.09), 0.42).norm()
    } else {
        // The moon takes over at night.
        Vec3::new(-0.35, 0.55, 0.45).norm()
    };

    // Overcast weather greys everything out and dims the sun.
    let g = gloomy.clamp(0.0, 1.0);
    let grey = [0.62, 0.63, 0.64];
    zenith = lerp3(zenith, lerp3(zenith, grey, 0.75), g);
    horizon = lerp3(horizon, lerp3(horizon, grey, 0.8), g);
    fog = lerp3(fog, lerp3(fog, grey, 0.7), g);
    sun = lerp3(sun, [0.55, 0.56, 0.58], g * 0.7);
    amb = lerp3(amb, [0.30, 0.31, 0.33], g * 0.4);

    let day_factor = 0.35 + 0.65 * day;

    Palette {
        zenith,
        horizon,
        ground: lerp3(fog, [0.10, 0.10, 0.11], 0.4),
        fog,
        sun_dir: sun_dir.to_array(),
        sun_col: [sun[0] * day_factor, sun[1] * day_factor, sun[2] * day_factor],
        // Boosted so Liberty City's overcast days read bright, not murky.
        amb: [amb[0] * 1.6 + 0.06, amb[1] * 1.6 + 0.065, amb[2] * 1.6 + 0.075],
        sky_fill: [zenith[0] * 0.72, zenith[1] * 0.76, zenith[2] * 0.84],
        night,
        fog_density: 0.0055 + g * 0.0055 + night * 0.0035,
        fog_start: 26.0,
        cloud: 0.25 + g * 0.75,
        glow: 0.45 + night * 1.5,
        wet: wet.clamp(0.0, 1.0),
    }
}

/// A static geometry batch resident on the GPU.
struct GpuBatch {
    vao: HVao,
    #[allow(dead_code)]
    vbo: HBuffer,
    #[allow(dead_code)]
    ibo: HBuffer,
    count: i32,
    mat: Mat,
}

/// A per-frame geometry buffer (dynamic entities, HUD overlay).
struct DynBatch {
    vao: HVao,
    vbo: HBuffer,
    ibo: HBuffer,
    count: i32,
}

struct SceneUniforms {
    vp: Option<HUniform>,
    model: Option<HUniform>,
    normal: Option<HUniform>,
    light_vp: Option<HUniform>,
    tex: Option<HUniform>,
    shadow: Option<HUniform>,
    sun_dir: Option<HUniform>,
    sun_col: Option<HUniform>,
    amb_col: Option<HUniform>,
    sky_col: Option<HUniform>,
    fog_col: Option<HUniform>,
    cam_pos: Option<HUniform>,
    fog_density: Option<HUniform>,
    fog_start: Option<HUniform>,
    wet: Option<HUniform>,
    uv_scroll: Option<HUniform>,
    spec: Option<HUniform>,
    time: Option<HUniform>,
    lamp: Option<HUniform>,
    alpha: Option<HUniform>,
}

struct GlowUniforms {
    vp: Option<HUniform>,
    model: Option<HUniform>,
    tex: Option<HUniform>,
    cam_pos: Option<HUniform>,
    fog_col: Option<HUniform>,
    fog_density: Option<HUniform>,
    fog_start: Option<HUniform>,
    intensity: Option<HUniform>,
}

struct SkyUniforms {
    inv_vp: Option<HUniform>,
    cam_pos: Option<HUniform>,
    zenith: Option<HUniform>,
    horizon: Option<HUniform>,
    ground: Option<HUniform>,
    sun_dir: Option<HUniform>,
    sun_col: Option<HUniform>,
    cloud: Option<HUniform>,
    time: Option<HUniform>,
}

struct HudUniforms {
    screen: Option<HUniform>,
    tex: Option<HUniform>,
    use_tex: Option<HUniform>,
}

struct ShadowUniforms {
    light_vp: Option<HUniform>,
    model: Option<HUniform>,
}

/// Everything the renderer needs for one frame.
pub struct FrameParams {
    pub vp: Mat4,
    pub inv_vp: Mat4,
    pub cam_pos: Vec3,
    pub pal: Palette,
    pub time: f32,
    pub aspect: f32,
}

pub struct Renderer {
    gl: Gl,
    width: i32,
    height: i32,

    scene: HProgram,
    scene_u: SceneUniforms,
    glow: HProgram,
    glow_u: GlowUniforms,
    shadow: HProgram,
    shadow_u: ShadowUniforms,
    sky: HProgram,
    sky_u: SkyUniforms,
    hud: HProgram,
    hud_u: HudUniforms,

    albedo: Vec<HTexture>,
    emissive: Vec<HTexture>,
    radar: HTexture,
    white: HTexture,
    plain_index: usize,

    shadow_tex: HTexture,
    shadow_fb: HFramebuffer,

    world: Vec<GpuBatch>,
    world_glow: Vec<GpuBatch>,
    dyn_solid: DynBatch,
    dyn_glass: DynBatch,
    dyn_glow: DynBatch,
    hud_batch: DynBatch,
    hud_radar_batch: DynBatch,
    sky_vao: HVao,
}

impl Renderer {
    pub fn new(
        gl: Gl,
        width: i32,
        height: i32,
        opaque: &[MeshData],
        emissive_geo: &[MeshData],
        textures: &[(Mat, Texture, Option<Texture>)],
        radar: &Texture,
    ) -> Result<Renderer, String> {
        let prog = |vs_src: &str, fs_src: &str| -> Result<HProgram, String> {
            let vs = gl.create_shader(VERTEX_SHADER, vs_src)?;
            let fs = gl.create_shader(FRAGMENT_SHADER, fs_src)?;
            let p = gl.create_program(&vs, &fs)?;
            gl.delete_shader(&vs);
            gl.delete_shader(&fs);
            Ok(p)
        };

        let scene = prog(shaders::SCENE_VS, shaders::SCENE_FS)?;
        let glow = prog(shaders::GLOW_VS, shaders::GLOW_FS)?;
        let shadow = prog(shaders::SHADOW_VS, shaders::SHADOW_FS)?;
        let sky = prog(shaders::SKY_VS, shaders::SKY_FS)?;
        let hud = prog(shaders::HUD_VS, shaders::HUD_FS)?;

        let scene_u = SceneUniforms {
            vp: gl.uniform_location(&scene, "u_vp"),
            model: gl.uniform_location(&scene, "u_model"),
            normal: gl.uniform_location(&scene, "u_normal"),
            light_vp: gl.uniform_location(&scene, "u_light_vp"),
            tex: gl.uniform_location(&scene, "u_tex"),
            shadow: gl.uniform_location(&scene, "u_shadow"),
            sun_dir: gl.uniform_location(&scene, "u_sun_dir"),
            sun_col: gl.uniform_location(&scene, "u_sun_col"),
            amb_col: gl.uniform_location(&scene, "u_amb_col"),
            sky_col: gl.uniform_location(&scene, "u_sky_col"),
            fog_col: gl.uniform_location(&scene, "u_fog_col"),
            cam_pos: gl.uniform_location(&scene, "u_cam_pos"),
            fog_density: gl.uniform_location(&scene, "u_fog_density"),
            fog_start: gl.uniform_location(&scene, "u_fog_start"),
            wet: gl.uniform_location(&scene, "u_wet"),
            uv_scroll: gl.uniform_location(&scene, "u_uv_scroll"),
            spec: gl.uniform_location(&scene, "u_spec"),
            time: gl.uniform_location(&scene, "u_time"),
            lamp: gl.uniform_location(&scene, "u_lamp"),
            alpha: gl.uniform_location(&scene, "u_alpha"),
        };
        let glow_u = GlowUniforms {
            vp: gl.uniform_location(&glow, "u_vp"),
            model: gl.uniform_location(&glow, "u_model"),
            tex: gl.uniform_location(&glow, "u_tex"),
            cam_pos: gl.uniform_location(&glow, "u_cam_pos"),
            fog_col: gl.uniform_location(&glow, "u_fog_col"),
            fog_density: gl.uniform_location(&glow, "u_fog_density"),
            fog_start: gl.uniform_location(&glow, "u_fog_start"),
            intensity: gl.uniform_location(&glow, "u_intensity"),
        };
        let shadow_u = ShadowUniforms {
            light_vp: gl.uniform_location(&shadow, "u_light_vp"),
            model: gl.uniform_location(&shadow, "u_model"),
        };
        let sky_u = SkyUniforms {
            inv_vp: gl.uniform_location(&sky, "u_inv_vp"),
            cam_pos: gl.uniform_location(&sky, "u_cam_pos"),
            zenith: gl.uniform_location(&sky, "u_zenith"),
            horizon: gl.uniform_location(&sky, "u_horizon"),
            ground: gl.uniform_location(&sky, "u_ground"),
            sun_dir: gl.uniform_location(&sky, "u_sun_dir"),
            sun_col: gl.uniform_location(&sky, "u_sun_col"),
            cloud: gl.uniform_location(&sky, "u_cloud"),
            time: gl.uniform_location(&sky, "u_time"),
        };
        let hud_u = HudUniforms {
            screen: gl.uniform_location(&hud, "u_screen"),
            tex: gl.uniform_location(&hud, "u_tex"),
            use_tex: gl.uniform_location(&hud, "u_use_tex"),
        };

        // --- textures -----------------------------------------------------
        if textures.len() != Mat::COUNT {
            return Err(format!("expected {} textures, got {}", Mat::COUNT, textures.len()));
        }
        let mut albedo = Vec::with_capacity(Mat::COUNT);
        let mut emissive = Vec::with_capacity(Mat::COUNT);
        let white = gl.gen_texture();
        gl.bind_texture(0, &white);
        gl.tex_image_2d(
            2,
            2,
            &[255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
        );
        gl.tex_params(LINEAR, LINEAR, CLAMP_TO_EDGE);

        for (_, tex, mask) in textures.iter() {
            albedo.push(upload_texture(&gl, tex, true));
            match mask {
                Some(m) => emissive.push(upload_texture(&gl, m, true)),
                // No mask: a white tile turns vertex colour into pure glow.
                None => emissive.push(white.clone()),
            }
        }
        let radar_tex = upload_texture(&gl, radar, false);

        // --- shadow map ---------------------------------------------------
        let shadow_tex = gl.gen_texture();
        gl.bind_texture(0, &shadow_tex);
        gl.tex_image_depth(SHADOW_SIZE, SHADOW_SIZE);
        gl.tex_params(NEAREST, NEAREST, CLAMP_TO_EDGE);
        let shadow_fb = gl.gen_framebuffer();
        gl.framebuffer_texture2d(&shadow_fb, DEPTH_ATTACHMENT, &shadow_tex);
        let status = gl.check_framebuffer_status();
        gl.bind_framebuffer(None);
        if status != FRAMEBUFFER_COMPLETE {
            return Err(format!(
                "shadow framebuffer incomplete (0x{status:X}); shadows would be wrong"
            ));
        }

        // --- static geometry ----------------------------------------------
        let world: Vec<GpuBatch> = opaque
            .iter()
            .filter(|d| !d.indices.is_empty())
            .map(|d| upload_batch(&gl, d))
            .collect();
        let world_glow: Vec<GpuBatch> = emissive_geo
            .iter()
            .filter(|d| !d.indices.is_empty())
            .map(|d| upload_batch(&gl, d))
            .collect();

        let dyn_solid = new_dyn_batch(&gl);
        let dyn_glass = new_dyn_batch(&gl);
        let dyn_glow = new_dyn_batch(&gl);
        let hud_batch = new_dyn_batch(&gl);
        let hud_radar_batch = new_dyn_batch(&gl);

        // Full-screen quad for the sky.
        let sky_vao = gl.gen_vao();
        let sky_vbo = gl.gen_buffer();
        gl.bind_vao(&sky_vao);
        gl.bind_array_buffer(&sky_vbo);
        let quad: [f32; 12] = [
            -1.0, -1.0, 1.0, -1.0, 1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0, 1.0,
        ];
        gl.buffer_data_bytes(
            ARRAY_BUFFER,
            unsafe { core::slice::from_raw_parts(quad.as_ptr() as *const u8, 48) },
            STATIC_DRAW,
        );
        gl.enable_attrib(0);
        gl.attrib_pointer_f32(0, 2, 8, 0);

        Ok(Renderer {
            gl,
            width,
            height,
            scene,
            scene_u,
            glow,
            glow_u,
            shadow,
            shadow_u,
            sky,
            sky_u,
            hud,
            hud_u,
            albedo,
            emissive,
            radar: radar_tex,
            white,
            plain_index: Mat::Plain.index(),
            shadow_tex,
            shadow_fb,
            world,
            world_glow,
            dyn_solid,
            dyn_glass,
            dyn_glow,
            hud_batch,
            hud_radar_batch,
            sky_vao,
        })
    }

    pub fn gl(&self) -> &Gl {
        &self.gl
    }

    pub fn resize(&mut self, w: i32, h: i32) {
        if w > 0 && h > 0 {
            self.width = w;
            self.height = h;
        }
    }

    pub fn size(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    pub fn stats(&self) -> (usize, usize) {
        (self.world.len(), self.world_glow.len())
    }

    /// Draw one full frame.
    pub fn frame(&mut self, p: &FrameParams, dm: &DynMesh, hud: &MeshBuilder, hud_radar: &MeshBuilder) {
        let light_vp = light_matrix(p.cam_pos, Vec3::new(p.pal.sun_dir[0], p.pal.sun_dir[1], p.pal.sun_dir[2]));

        // Upload the frame's dynamic geometry up front.
        self.upload_dyn(DynSlot::Solid, &dm.solid);
        self.upload_dyn(DynSlot::Glass, &dm.glass);
        self.upload_dyn(DynSlot::Glow, &dm.glow);
        self.upload_dyn(DynSlot::Hud, hud);
        self.upload_dyn(DynSlot::HudRadar, hud_radar);

        {
            let gl = &self.gl;
            // -----------------------------------------------------------
            // 1. Shadow map
            // -----------------------------------------------------------
            gl.bind_framebuffer(Some(&self.shadow_fb));
            gl.viewport(SHADOW_SIZE, SHADOW_SIZE);
            gl.depth_mask(true);
            gl.enable(DEPTH_TEST);
            gl.depth_func(LESS);
            gl.enable(CULL_FACE);
            gl.cull_face(BACK);
            gl.disable(BLEND);
            gl.clear(DEPTH_BUFFER_BIT);

            gl.use_program(&self.shadow);
            if let Some(l) = &self.shadow_u.light_vp {
                gl.uniform_mat4(l, &light_vp.m);
            }
            if let Some(l) = &self.shadow_u.model {
                let ident = Mat4::IDENTITY.m;
                gl.uniform_mat4(l, &ident);
            }
            for b in &self.world {
                if b.mat == Mat::Water {
                    continue;
                }
                gl.bind_vao(&b.vao);
                gl.draw_elements(b.count, 0);
            }
            self.draw_dyn(DynSlot::Solid);
            self.draw_dyn(DynSlot::Glass);

            // -----------------------------------------------------------
            // 2. Sky dome + clear
            // -----------------------------------------------------------
            gl.bind_framebuffer(None);
            gl.viewport(self.width, self.height);
            gl.clear_color(p.pal.horizon[0], p.pal.horizon[1], p.pal.horizon[2], 1.0);
            gl.clear(COLOR_BUFFER_BIT | DEPTH_BUFFER_BIT);

            gl.disable(DEPTH_TEST);
            gl.depth_mask(false);
            gl.disable(CULL_FACE);
            gl.use_program(&self.sky);
            if let Some(l) = &self.sky_u.inv_vp {
                gl.uniform_mat4(l, &p.inv_vp.m);
            }
            if let Some(l) = &self.sky_u.cam_pos {
                gl.uniform_vec3(l, p.cam_pos.to_array());
            }
            if let Some(l) = &self.sky_u.zenith {
                gl.uniform_vec3(l, p.pal.zenith);
            }
            if let Some(l) = &self.sky_u.horizon {
                gl.uniform_vec3(l, p.pal.horizon);
            }
            if let Some(l) = &self.sky_u.ground {
                gl.uniform_vec3(l, p.pal.ground);
            }
            if let Some(l) = &self.sky_u.sun_dir {
                gl.uniform_vec3(l, p.pal.sun_dir);
            }
            if let Some(l) = &self.sky_u.sun_col {
                gl.uniform_vec3(l, p.pal.sun_col);
            }
            if let Some(l) = &self.sky_u.cloud {
                gl.uniform_f32(l, p.pal.cloud);
            }
            if let Some(l) = &self.sky_u.time {
                gl.uniform_f32(l, p.time);
            }
            gl.bind_vao(&self.sky_vao);
            gl.draw_arrays(0, 6);

            // -----------------------------------------------------------
            // 3. Opaque city + dynamic entities
            // -----------------------------------------------------------
            gl.enable(DEPTH_TEST);
            gl.depth_func(LEQUAL);
            gl.depth_mask(true);
            gl.enable(CULL_FACE);
            gl.cull_face(BACK);
            gl.disable(BLEND);

            gl.use_program(&self.scene);
            self.set_scene_common(p, &light_vp);
            self.bind_shadow_sampler();

            for b in &self.world {
                let is_water = b.mat == Mat::Water;
                let t = self.albedo[b.mat.index()].clone();
                gl.bind_texture(0, &t);
                if let Some(l) = &self.scene_u.uv_scroll {
                    gl.uniform_vec4(l, if is_water { [0.021, 0.013, 0.0, 0.0] } else { [0.0, 0.0, 0.0, 0.0] });
                }
                if let Some(l) = &self.scene_u.spec {
                    gl.uniform_f32(l, if is_water { 1.0 } else { 0.0 });
                }
                gl.bind_vao(&b.vao);
                gl.draw_elements(b.count, 0);
            }

            // Dynamic solids (people, car bodies) use the plain white tile.
            {
                let t = self.albedo[self.plain_index].clone();
                gl.bind_texture(0, &t);
            }
            if let Some(l) = &self.scene_u.uv_scroll {
                gl.uniform_vec4(l, [0.0, 0.0, 0.0, 0.0]);
            }
            if let Some(l) = &self.scene_u.spec {
                gl.uniform_f32(l, 0.0);
            }
            self.draw_dyn(DynSlot::Solid);

            // Car glass: transparent, so the driver inside stays visible.
            gl.enable(BLEND);
            gl.blend_func(SRC_ALPHA, ONE_MINUS_SRC_ALPHA);
            gl.depth_mask(false);
            gl.disable(CULL_FACE);
            if let Some(l) = &self.scene_u.alpha {
                gl.uniform_f32(l, 0.34);
            }
            {
                let t = self.albedo[Mat::Glass.index()].clone();
                gl.bind_texture(0, &t);
            }
            self.draw_dyn(DynSlot::Glass);
            gl.enable(CULL_FACE);
            gl.depth_mask(true);
            gl.disable(BLEND);
            if let Some(l) = &self.scene_u.alpha {
                gl.uniform_f32(l, 1.0);
            }

            // -----------------------------------------------------------
            // 4. Additive glow: lit windows, lamps, headlights, fire
            // -----------------------------------------------------------
            gl.enable(BLEND);
            gl.blend_func(ONE, ONE);
            gl.depth_mask(false);
            gl.depth_func(LEQUAL);
            gl.disable(CULL_FACE);

            gl.use_program(&self.glow);
            if let Some(l) = &self.glow_u.vp {
                gl.uniform_mat4(l, &p.vp.m);
            }
            if let Some(l) = &self.glow_u.model {
                let idm = Mat4::IDENTITY.m;
                gl.uniform_mat4(l, &idm);
            }
            if let Some(l) = &self.glow_u.cam_pos {
                gl.uniform_vec3(l, p.cam_pos.to_array());
            }
            if let Some(l) = &self.glow_u.fog_col {
                gl.uniform_vec3(l, p.pal.fog);
            }
            if let Some(l) = &self.glow_u.fog_density {
                gl.uniform_f32(l, p.pal.fog_density);
            }
            if let Some(l) = &self.glow_u.fog_start {
                gl.uniform_f32(l, p.pal.fog_start);
            }
            if let Some(l) = &self.glow_u.tex {
                gl.uniform_i32(l, 0);
            }

            for b in &self.world_glow {
                if let Some(l) = &self.glow_u.intensity {
                    gl.uniform_f32(l, p.pal.glow);
                }
                let t = self.emissive[b.mat.index()].clone();
                gl.bind_texture(0, &t);
                gl.bind_vao(&b.vao);
                gl.draw_elements(b.count, 0);
            }

            if let Some(l) = &self.glow_u.intensity {
                gl.uniform_f32(l, 1.2 + p.pal.night * 0.7);
            }
            {
                let t = self.white.clone();
                gl.bind_texture(0, &t);
            }
            self.draw_dyn(DynSlot::Glow);

            // -----------------------------------------------------------
            // 5. HUD overlay
            // -----------------------------------------------------------
            gl.disable(DEPTH_TEST);
            gl.depth_mask(false);
            gl.enable(BLEND);
            gl.blend_func(SRC_ALPHA, ONE_MINUS_SRC_ALPHA);
            gl.disable(CULL_FACE);
            gl.use_program(&self.hud);
            if let Some(l) = &self.hud_u.screen {
                gl.uniform_vec4(l, [self.width as f32, self.height as f32, 0.0, 0.0]);
            }
            if let Some(l) = &self.hud_u.tex {
                gl.uniform_i32(l, 0);
            }
            if let Some(l) = &self.hud_u.use_tex {
                gl.uniform_f32(l, 0.0);
            }
            {
                let t = self.white.clone();
                gl.bind_texture(0, &t);
            }
            self.draw_dyn(DynSlot::Hud);

            if let Some(l) = &self.hud_u.use_tex {
                gl.uniform_f32(l, 1.0);
            }
            {
                let t = self.radar.clone();
                gl.bind_texture(0, &t);
            }
            self.draw_dyn(DynSlot::HudRadar);

            gl.depth_mask(true);
            gl.enable(DEPTH_TEST);
        }
    }

    fn set_scene_common(&self, p: &FrameParams, light_vp: &Mat4) {
        let gl = &self.gl;
        let u = &self.scene_u;
        if let Some(l) = &u.vp {
            gl.uniform_mat4(l, &p.vp.m);
        }
        if let Some(l) = &u.model {
            let idm = Mat4::IDENTITY.m;
            gl.uniform_mat4(l, &idm);
        }
        if let Some(l) = &u.normal {
            let idm = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
            gl.uniform_mat3(l, &idm);
        }
        if let Some(l) = &u.light_vp {
            gl.uniform_mat4(l, &light_vp.m);
        }
        if let Some(l) = &u.sun_dir {
            gl.uniform_vec3(l, p.pal.sun_dir);
        }
        if let Some(l) = &u.sun_col {
            gl.uniform_vec3(l, p.pal.sun_col);
        }
        if let Some(l) = &u.amb_col {
            gl.uniform_vec3(l, p.pal.amb);
        }
        if let Some(l) = &u.sky_col {
            gl.uniform_vec3(l, p.pal.sky_fill);
        }
        if let Some(l) = &u.fog_col {
            gl.uniform_vec3(l, p.pal.fog);
        }
        if let Some(l) = &u.cam_pos {
            gl.uniform_vec3(l, p.cam_pos.to_array());
        }
        if let Some(l) = &u.fog_density {
            gl.uniform_f32(l, p.pal.fog_density);
        }
        if let Some(l) = &u.fog_start {
            gl.uniform_f32(l, p.pal.fog_start);
        }
        if let Some(l) = &u.wet {
            gl.uniform_f32(l, p.pal.wet);
        }
        if let Some(l) = &u.time {
            gl.uniform_f32(l, p.time);
        }
        if let Some(l) = &u.lamp {
            gl.uniform_f32(l, p.pal.night);
        }
        if let Some(l) = &u.tex {
            gl.uniform_i32(l, 0);
        }
        if let Some(l) = &u.alpha {
            gl.uniform_f32(l, 1.0);
        }
    }

    fn bind_shadow_sampler(&self) {
        let gl = &self.gl;
        if let Some(l) = &self.scene_u.shadow {
            gl.uniform_i32(l, 1);
        }
        let st = self.shadow_tex.clone();
        gl.bind_texture(1, &st);
    }

    fn upload_dyn(&mut self, slot: DynSlot, mb: &MeshBuilder) {
        let gl = &self.gl;
        let batch = match slot {
            DynSlot::Solid => &mut self.dyn_solid,
            DynSlot::Glass => &mut self.dyn_glass,
            DynSlot::Glow => &mut self.dyn_glow,
            DynSlot::Hud => &mut self.hud_batch,
            DynSlot::HudRadar => &mut self.hud_radar_batch,
        };
        batch.count = mb.indices.len() as i32;
        if batch.count == 0 {
            return;
        }
        gl.bind_vao(&batch.vao);
        gl.bind_array_buffer(&batch.vbo);
        gl.buffer_data_bytes(ARRAY_BUFFER, Vertex::raw_bytes(&mb.verts), DYNAMIC_DRAW);
        gl.bind_element_buffer(&batch.ibo);
        gl.buffer_data_u32(ELEMENT_ARRAY_BUFFER, &mb.indices, DYNAMIC_DRAW);
    }

    fn draw_dyn(&self, slot: DynSlot) {
        let batch = match slot {
            DynSlot::Solid => &self.dyn_solid,
            DynSlot::Glass => &self.dyn_glass,
            DynSlot::Glow => &self.dyn_glow,
            DynSlot::Hud => &self.hud_batch,
            DynSlot::HudRadar => &self.hud_radar_batch,
        };
        if batch.count == 0 {
            return;
        }
        self.gl.bind_vao(&batch.vao);
        self.gl.draw_elements(batch.count, 0);
    }
}

/// Which dynamic buffer to draw.
#[derive(Clone, Copy)]
enum DynSlot {
    Solid,
    Glass,
    Glow,
    Hud,
    HudRadar,
}

fn light_matrix(center: Vec3, sun_dir: Vec3) -> Mat4 {
    // Snap the shadow centre to keep the map from swimming while walking.
    let snap = 1.0;
    let cx = (center.x / snap).round() * snap;
    let cz = (center.z / snap).round() * snap;
    let focus = Vec3::new(cx, 0.0, cz);
    let eye = focus + sun_dir * 150.0;
    let view = Mat4::look_at(eye, focus, Vec3::UP);
    let extent = 95.0;
    let proj = Mat4::ortho(-extent, extent, -extent, extent, 1.0, 340.0);
    proj.mul(view)
}

fn upload_texture(gl: &Gl, tex: &Texture, repeat: bool) -> HTexture {
    let t = gl.gen_texture();
    gl.bind_texture(0, &t);
    gl.pixel_store_i(UNPACK_ALIGNMENT, 1);
    gl.tex_image_2d(tex.w as i32, tex.h as i32, &tex.rgba);
    let wrap = if repeat { REPEAT } else { CLAMP_TO_EDGE };
    gl.tex_params(LINEAR, LINEAR, wrap);
    t
}

fn upload_batch(gl: &Gl, data: &MeshData) -> GpuBatch {
    let vao = gl.gen_vao();
    let vbo = gl.gen_buffer();
    let ibo = gl.gen_buffer();
    gl.bind_vao(&vao);
    gl.bind_array_buffer(&vbo);
    gl.buffer_data_bytes(ARRAY_BUFFER, Vertex::raw_bytes(&data.verts), STATIC_DRAW);
    gl.bind_element_buffer(&ibo);
    gl.buffer_data_u32(ELEMENT_ARRAY_BUFFER, &data.indices, STATIC_DRAW);

    gl.enable_attrib(0);
    gl.attrib_pointer_f32(0, 3, VERTEX_STRIDE, 0);
    gl.enable_attrib(1);
    gl.attrib_pointer_f32(1, 3, VERTEX_STRIDE, 12);
    gl.enable_attrib(2);
    gl.attrib_pointer_f32(2, 2, VERTEX_STRIDE, 24);
    gl.enable_attrib(3);
    gl.attrib_pointer_f32(3, 4, VERTEX_STRIDE, 32);

    GpuBatch { vao, vbo, ibo, count: data.indices.len() as i32, mat: data.mat }
}

fn new_dyn_batch(gl: &Gl) -> DynBatch {
    let vao = gl.gen_vao();
    let vbo = gl.gen_buffer();
    let ibo = gl.gen_buffer();
    gl.bind_vao(&vao);
    gl.bind_array_buffer(&vbo);
    gl.buffer_data_bytes(ARRAY_BUFFER, &[0u8; 4096], DYNAMIC_DRAW);
    gl.bind_element_buffer(&ibo);
    gl.buffer_data_u32(ELEMENT_ARRAY_BUFFER, &[0u32; 4], DYNAMIC_DRAW);

    gl.enable_attrib(0);
    gl.attrib_pointer_f32(0, 3, VERTEX_STRIDE, 0);
    gl.enable_attrib(1);
    gl.attrib_pointer_f32(1, 3, VERTEX_STRIDE, 12);
    gl.enable_attrib(2);
    gl.attrib_pointer_f32(2, 2, VERTEX_STRIDE, 24);
    gl.enable_attrib(3);
    gl.attrib_pointer_f32(3, 4, VERTEX_STRIDE, 32);

    DynBatch { vao, vbo, ibo, count: 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_is_day_night_aware() {
        let noon = palette_for(12.0, 0.05, 0.0);
        let midnight = palette_for(0.0, 0.05, 0.0);
        assert!(noon.night < 0.25, "noon should be day: {}", noon.night);
        assert!(midnight.night > 0.7, "midnight should be night: {}", midnight.night);
        let ln: f32 = noon.zenith.iter().sum();
        let lm: f32 = midnight.zenith.iter().sum();
        assert!(ln > lm * 2.0, "zenith noon {ln} vs midnight {lm}");
    }

    #[test]
    fn palette_has_no_jumps_over_a_full_day() {
        let mut prev = palette_for(0.0, 0.1, 0.0);
        for i in 1..=240 {
            let h = i as f32 * 0.1;
            let p = palette_for(h, 0.1, 0.0);
            for k in 0..3 {
                assert!(
                    (p.horizon[k] - prev.horizon[k]).abs() < 0.15,
                    "horizon jumped at hour {h}: {} -> {}",
                    prev.horizon[k],
                    p.horizon[k]
                );
            }
            prev = p;
        }
    }

    #[test]
    fn overcast_greys_the_sky_and_dims_the_sun() {
        let clear = palette_for(12.0, 0.0, 0.0);
        let storm = palette_for(12.0, 1.0, 1.0);
        let cs: f32 = clear.sun_col.iter().sum();
        let ss: f32 = storm.sun_col.iter().sum();
        assert!(ss < cs, "storm sun {ss} should be dimmer than clear {cs}");
        assert!(storm.fog_density > clear.fog_density);
    }

    #[test]
    fn glow_is_stronger_at_night() {
        let noon = palette_for(12.0, 0.1, 0.0);
        let night = palette_for(2.0, 0.1, 0.0);
        assert!(night.glow > noon.glow);
    }

    #[test]
    fn light_matrix_maps_the_focus_area_into_the_unit_cube() {
        let sun = Vec3::new(0.4, 0.8, 0.45).norm();
        let m = light_matrix(Vec3::new(0.0, 0.0, 0.0), sun);
        let p = m.transform_point(Vec3::new(0.0, 0.0, 0.0));
        assert!((p.x).abs() < 1.0 && (p.y).abs() < 1.0, "origin not in view: {p:?}");
        assert!(p.z > -1.0 && p.z < 1.0, "depth out of range: {}", p.z);
    }
}
