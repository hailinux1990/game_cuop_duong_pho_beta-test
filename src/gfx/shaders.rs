//! GLSL ES 3.00 shader sources. WebGL2 and native GLES3 compile these unchanged.

/// Main lit pass: directional sun, hard-ish PCF shadows, hemisphere fill, fog.
pub const SCENE_VS: &str = r#"#version 300 es
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_nrm;
layout(location = 2) in vec2 a_uv;
layout(location = 3) in vec4 a_col;

uniform mat4 u_vp;
uniform mat4 u_model;
uniform mat3 u_normal;
uniform mat4 u_light_vp;

out vec3 v_world;
out vec3 v_nrm;
out vec2 v_uv;
out vec4 v_col;
out vec4 v_lightpos;

void main() {
    vec4 wp = u_model * vec4(a_pos, 1.0);
    v_world = wp.xyz;
    v_nrm = normalize(u_normal * a_nrm);
    v_uv = a_uv;
    v_col = a_col;
    v_lightpos = u_light_vp * wp;
    gl_Position = u_vp * wp;
}
"#;

pub const SCENE_FS: &str = r#"#version 300 es
precision highp float;
precision highp sampler2D;

in vec3 v_world;
in vec3 v_nrm;
in vec2 v_uv;
in vec4 v_col;
in vec4 v_lightpos;

uniform sampler2D u_tex;
uniform sampler2D u_shadow;
uniform vec3 u_sun_dir;
uniform vec3 u_sun_col;
uniform vec3 u_amb_col;
uniform vec3 u_sky_col;
uniform vec3 u_fog_col;
uniform vec3 u_cam_pos;
uniform float u_fog_density;
uniform float u_fog_start;
uniform float u_wet;
uniform vec2 u_uv_scroll;
uniform float u_spec;
uniform float u_time;
uniform float u_lamp;      // 0 day .. 1 night: how strongly lamps read
uniform float u_alpha;     // 1.0 opaque; < 1.0 for the car-glass pass

out vec4 o_col;

float shadow_factor(vec4 lp) {
    vec3 p = lp.xyz / max(lp.w, 1e-6);
    p = p * 0.5 + 0.5;
    if (p.x < 0.002 || p.x > 0.998 || p.y < 0.002 || p.y > 0.998) return 1.0;
    float bias = 0.0022 + 0.0025 * (1.0 - abs(normalize(v_nrm).y));
    vec2 texel = vec2(1.0 / 2048.0);
    float s = 0.0;
    for (int y = -1; y <= 1; ++y) {
        for (int x = -1; x <= 1; ++x) {
            float d = texture(u_shadow, p.xy + vec2(float(x), float(y)) * texel).r;
            s += (p.z - bias > d) ? 0.0 : 1.0;
        }
    }
    return s / 9.0;
}

void main() {
    vec2 uv = v_uv + u_uv_scroll * u_time;
    vec4 tex = texture(u_tex, uv);
    vec3 albedo = tex.rgb * v_col.rgb;

    vec3 n = normalize(v_nrm);
    float ndl = max(dot(n, u_sun_dir), 0.0);
    float sh = shadow_factor(v_lightpos);

    // Sun + sky dome fill + a little bounce from the ground.
    vec3 lighting = u_amb_col;
    lighting += u_sun_col * ndl * sh;
    lighting += u_sky_col * (0.55 + 0.50 * max(n.y, 0.0));
    lighting += u_amb_col * 0.25 * max(-n.y, 0.0);

    vec3 c = albedo * lighting;

    // Wet streets pick up a little specular from the sun.
    if (u_spec > 0.0) {
        vec3 view = normalize(u_cam_pos - v_world);
        vec3 h = normalize(view + u_sun_dir);
        float spec = pow(max(dot(n, h), 0.0), 42.0);
        c += u_sun_col * spec * u_wet * u_spec * 0.9;
        c += u_sky_col * spec * 0.16 * u_spec;
    }

    float dist = distance(v_world, u_cam_pos);
    float f = 1.0 - exp(-pow(max(dist - u_fog_start, 0.0) * u_fog_density, 1.5));
    c = mix(c, u_fog_col, clamp(f, 0.0, 1.0));

    // Soft highlight rolloff: clear-sky noon used to clip concrete to pure
    // white, which swallowed the reticle and the hero against it.
    c = 1.0 - exp(-c * 1.28);

    o_col = vec4(c, u_alpha);
}
"#;

/// Additive pass for lit windows, sodium lamps, headlights, tracers and fire.
pub const GLOW_VS: &str = r#"#version 300 es
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_nrm;
layout(location = 2) in vec2 a_uv;
layout(location = 3) in vec4 a_col;

uniform mat4 u_vp;
uniform mat4 u_model;

out vec2 v_uv;
out vec4 v_col;
out vec3 v_world;

void main() {
    vec4 wp = u_model * vec4(a_pos, 1.0);
    v_world = wp.xyz;
    v_uv = a_uv;
    v_col = a_col;
    gl_Position = u_vp * wp;
}
"#;

pub const GLOW_FS: &str = r#"#version 300 es
precision highp float;

in vec2 v_uv;
in vec4 v_col;
in vec3 v_world;

uniform sampler2D u_tex;
uniform vec3 u_cam_pos;
uniform vec3 u_fog_col;
uniform float u_fog_density;
uniform float u_fog_start;
uniform float u_intensity;

out vec4 o_col;

void main() {
    vec4 t = texture(u_tex, v_uv);
    vec3 c = t.rgb * v_col.rgb * u_intensity;
    // Glow fades a little with distance so the far city does not blow out.
    float dist = distance(v_world, u_cam_pos);
    float f = 1.0 - exp(-pow(max(dist - u_fog_start, 0.0) * u_fog_density, 1.5));
    c *= 1.0 - clamp(f, 0.0, 0.92);
    o_col = vec4(c, 1.0);
}
"#;

/// Depth-only pass for the sun's shadow map.
pub const SHADOW_VS: &str = r#"#version 300 es
layout(location = 0) in vec3 a_pos;

uniform mat4 u_light_vp;
uniform mat4 u_model;

void main() {
    gl_Position = u_light_vp * u_model * vec4(a_pos, 1.0);
}
"#;

pub const SHADOW_FS: &str = r#"#version 300 es
precision highp float;
void main() {}
"#;

/// Sky dome: a full-screen quad unprojected back to a view ray.
pub const SKY_VS: &str = r#"#version 300 es
layout(location = 0) in vec2 a_ndc;

uniform mat4 u_inv_vp;
uniform vec3 u_cam_pos;

out vec3 v_dir;

void main() {
    vec4 far = u_inv_vp * vec4(a_ndc, 1.0, 1.0);
    v_dir = far.xyz / far.w - u_cam_pos;
    gl_Position = vec4(a_ndc, 1.0, 1.0);
}
"#;

pub const SKY_FS: &str = r#"#version 300 es
precision highp float;

in vec3 v_dir;

uniform vec3 u_zenith;
uniform vec3 u_horizon;
uniform vec3 u_ground;
uniform vec3 u_sun_dir;
uniform vec3 u_sun_col;
uniform float u_cloud;
uniform float u_time;

out vec4 o_col;

float hash21(vec2 p) {
    p = fract(p * vec2(123.34, 345.45));
    p += dot(p, p + 34.345);
    return fract(p.x * p.y);
}

float noise2(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    float a = hash21(i);
    float b = hash21(i + vec2(1.0, 0.0));
    float c = hash21(i + vec2(0.0, 1.0));
    float d = hash21(i + vec2(1.0, 1.0));
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

float fbm2(vec2 p) {
    float s = 0.0;
    float a = 0.5;
    for (int i = 0; i < 4; ++i) {
        s += a * noise2(p);
        p *= 2.03;
        a *= 0.5;
    }
    return s;
}

void main() {
    vec3 dir = normalize(v_dir);
    float h = dir.y;

    vec3 c = mix(u_horizon, u_zenith, pow(clamp(h, 0.0, 1.0), 0.55));
    if (h < 0.0) {
        c = mix(u_horizon, u_ground, clamp(-h * 4.0, 0.0, 1.0));
    }

    // Sun/moon disc and its halo.
    float sd = max(dot(dir, normalize(u_sun_dir)), 0.0);
    c += u_sun_col * pow(sd, 900.0) * 3.0;
    c += u_sun_col * pow(sd, 24.0) * 0.22;
    c += u_sun_col * pow(sd, 4.0) * 0.07;

    // Cloud deck, projected onto a plane above the city.
    if (u_cloud > 0.01 && h > -0.02) {
        vec2 uv = dir.xz / max(h + 0.16, 0.06);
        float n = fbm2(uv * 0.42 + vec2(u_time * 0.004, u_time * 0.0025));
        float n2 = fbm2(uv * 0.95 - vec2(u_time * 0.006, 0.0));
        float cover = smoothstep(0.44 - u_cloud * 0.34, 0.86 - u_cloud * 0.22, n * 0.72 + n2 * 0.34);
        float fade = smoothstep(-0.02, 0.16, h);
        vec3 cloud_col = mix(u_zenith * 1.35, vec3(1.0), 0.42) * (0.72 + 0.3 * u_sun_col.g);
        cloud_col = mix(cloud_col, u_sun_col * 0.9 + 0.25, pow(sd, 6.0) * 0.55);
        c = mix(c, cloud_col, cover * u_cloud * fade);
        // Darken the very top so the deck has depth.
        c *= 1.0 - 0.12 * cover * u_cloud * smoothstep(0.2, 0.9, h);
    }

    o_col = vec4(c, 1.0);
}
"#;

/// 2D overlay pass for the HUD: pixel coordinates, textured quads.
pub const HUD_VS: &str = r#"#version 300 es
layout(location = 0) in vec3 a_pos;
layout(location = 2) in vec2 a_uv;
layout(location = 3) in vec4 a_col;

uniform vec4 u_screen;   // xy = viewport size in pixels

out vec2 v_uv;
out vec4 v_col;

void main() {
    vec2 ndc = a_pos.xy / u_screen.xy;
    gl_Position = vec4(ndc.x * 2.0 - 1.0, 1.0 - ndc.y * 2.0, 0.0, 1.0);
    v_uv = a_uv;
    v_col = a_col;
}
"#;

pub const HUD_FS: &str = r#"#version 300 es
precision highp float;

in vec2 v_uv;
in vec4 v_col;

uniform sampler2D u_tex;
uniform float u_use_tex;

out vec4 o_col;

void main() {
    vec4 c = v_col;
    if (u_use_tex > 0.5) {
        c *= texture(u_tex, v_uv);
    }
    o_col = c;
}
"#;
