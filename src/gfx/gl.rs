//! A tiny graphics backend: the same API over WebGL2 (browser) and GLES3 (native).
//!
//! Handles are opaque: JS objects in the browser, `u32` names natively. The
//! renderer never touches backend specifics.

#![allow(clippy::missing_safety_doc)]

// Standard GL / GLES3 / WebGL2 numeric constants.
pub const DEPTH_TEST: u32 = 0x0B71;
pub const CULL_FACE: u32 = 0x0B44;
pub const BLEND: u32 = 0x0BE2;
pub const TEXTURE_2D: u32 = 0x0DE1;
pub const ARRAY_BUFFER: u32 = 0x8892;
pub const ELEMENT_ARRAY_BUFFER: u32 = 0x8893;
pub const STATIC_DRAW: u32 = 0x88E4;
pub const DYNAMIC_DRAW: u32 = 0x88E8;
pub const FLOAT: u32 = 0x1406;
pub const UNSIGNED_INT: u32 = 0x1405;
pub const UNSIGNED_SHORT: u32 = 0x1403;
pub const UNSIGNED_BYTE: u32 = 0x1401;
pub const TRIANGLES: u32 = 0x0004;
pub const LEQUAL: u32 = 0x0203;
pub const LESS: u32 = 0x0201;
pub const ALWAYS: u32 = 0x0207;
pub const COLOR_BUFFER_BIT: u32 = 0x4000;
pub const DEPTH_BUFFER_BIT: u32 = 0x0100;
pub const BACK: u32 = 0x0405;
pub const FRONT: u32 = 0x0404;
pub const SRC_ALPHA: u32 = 0x0302;
pub const ONE: u32 = 1;
pub const ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
pub const TEXTURE0: u32 = 0x84C0;
pub const TEXTURE_MIN_FILTER: u32 = 0x2801;
pub const TEXTURE_MAG_FILTER: u32 = 0x2800;
pub const TEXTURE_WRAP_S: u32 = 0x2802;
pub const TEXTURE_WRAP_T: u32 = 0x2803;
pub const LINEAR: u32 = 0x2601;
pub const NEAREST: u32 = 0x2600;
pub const LINEAR_MIPMAP_LINEAR: u32 = 0x2703;
pub const REPEAT: u32 = 0x2901;
pub const CLAMP_TO_EDGE: u32 = 0x812F;
pub const VERTEX_SHADER: u32 = 0x8B31;
pub const FRAGMENT_SHADER: u32 = 0x8B30;
pub const FRAMEBUFFER: u32 = 0x8D40;
pub const RENDERBUFFER: u32 = 0x8D41;
pub const COLOR_ATTACHMENT0: u32 = 0x8CE0;
pub const DEPTH_ATTACHMENT: u32 = 0x8D00;
pub const DEPTH_COMPONENT16: u32 = 0x81A5;
pub const DEPTH_COMPONENT24: u32 = 0x81A6;
pub const RGBA: u32 = 0x1908;
pub const FRAMEBUFFER_COMPLETE: u32 = 0x8CD5;
pub const PACK_ALIGNMENT: u32 = 0x0D05;
pub const UNPACK_ALIGNMENT: u32 = 0x0CF5;

#[cfg(target_arch = "wasm32")]
mod imp {
    use wasm_bindgen::JsCast;

    pub type HBuffer = web_sys::WebGlBuffer;
    pub type HTexture = web_sys::WebGlTexture;
    pub type HProgram = web_sys::WebGlProgram;
    pub type HShader = web_sys::WebGlShader;
    pub type HUniform = web_sys::WebGlUniformLocation;
    pub type HFramebuffer = web_sys::WebGlFramebuffer;
    pub type HRenderbuffer = web_sys::WebGlRenderbuffer;
    pub type HVao = web_sys::WebGlVertexArrayObject;

    pub struct Gl {
        ctx: web_sys::WebGl2RenderingContext,
    }

    impl Gl {
        pub fn from_canvas(canvas: &web_sys::HtmlCanvasElement) -> Result<Gl, String> {
            let opts = js_sys::Object::new();
            // Antialiasing on, depth buffer must exist for the shadow pass.
            let _ = js_sys::Reflect::set(&opts, &"antialias".into(), &true.into());
            let _ = js_sys::Reflect::set(&opts, &"depth".into(), &true.into());
            let _ = js_sys::Reflect::set(&opts, &"alpha".into(), &false.into());
            let _ = js_sys::Reflect::set(&opts, &"preserveDrawingBuffer".into(), &false.into());
            let ctx = canvas
                .get_context_with_context_options("webgl2", &opts)
                .map_err(|_| "getContext(webgl2) threw".to_string())?
                .ok_or_else(|| "WebGL2 is not available in this browser".to_string())?;
            let ctx: web_sys::WebGl2RenderingContext = ctx
                .dyn_into()
                .map_err(|_| "context is not a WebGl2RenderingContext".to_string())?;
            Ok(Gl { ctx })
        }

        pub fn context(&self) -> &web_sys::WebGl2RenderingContext {
            &self.ctx
        }

        pub fn create_shader(&self, kind: u32, src: &str) -> Result<HShader, String> {
            let sh = self.ctx.create_shader(kind).ok_or("createShader failed")?;
            self.ctx.shader_source(&sh, src);
            self.ctx.compile_shader(&sh);
            let ok = self
                .ctx
                .get_shader_parameter(&sh, 0x8B81)
                .as_bool()
                .unwrap_or(false);
            if !ok {
                let log = self.ctx.get_shader_info_log(&sh).unwrap_or_default();
                self.ctx.delete_shader(Some(&sh));
                return Err(format!("shader compile failed: {log}"));
            }
            Ok(sh)
        }

        pub fn create_program(&self, vs: &HShader, fs: &HShader) -> Result<HProgram, String> {
            let p = self.ctx.create_program().ok_or("createProgram failed")?;
            self.ctx.attach_shader(&p, vs);
            self.ctx.attach_shader(&p, fs);
            self.ctx.link_program(&p);
            let ok = self
                .ctx
                .get_program_parameter(&p, 0x8B82)
                .as_bool()
                .unwrap_or(false);
            if !ok {
                let log = self.ctx.get_program_info_log(&p).unwrap_or_default();
                self.ctx.delete_program(Some(&p));
                return Err(format!("program link failed: {log}"));
            }
            self.ctx.detach_shader(&p, vs);
            self.ctx.detach_shader(&p, fs);
            Ok(p)
        }

        pub fn use_program(&self, p: &HProgram) {
            self.ctx.use_program(Some(p));
        }

        pub fn uniform_location(&self, p: &HProgram, name: &str) -> Option<HUniform> {
            self.ctx.get_uniform_location(p, name)
        }

        pub fn uniform_mat4(&self, loc: &HUniform, m: &[f32; 16]) {
            let _ = self.ctx.uniform_matrix4fv_with_f32_array(Some(loc), false, m);
        }

        pub fn uniform_mat3(&self, loc: &HUniform, m: &[f32; 9]) {
            let _ = self.ctx.uniform_matrix3fv_with_f32_array(Some(loc), false, m);
        }

        pub fn uniform_vec3(&self, loc: &HUniform, v: [f32; 3]) {
            self.ctx.uniform3f(Some(loc), v[0], v[1], v[2]);
        }

        pub fn uniform_vec4(&self, loc: &HUniform, v: [f32; 4]) {
            self.ctx.uniform4f(Some(loc), v[0], v[1], v[2], v[3]);
        }

        pub fn uniform_f32(&self, loc: &HUniform, v: f32) {
            self.ctx.uniform1f(Some(loc), v);
        }

        pub fn uniform_i32(&self, loc: &HUniform, v: i32) {
            self.ctx.uniform1i(Some(loc), v);
        }

        pub fn gen_vao(&self) -> HVao {
            self.ctx.create_vertex_array().expect("createVertexArray failed")
        }

        pub fn bind_vao(&self, vao: &HVao) {
            self.ctx.bind_vertex_array(Some(vao));
        }

        pub fn gen_buffer(&self) -> HBuffer {
            self.ctx.create_buffer().expect("createBuffer failed")
        }

        pub fn bind_array_buffer(&self, b: &HBuffer) {
            self.ctx.bind_buffer(0x8892, Some(b));
        }

        pub fn bind_element_buffer(&self, b: &HBuffer) {
            self.ctx.bind_buffer(0x8893, Some(b));
        }

        pub fn buffer_data_bytes(&self, target: u32, bytes: &[u8], usage: u32) {
            unsafe {
                let view = js_sys::Uint8Array::view(bytes);
                self.ctx.buffer_data_with_array_buffer_view(target, &view, usage);
            }
        }

        pub fn buffer_data_u32(&self, target: u32, data: &[u32], usage: u32) {
            unsafe {
                let view = js_sys::Uint32Array::view(data);
                self.ctx.buffer_data_with_array_buffer_view(target, &view, usage);
            }
        }

        pub fn enable_attrib(&self, idx: u32) {
            self.ctx.enable_vertex_attrib_array(idx);
        }

        pub fn attrib_pointer_f32(&self, idx: u32, size: i32, stride: i32, offset: i32) {
            self.ctx.vertex_attrib_pointer_with_i32(idx, size, 0x1406, false, stride, offset);
        }

        pub fn draw_elements(&self, count: i32, offset_bytes: i32) {
            self.ctx.draw_elements_with_i32(0x0004, count, 0x1405, offset_bytes);
        }

        pub fn draw_arrays(&self, first: i32, count: i32) {
            self.ctx.draw_arrays(0x0004, first, count);
        }

        pub fn gen_texture(&self) -> HTexture {
            self.ctx.create_texture().expect("createTexture failed")
        }

        pub fn bind_texture(&self, unit: u32, tex: &HTexture) {
            self.ctx.active_texture(0x84C0 + unit);
            self.ctx.bind_texture(0x0DE1, Some(tex));
        }

        pub fn tex_image_2d(&self, w: i32, h: i32, rgba: &[u8]) {
            self.ctx
                .tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
                    0x0DE1,
                    0,
                    0x1908,
                    w,
                    h,
                    0,
                    0x1908,
                    0x1401,
                    Some(rgba),
                )
                .ok();
        }

        pub fn tex_image_depth(&self, w: i32, h: i32) {
            let _ = self
                .ctx
                .tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
                    0x0DE1,
                    0,
                    0x81A6, // DEPTH_COMPONENT24
                    w,
                    h,
                    0,
                    0x1902, // DEPTH_COMPONENT
                    0x1405, // UNSIGNED_INT
                    None,
                );
        }

        pub fn tex_params(&self, min: u32, mag: u32, wrap: u32) {
            self.ctx.tex_parameteri(0x0DE1, 0x2801, min as i32);
            self.ctx.tex_parameteri(0x0DE1, 0x2800, mag as i32);
            self.ctx.tex_parameteri(0x0DE1, 0x2802, wrap as i32);
            self.ctx.tex_parameteri(0x0DE1, 0x2803, wrap as i32);
        }

        pub fn gen_framebuffer(&self) -> HFramebuffer {
            self.ctx.create_framebuffer().expect("createFramebuffer failed")
        }

        pub fn bind_framebuffer(&self, fb: Option<&HFramebuffer>) {
            self.ctx.bind_framebuffer(0x8D40, fb);
        }

        pub fn framebuffer_texture2d(&self, fb: &HFramebuffer, attachment: u32, tex: &HTexture) {
            self.ctx.bind_framebuffer(0x8D40, Some(fb));
            self.ctx
                .framebuffer_texture_2d(0x8D40, attachment, 0x0DE1, Some(tex), 0);
        }

        pub fn gen_renderbuffer(&self) -> HRenderbuffer {
            self.ctx.create_renderbuffer().expect("createRenderbuffer failed")
        }

        pub fn bind_renderbuffer(&self, rb: &HRenderbuffer) {
            self.ctx.bind_renderbuffer(0x8D41, Some(rb));
        }

        pub fn renderbuffer_storage(&self, w: i32, h: i32) {
            self.ctx.renderbuffer_storage(0x8D41, 0x81A6, w, h);
        }

        pub fn framebuffer_renderbuffer(&self, fb: &HFramebuffer, attachment: u32, rb: &HRenderbuffer) {
            self.ctx.bind_framebuffer(0x8D40, Some(fb));
            self.ctx.framebuffer_renderbuffer(0x8D40, attachment, 0x8D41, Some(rb));
        }

        pub fn viewport(&self, w: i32, h: i32) {
            self.ctx.viewport(0, 0, w, h);
        }

        pub fn check_framebuffer_status(&self) -> u32 {
            self.ctx.check_framebuffer_status(0x8D40)
        }

        pub fn clear_color(&self, r: f32, g: f32, b: f32, a: f32) {
            self.ctx.clear_color(r, g, b, a);
        }

        pub fn clear(&self, mask: u32) {
            self.ctx.clear(mask);
        }

        pub fn enable(&self, cap: u32) {
            self.ctx.enable(cap);
        }

        pub fn disable(&self, cap: u32) {
            self.ctx.disable(cap);
        }

        pub fn depth_func(&self, f: u32) {
            self.ctx.depth_func(f);
        }

        pub fn depth_mask(&self, b: bool) {
            self.ctx.depth_mask(b);
        }

        pub fn blend_func(&self, s: u32, d: u32) {
            self.ctx.blend_func(s, d);
        }

        pub fn cull_face(&self, mode: u32) {
            self.ctx.cull_face(mode);
        }

        pub fn pixel_store_i(&self, pname: u32, v: i32) {
            self.ctx.pixel_storei(pname, v);
        }

        pub fn read_pixels_rgba(&self, w: i32, h: i32) -> Vec<u8> {
            let mut buf = vec![0u8; (w * h * 4) as usize];
            let _ = self
                .ctx
                .read_pixels_with_opt_u8_array(0, 0, w, h, 0x1908, 0x1401, Some(&mut buf));
            buf
        }

        pub fn delete_shader(&self, s: &HShader) {
            self.ctx.delete_shader(Some(s));
        }

        pub fn context_lost(&self) -> bool {
            self.ctx.is_context_lost()
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use core::ffi::c_void;

    pub type HBuffer = u32;
    pub type HTexture = u32;
    pub type HProgram = u32;
    pub type HShader = u32;
    pub type HUniform = i32;
    pub type HFramebuffer = u32;
    pub type HRenderbuffer = u32;
    pub type HVao = u32;

    #[link(name = "GLESv2")]
    extern "C" {
        fn glCreateShader(kind: u32) -> u32;
        fn glShaderSource(shader: u32, count: i32, string: *const *const i8, length: *const i32);
        fn glCompileShader(shader: u32);
        fn glGetShaderiv(shader: u32, pname: u32, params: *mut i32);
        fn glGetShaderInfoLog(shader: u32, buf_size: i32, length: *mut i32, log: *mut i8);
        fn glDeleteShader(shader: u32);
        fn glCreateProgram() -> u32;
        fn glAttachShader(program: u32, shader: u32);
        fn glDetachShader(program: u32, shader: u32);
        fn glLinkProgram(program: u32);
        fn glGetProgramiv(program: u32, pname: u32, params: *mut i32);
        fn glGetProgramInfoLog(program: u32, buf_size: i32, length: *mut i32, log: *mut i8);
        fn glUseProgram(program: u32);
        fn glGetUniformLocation(program: u32, name: *const i8) -> i32;
        fn glUniformMatrix4fv(loc: i32, count: i32, transpose: u8, value: *const f32);
        fn glUniformMatrix3fv(loc: i32, count: i32, transpose: u8, value: *const f32);
        fn glUniform3f(loc: i32, a: f32, b: f32, c: f32);
        fn glUniform4f(loc: i32, a: f32, b: f32, c: f32, d: f32);
        fn glUniform1f(loc: i32, v: f32);
        fn glUniform1i(loc: i32, v: i32);
        fn glGenVertexArrays(n: i32, arrays: *mut u32);
        fn glBindVertexArray(vao: u32);
        fn glGenBuffers(n: i32, buffers: *mut u32);
        fn glBindBuffer(target: u32, buffer: u32);
        fn glBufferData(target: u32, size: isize, data: *const c_void, usage: u32);
        fn glEnableVertexAttribArray(idx: u32);
        fn glVertexAttribPointer(idx: u32, size: i32, ty: u32, normalized: u8, stride: i32, ptr: *const c_void);
        fn glDrawElements(mode: u32, count: i32, ty: u32, indices: *const c_void);
        fn glDrawArrays(mode: u32, first: i32, count: i32);
        fn glGenTextures(n: i32, textures: *mut u32);
        fn glActiveTexture(texture: u32);
        fn glBindTexture(target: u32, texture: u32);
        fn glTexImage2D(target: u32, level: i32, internal: i32, w: i32, h: i32, border: i32, format: u32, ty: u32, pixels: *const c_void);
        fn glTexParameteri(target: u32, pname: u32, param: i32);
        fn glGenFramebuffers(n: i32, framebuffers: *mut u32);
        fn glBindFramebuffer(target: u32, fb: u32);
        fn glFramebufferTexture2D(target: u32, attachment: u32, textarget: u32, texture: u32, level: i32);
        fn glGenRenderbuffers(n: i32, renderbuffers: *mut u32);
        fn glBindRenderbuffer(target: u32, rb: u32);
        fn glRenderbufferStorage(target: u32, internal: u32, w: i32, h: i32);
        fn glFramebufferRenderbuffer(target: u32, attachment: u32, rb_target: u32, rb: u32);
        fn glViewport(x: i32, y: i32, w: i32, h: i32);
        fn glCheckFramebufferStatus(target: u32) -> u32;
        fn glClearColor(r: f32, g: f32, b: f32, a: f32);
        fn glClear(mask: u32);
        fn glEnable(cap: u32);
        fn glDisable(cap: u32);
        fn glDepthFunc(f: u32);
        fn glDepthMask(b: u8);
        fn glBlendFunc(s: u32, d: u32);
        fn glCullFace(mode: u32);
        fn glPixelStorei(pname: u32, v: i32);
        fn glReadPixels(x: i32, y: i32, w: i32, h: i32, format: u32, ty: u32, data: *mut c_void);
    }

    pub struct Gl;

    impl Gl {
        pub fn create_shader(&self, kind: u32, src: &str) -> Result<HShader, String> {
            unsafe {
                let sh = glCreateShader(kind);
                if sh == 0 {
                    return Err("createShader failed".to_string());
                }
                let bytes = src.as_bytes();
                let ptr = bytes.as_ptr() as *const i8;
                let len = bytes.len() as i32;
                glShaderSource(sh, 1, &ptr, &len);
                glCompileShader(sh);
                let mut ok = 0i32;
                glGetShaderiv(sh, 0x8B81, &mut ok);
                if ok == 0 {
                    let mut log = [0i8; 2048];
                    let mut n = 0i32;
                    glGetShaderInfoLog(sh, 2048, &mut n, log.as_mut_ptr());
                    let s = core::ffi::CStr::from_ptr(log.as_ptr()).to_string_lossy().to_string();
                    glDeleteShader(sh);
                    return Err(format!("shader compile failed: {s}"));
                }
                Ok(sh)
            }
        }

        pub fn create_program(&self, vs: &HShader, fs: &HShader) -> Result<HProgram, String> {
            unsafe {
                let p = glCreateProgram();
                if p == 0 {
                    return Err("createProgram failed".to_string());
                }
                glAttachShader(p, *vs);
                glAttachShader(p, *fs);
                glLinkProgram(p);
                let mut ok = 0i32;
                glGetProgramiv(p, 0x8B82, &mut ok);
                if ok == 0 {
                    let mut log = [0i8; 2048];
                    let mut n = 0i32;
                    glGetProgramInfoLog(p, 2048, &mut n, log.as_mut_ptr());
                    let s = core::ffi::CStr::from_ptr(log.as_ptr()).to_string_lossy().to_string();
                    return Err(format!("program link failed: {s}"));
                }
                glDetachShader(p, *vs);
                glDetachShader(p, *fs);
                Ok(p)
            }
        }

        pub fn use_program(&self, p: &HProgram) {
            unsafe { glUseProgram(*p) }
        }

        pub fn uniform_location(&self, p: &HProgram, name: &str) -> Option<HUniform> {
            let c = std::ffi::CString::new(name).ok()?;
            unsafe {
                let loc = glGetUniformLocation(*p, c.as_ptr());
                if loc < 0 {
                    None
                } else {
                    Some(loc)
                }
            }
        }

        pub fn uniform_mat4(&self, loc: &HUniform, m: &[f32; 16]) {
            unsafe { glUniformMatrix4fv(*loc, 1, 0, m.as_ptr()) }
        }

        pub fn uniform_mat3(&self, loc: &HUniform, m: &[f32; 9]) {
            unsafe { glUniformMatrix3fv(*loc, 1, 0, m.as_ptr()) }
        }

        pub fn uniform_vec3(&self, loc: &HUniform, v: [f32; 3]) {
            unsafe { glUniform3f(*loc, v[0], v[1], v[2]) }
        }

        pub fn uniform_vec4(&self, loc: &HUniform, v: [f32; 4]) {
            unsafe { glUniform4f(*loc, v[0], v[1], v[2], v[3]) }
        }

        pub fn uniform_f32(&self, loc: &HUniform, v: f32) {
            unsafe { glUniform1f(*loc, v) }
        }

        pub fn uniform_i32(&self, loc: &HUniform, v: i32) {
            unsafe { glUniform1i(*loc, v) }
        }

        pub fn gen_vao(&self) -> HVao {
            unsafe {
                let mut v = 0;
                glGenVertexArrays(1, &mut v);
                v
            }
        }

        pub fn bind_vao(&self, vao: &HVao) {
            unsafe { glBindVertexArray(*vao) }
        }

        pub fn gen_buffer(&self) -> HBuffer {
            unsafe {
                let mut b = 0;
                glGenBuffers(1, &mut b);
                b
            }
        }

        pub fn bind_array_buffer(&self, b: &HBuffer) {
            unsafe { glBindBuffer(0x8892, *b) }
        }

        pub fn bind_element_buffer(&self, b: &HBuffer) {
            unsafe { glBindBuffer(0x8893, *b) }
        }

        pub fn buffer_data_bytes(&self, target: u32, bytes: &[u8], usage: u32) {
            unsafe {
                glBufferData(
                    target,
                    bytes.len() as isize,
                    bytes.as_ptr() as *const c_void,
                    usage,
                )
            }
        }

        pub fn buffer_data_u32(&self, target: u32, data: &[u32], usage: u32) {
            unsafe {
                glBufferData(
                    target,
                    (data.len() * 4) as isize,
                    data.as_ptr() as *const c_void,
                    usage,
                )
            }
        }

        pub fn enable_attrib(&self, idx: u32) {
            unsafe { glEnableVertexAttribArray(idx) }
        }

        pub fn attrib_pointer_f32(&self, idx: u32, size: i32, stride: i32, offset: i32) {
            unsafe {
                glVertexAttribPointer(idx, size, 0x1406, 0, stride, offset as *const c_void)
            }
        }

        pub fn draw_elements(&self, count: i32, offset_bytes: i32) {
            unsafe { glDrawElements(0x0004, count, 0x1405, offset_bytes as *const c_void) }
        }

        pub fn draw_arrays(&self, first: i32, count: i32) {
            unsafe { glDrawArrays(0x0004, first, count) }
        }

        pub fn gen_texture(&self) -> HTexture {
            unsafe {
                let mut t = 0;
                glGenTextures(1, &mut t);
                t
            }
        }

        pub fn bind_texture(&self, unit: u32, tex: &HTexture) {
            unsafe {
                glActiveTexture(0x84C0 + unit);
                glBindTexture(0x0DE1, *tex);
            }
        }

        pub fn tex_image_2d(&self, w: i32, h: i32, rgba: &[u8]) {
            unsafe {
                glTexImage2D(
                    0x0DE1,
                    0,
                    0x1908,
                    w,
                    h,
                    0,
                    0x1908,
                    0x1401,
                    rgba.as_ptr() as *const c_void,
                )
            }
        }

        pub fn tex_image_depth(&self, w: i32, h: i32) {
            unsafe {
                glTexImage2D(
                    0x0DE1,
                    0,
                    0x81A6,
                    w,
                    h,
                    0,
                    0x1902,
                    0x1405,
                    core::ptr::null(),
                )
            }
        }

        pub fn tex_params(&self, min: u32, mag: u32, wrap: u32) {
            unsafe {
                glTexParameteri(0x0DE1, 0x2801, min as i32);
                glTexParameteri(0x0DE1, 0x2800, mag as i32);
                glTexParameteri(0x0DE1, 0x2802, wrap as i32);
                glTexParameteri(0x0DE1, 0x2803, wrap as i32);
            }
        }

        pub fn gen_framebuffer(&self) -> HFramebuffer {
            unsafe {
                let mut f = 0;
                glGenFramebuffers(1, &mut f);
                f
            }
        }

        pub fn bind_framebuffer(&self, fb: Option<&HFramebuffer>) {
            unsafe { glBindFramebuffer(0x8D40, fb.copied().unwrap_or(0)) }
        }

        pub fn framebuffer_texture2d(&self, fb: &HFramebuffer, attachment: u32, tex: &HTexture) {
            unsafe {
                glBindFramebuffer(0x8D40, *fb);
                glFramebufferTexture2D(0x8D40, attachment, 0x0DE1, *tex, 0);
            }
        }

        pub fn gen_renderbuffer(&self) -> HRenderbuffer {
            unsafe {
                let mut r = 0;
                glGenRenderbuffers(1, &mut r);
                r
            }
        }

        pub fn bind_renderbuffer(&self, rb: &HRenderbuffer) {
            unsafe { glBindRenderbuffer(0x8D41, *rb) }
        }

        pub fn renderbuffer_storage(&self, w: i32, h: i32) {
            unsafe { glRenderbufferStorage(0x8D41, 0x81A6, w, h) }
        }

        pub fn framebuffer_renderbuffer(&self, fb: &HFramebuffer, attachment: u32, rb: &HRenderbuffer) {
            unsafe {
                glBindFramebuffer(0x8D40, *fb);
                glFramebufferRenderbuffer(0x8D40, attachment, 0x8D41, *rb);
            }
        }

        pub fn viewport(&self, w: i32, h: i32) {
            unsafe { glViewport(0, 0, w, h) }
        }

        pub fn check_framebuffer_status(&self) -> u32 {
            unsafe { glCheckFramebufferStatus(0x8D40) }
        }

        pub fn clear_color(&self, r: f32, g: f32, b: f32, a: f32) {
            unsafe { glClearColor(r, g, b, a) }
        }

        pub fn clear(&self, mask: u32) {
            unsafe { glClear(mask) }
        }

        pub fn enable(&self, cap: u32) {
            unsafe { glEnable(cap) }
        }

        pub fn disable(&self, cap: u32) {
            unsafe { glDisable(cap) }
        }

        pub fn depth_func(&self, f: u32) {
            unsafe { glDepthFunc(f) }
        }

        pub fn depth_mask(&self, b: bool) {
            unsafe { glDepthMask(b as u8) }
        }

        pub fn blend_func(&self, s: u32, d: u32) {
            unsafe { glBlendFunc(s, d) }
        }

        pub fn cull_face(&self, mode: u32) {
            unsafe { glCullFace(mode) }
        }

        pub fn pixel_store_i(&self, pname: u32, v: i32) {
            unsafe { glPixelStorei(pname, v) }
        }

        pub fn read_pixels_rgba(&self, w: i32, h: i32) -> Vec<u8> {
            let mut buf = vec![0u8; (w * h * 4) as usize];
            unsafe {
                glReadPixels(0, 0, w, h, 0x1908, 0x1401, buf.as_mut_ptr() as *mut c_void);
            }
            buf
        }

        pub fn delete_shader(&self, s: &HShader) {
            unsafe { glDeleteShader(*s) }
        }

        pub fn context_lost(&self) -> bool {
            false
        }
    }
}

pub use imp::*;

/// Headless EGL bootstrap for the native renderer (offscreen frames, no window).
#[cfg(not(target_arch = "wasm32"))]
pub mod native {
    use core::ffi::{c_void, CStr};

    #[link(name = "EGL")]
    extern "C" {
        fn eglGetDisplay(display_id: *mut c_void) -> *mut c_void;
        fn eglInitialize(dpy: *mut c_void, major: *mut i32, minor: *mut i32) -> u32;
        fn eglChooseConfig(dpy: *mut c_void, attrib: *const i32, cfg: *mut *mut c_void, size: i32, n: *mut i32) -> u32;
        fn eglCreateContext(dpy: *mut c_void, cfg: *mut c_void, share: *mut c_void, attrib: *const i32) -> *mut c_void;
        fn eglCreatePbufferSurface(dpy: *mut c_void, cfg: *mut c_void, attrib: *const i32) -> *mut c_void;
        fn eglMakeCurrent(dpy: *mut c_void, draw: *mut c_void, read: *mut c_void, ctx: *mut c_void) -> u32;
        fn eglBindAPI(api: u32) -> u32;
        fn eglQueryString(dpy: *mut c_void, name: i32) -> *const i8;
    }

    const EGL_SURFACE_TYPE: i32 = 0x3033;
    const EGL_PBUFFER_BIT: i32 = 0x0001;
    const EGL_RENDERABLE_TYPE: i32 = 0x3040;
    const EGL_OPENGL_ES3_BIT: i32 = 0x0040;
    const EGL_RED_SIZE: i32 = 0x3024;
    const EGL_GREEN_SIZE: i32 = 0x3023;
    const EGL_BLUE_SIZE: i32 = 0x3022;
    const EGL_ALPHA_SIZE: i32 = 0x3021;
    const EGL_DEPTH_SIZE: i32 = 0x3025;
    const EGL_NONE: i32 = 0x3038;
    const EGL_WIDTH: i32 = 0x3057;
    const EGL_HEIGHT: i32 = 0x3056;
    const EGL_CONTEXT_CLIENT_VERSION: i32 = 0x3098;
    const EGL_OPENGL_ES_API: u32 = 0x30A0;
    const EGL_VERSION: i32 = 0x3054;

    /// Create a surfaceless GLES3 context. Works with Mesa/llvmpipe on a server.
    pub fn init_headless(width: i32, height: i32) -> Result<String, String> {
        unsafe {
            let dpy = eglGetDisplay(core::ptr::null_mut());
            if dpy.is_null() {
                return Err("eglGetDisplay failed".to_string());
            }
            let mut maj = 0;
            let mut min = 0;
            if eglInitialize(dpy, &mut maj, &mut min) == 0 {
                return Err("eglInitialize failed".to_string());
            }
            let cfg_attrib = [
                EGL_SURFACE_TYPE,
                EGL_PBUFFER_BIT,
                EGL_RENDERABLE_TYPE,
                EGL_OPENGL_ES3_BIT,
                EGL_RED_SIZE,
                8,
                EGL_GREEN_SIZE,
                8,
                EGL_BLUE_SIZE,
                8,
                EGL_ALPHA_SIZE,
                8,
                EGL_DEPTH_SIZE,
                24,
                EGL_NONE,
            ];
            let mut cfg: *mut c_void = core::ptr::null_mut();
            let mut n = 0;
            if eglChooseConfig(dpy, cfg_attrib.as_ptr(), &mut cfg, 1, &mut n) == 0 || n < 1 {
                return Err("no EGL config".to_string());
            }
            let pb_attrib = [EGL_WIDTH, width, EGL_HEIGHT, height, EGL_NONE];
            let surf = eglCreatePbufferSurface(dpy, cfg, pb_attrib.as_ptr());
            eglBindAPI(EGL_OPENGL_ES_API);
            let ctx_attrib = [EGL_CONTEXT_CLIENT_VERSION, 3, EGL_NONE];
            let ctx = eglCreateContext(dpy, cfg, core::ptr::null_mut(), ctx_attrib.as_ptr());
            if ctx.is_null() {
                return Err("eglCreateContext failed".to_string());
            }
            if eglMakeCurrent(dpy, surf, surf, ctx) == 0 {
                return Err("eglMakeCurrent failed".to_string());
            }
            let v = eglQueryString(dpy, EGL_VERSION);
            Ok(if v.is_null() {
                "EGL".to_string()
            } else {
                CStr::from_ptr(v).to_string_lossy().to_string()
            })
        }
    }
}
