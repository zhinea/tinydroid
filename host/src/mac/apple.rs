//! The OpenGL 4.1 that every macOS has (OpenGL.framework). It is loaded only when somebody wants it, so an app that the processor draws does not pay for it.
use std::ffi::{c_char, c_void, CStr};
use tinydroid_core::gl::host::Driver;

type CGLPixelFormatAttribute = i32;
type CGLPixelFormatObj = *mut c_void;
type CGLContextObj = *mut c_void;

const K_CGL_PFA_COLOR_SIZE: CGLPixelFormatAttribute = 8;
const K_CGL_PFA_ALPHA_SIZE: CGLPixelFormatAttribute = 11;
const K_CGL_PFA_DEPTH_SIZE: CGLPixelFormatAttribute = 12;
const K_CGL_PFA_RENDERER_ID: CGLPixelFormatAttribute = 70;
const K_CGL_RENDERER_GENERIC_FLOAT: CGLPixelFormatAttribute = 0x0002_0400;
const K_CGL_PFA_ACCELERATED: CGLPixelFormatAttribute = 73;
const K_CGL_PFA_ALLOW_OFFLINE_RENDERERS: CGLPixelFormatAttribute = 96;
const K_CGL_PFA_OPENGL_PROFILE: CGLPixelFormatAttribute = 99;
const K_CGL_OPENGL_VERSION_4_CORE: CGLPixelFormatAttribute = 0x4100;

struct Cgl {
    lib: *mut c_void,
    choose: unsafe extern "C" fn(*const CGLPixelFormatAttribute, *mut CGLPixelFormatObj, *mut i32) -> i32,
    create: unsafe extern "C" fn(CGLPixelFormatObj, CGLContextObj, *mut CGLContextObj) -> i32,
    destroy_pf: unsafe extern "C" fn(CGLPixelFormatObj) -> i32,
    destroy_ctx: unsafe extern "C" fn(CGLContextObj) -> i32,
    set_current: unsafe extern "C" fn(CGLContextObj) -> i32,
    error_str: unsafe extern "C" fn(i32) -> *const c_char,
}

pub struct AppleGl {
    f: Cgl,
    pf: CGLPixelFormatObj,
    ctxs: Vec<CGLContextObj>,
}

fn cgl_err(f: &Cgl, err: i32) -> String {
    let p = unsafe { (f.error_str)(err) };
    if p.is_null() { err.to_string() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}

pub fn open(_big: bool) -> Result<Box<dyn Driver>, String> {
    unsafe {
        let lib = libc::dlopen(c"/System/Library/Frameworks/OpenGL.framework/OpenGL".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL);
        if lib.is_null() { return Err("OpenGL.framework is not available".into()); }
        macro_rules! sym {
            ($name:literal) => {{
                let p = libc::dlsym(lib, $name.as_ptr());
                if p.is_null() {
                    libc::dlclose(lib);
                    return Err(format!("OpenGL.framework has no {:?}", $name));
                }
                std::mem::transmute(p)
            }};
        }
        let f = Cgl {
            lib,
            choose: sym!(c"CGLChoosePixelFormat"),
            create: sym!(c"CGLCreateContext"),
            destroy_pf: sym!(c"CGLDestroyPixelFormat"),
            destroy_ctx: sym!(c"CGLDestroyContext"),
            set_current: sym!(c"CGLSetCurrentContext"),
            error_str: sym!(c"CGLErrorString"),
        };
        let attrs = [
            K_CGL_PFA_OPENGL_PROFILE, K_CGL_OPENGL_VERSION_4_CORE,
            K_CGL_PFA_ACCELERATED,
            K_CGL_PFA_COLOR_SIZE, 24,
            K_CGL_PFA_ALPHA_SIZE, 8,
            K_CGL_PFA_DEPTH_SIZE, 24,
            K_CGL_PFA_ALLOW_OFFLINE_RENDERERS,
            0,
        ];
        let (mut pf, mut count) = (std::ptr::null_mut(), 0);
        let mut err = (f.choose)(attrs.as_ptr(), &mut pf, &mut count);
        // The Macs of GitHub have no graphics card for this. macOS can draw the same with the processor, which is enough for the tests, and for nobody else: ours is faster.
        if cfg!(test) && (err != 0 || pf.is_null()) {
            let soft = [K_CGL_PFA_OPENGL_PROFILE, K_CGL_OPENGL_VERSION_4_CORE, K_CGL_PFA_RENDERER_ID, K_CGL_RENDERER_GENERIC_FLOAT, K_CGL_PFA_COLOR_SIZE, 24, K_CGL_PFA_ALPHA_SIZE, 8, K_CGL_PFA_DEPTH_SIZE, 24, 0];
            err = (f.choose)(soft.as_ptr(), &mut pf, &mut count);
        }
        if err != 0 || pf.is_null() || count == 0 {
            let msg = format!("CGLChoosePixelFormat failed: {} ({err})", cgl_err(&f, err));
            libc::dlclose(lib);
            return Err(msg);
        }
        Ok(Box::new(AppleGl { f, pf, ctxs: vec![] }))
    }
}

impl Drop for AppleGl {
    fn drop(&mut self) {
        unsafe {
            (self.f.set_current)(std::ptr::null_mut());
            for ctx in self.ctxs.drain(..) {
                (self.f.destroy_ctx)(ctx);
            }
            (self.f.destroy_pf)(self.pf);
            libc::dlclose(self.f.lib);
        }
    }
}

impl Driver for AppleGl {
    fn create(&mut self, share: u64) -> u64 {
        let mut ctx = std::ptr::null_mut();
        let err = unsafe { (self.f.create)(self.pf, share as usize as CGLContextObj, &mut ctx) };
        if err != 0 || ctx.is_null() { return 0; }
        self.ctxs.push(ctx);
        ctx as usize as u64
    }

    fn destroy(&mut self, c: u64) {
        if let Some(i) = self.ctxs.iter().position(|x| *x as usize as u64 == c) {
            let ctx = self.ctxs.remove(i);
            unsafe {
                let _ = (self.f.destroy_ctx)(ctx);
            }
        }
    }

    fn current(&mut self, c: u64) -> bool {
        let h = if c == 0 { std::ptr::null_mut() } else { c as usize as CGLContextObj };
        unsafe { (self.f.set_current)(h) == 0 }
    }

    fn address(&mut self, n: &CStr) -> usize {
        unsafe { libc::dlsym(self.f.lib, n.as_ptr()) as usize }
    }

    fn es(&self) -> bool { false }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tinydroid_core::gl::api::A;
    use tinydroid_core::gl::{host, tex::F, Context, Surface};
    use std::cell::UnsafeCell;
    use std::ffi::CString;
    use std::rc::Rc;

    fn call(c: &mut Context, name: &str, i: &[u64]) -> u64 {
        let k = (0..).find(|&k| tinydroid_core::gl::api::fun(k).is_some_and(|(n, _)| n == name)).expect(name);
        let mut a = A::default();
        for (idx, &v) in i.iter().enumerate() { a.i[idx] = v; }
        host::call(c, k, &a)
    }

    fn call_f(c: &mut Context, name: &str, i: &[u64], f: &[f32]) -> u64 {
        let k = (0..).find(|&k| tinydroid_core::gl::api::fun(k).is_some_and(|(n, _)| n == name)).expect(name);
        let mut a = A::default();
        for (idx, &v) in i.iter().enumerate() { a.i[idx] = v; }
        for (idx, &v) in f.iter().enumerate() { a.f[idx] = v; }
        host::call(c, k, &a)
    }

    #[test]
    #[ignore = "requires a graphics card"]
    fn apple_gl41_renders_essl100_and_essl300_with_client_arrays() {
        assert!(host::way("gpu"));
        let mut c = Context::new(3, None);
        let msg = host::join(&mut c, None, || open(false));
        assert!(c.gpu.is_some(), "Apple GPU join failed: {msg:?}");
        println!("{}", msg.unwrap());

        let surf = Rc::new(UnsafeCell::new(Surface::new(64, 64, F::Rgba8, true, false)));
        c.draw = Some(surf.clone());
        c.read = Some(surf.clone());
        host::attach(&mut c);

        // Compile ESSL 1.00 shaders (attribute/varying/gl_FragColor/precision) and draw a client-side quad on VAO 0!
        let vs_src = CString::new("attribute vec2 pos; varying vec4 vcol; void main() { vcol = vec4(0.0, 1.0, 0.25, 1.0); gl_Position = vec4(pos, 0.0, 1.0); }").unwrap();
        let fs_src = CString::new("precision mediump float; varying vec4 vcol; void main() { gl_FragColor = vcol; }").unwrap();
        let vs = call(&mut c, "glCreateShader", &[0x8b31]) as u32;
        let fs = call(&mut c, "glCreateShader", &[0x8b30]) as u32;
        let vs_ptr = vs_src.as_ptr() as usize as u64;
        let fs_ptr = fs_src.as_ptr() as usize as u64;
        call(&mut c, "glShaderSource", &[vs as u64, 1, &vs_ptr as *const u64 as u64, 0]);
        call(&mut c, "glShaderSource", &[fs as u64, 1, &fs_ptr as *const u64 as u64, 0]);
        call(&mut c, "glCompileShader", &[vs as u64]);
        call(&mut c, "glCompileShader", &[fs as u64]);
        let mut ok = 0i32;
        call(&mut c, "glGetShaderiv", &[vs as u64, 0x8b81, &mut ok as *mut i32 as u64]);
        assert_eq!(ok, 1, "ESSL 1.00 vertex shader failed to compile");
        call(&mut c, "glGetShaderiv", &[fs as u64, 0x8b81, &mut ok as *mut i32 as u64]);
        assert_eq!(ok, 1, "ESSL 1.00 fragment shader failed to compile");

        let prog = call(&mut c, "glCreateProgram", &[]) as u32;
        call(&mut c, "glAttachShader", &[prog as u64, vs as u64]);
        call(&mut c, "glAttachShader", &[prog as u64, fs as u64]);
        let attr_name = CString::new("pos").unwrap();
        call(&mut c, "glBindAttribLocation", &[prog as u64, 0, attr_name.as_ptr() as usize as u64]);
        call(&mut c, "glLinkProgram", &[prog as u64]);
        call(&mut c, "glGetProgramiv", &[prog as u64, 0x8b82, &mut ok as *mut i32 as u64]);
        assert_eq!(ok, 1, "ESSL 1.00 program failed to link");

        // A uniform that is called `texture` has another name there, and the app finds it under its own.
        let (src, name) = (CString::new("precision mediump float; uniform sampler2D texture; void main() { gl_FragColor = texture2D(texture, vec2(0.5)); }").unwrap(), CString::new("texture").unwrap());
        let (sh, p, q) = (call(&mut c, "glCreateShader", &[0x8b30]), call(&mut c, "glCreateProgram", &[]), src.as_ptr() as u64);
        call(&mut c, "glShaderSource", &[sh, 1, &q as *const u64 as u64, 0]); call(&mut c, "glCompileShader", &[sh]);
        call(&mut c, "glAttachShader", &[p, vs as u64]); call(&mut c, "glAttachShader", &[p, sh]); call(&mut c, "glLinkProgram", &[p]);
        assert!(call(&mut c, "glGetUniformLocation", &[p, name.as_ptr() as u64]) as i32 >= 0);
        let (mut n, mut size, mut kind, mut text) = (0i32, 0i32, 0u32, [0u8; 32]);
        call(&mut c, "glGetActiveUniform", &[p, 0, 32, &mut n as *mut i32 as u64, &mut size as *mut i32 as u64, &mut kind as *mut u32 as u64, text.as_mut_ptr() as u64]);
        assert_eq!((n, &text[..8]), (7, &b"texture\0"[..]));

        // Test glInvalidateFramebuffer (missing on Apple 4.1 -> must succeed as no-op)
        let att = 0x1800u32;
        call(&mut c, "glInvalidateFramebuffer", &[0x8d40, 1, &att as *const u32 as u64]);

        // Test glTexStorage2D and GL_LUMINANCE swizzle on separate textures (immutable storage forbids glTexImage2D)
        let mut tex = 0u32;
        call(&mut c, "glGenTextures", &[1, &mut tex as *mut u32 as u64]);
        call(&mut c, "glBindTexture", &[0x0de1, tex as u64]);
        call(&mut c, "glTexStorage2D", &[0x0de1, 1, 0x8058, 16, 16]);
        let mut tex2 = 0u32;
        call(&mut c, "glGenTextures", &[1, &mut tex2 as *mut u32 as u64]);
        call(&mut c, "glBindTexture", &[0x0de1, tex2 as u64]);
        let lum = [200u8; 4];
        call(&mut c, "glTexImage2D", &[0x0de1, 0, 0x1909, 2, 2, 0, 0x1909, 0x1401, lum.as_ptr() as u64]);

        // Draw full-screen triangle via client-side pointer with VAO 0 & GL_ARRAY_BUFFER 0!
        let verts: [f32; 6] = [-1.0, -1.0, 3.0, -1.0, -1.0, 3.0];
        let indices: [u16; 3] = [0, 1, 2];
        call(&mut c, "glViewport", &[0, 0, 64, 64]);
        call_f(&mut c, "glClearColor", &[], &[0.0, 0.0, 0.0, 1.0]);
        call(&mut c, "glClear", &[0x4000]);
        call(&mut c, "glUseProgram", &[prog as u64]);
        call(&mut c, "glEnableVertexAttribArray", &[0]);
        call(&mut c, "glVertexAttribPointer", &[0, 2, 0x1406, 0, 0, verts.as_ptr() as u64]);
        call(&mut c, "glDrawElements", &[4, 3, 0x1403, indices.as_ptr() as u64]);
        assert_eq!(call(&mut c, "glGetError", &[]), 0, "GL error during client-array draw");

        // Verify pixels via host::swap -> Shot::whole
        let shown = host::swap(&mut c, &surf, true);
        let px = match shown {
            tinydroid_core::gl::Shown::Frame(frame) => {
                let mut out = vec![0u32; 64 * 64];
                frame.paint([0, 0, 64, 64], out.as_mut_ptr() as *mut u8, 64 * 4, F::Rgba8);
                out
            }
            _ => panic!("expected GPU frame"),
        };
        let center = px[32 * 64 + 32];
        let (r, g, b, a) = (center & 255, (center >> 8) & 255, (center >> 16) & 255, (center >> 24) & 255);
        assert!(r <= 2 && g >= 253 && b.abs_diff(64) <= 2 && a >= 253, "unexpected ESSL 1.00 pixel RGBA=({r},{g},{b},{a})");

        // Now verify ESSL 3.00 + ETC1 compressed texture software decode + VBO draw!
        let vs3 = CString::new("#version 300 es\nlayout(location=0) in vec2 pos;\nout vec2 uv;\nvoid main(){ uv = pos * 0.5 + 0.5; gl_Position = vec4(pos, 0.0, 1.0); }").unwrap();
        let fs3 = CString::new("#version 300 es\nprecision highp float;\nuniform sampler2D tex;\nin vec2 uv;\nout vec4 outColor;\nvoid main(){ outColor = texture(tex, uv); }").unwrap();
        let s_v3 = call(&mut c, "glCreateShader", &[0x8b31]) as u32;
        let s_f3 = call(&mut c, "glCreateShader", &[0x8b30]) as u32;
        let pv3 = vs3.as_ptr() as usize as u64;
        let pf3 = fs3.as_ptr() as usize as u64;
        call(&mut c, "glShaderSource", &[s_v3 as u64, 1, &pv3 as *const u64 as u64, 0]);
        call(&mut c, "glShaderSource", &[s_f3 as u64, 1, &pf3 as *const u64 as u64, 0]);
        call(&mut c, "glCompileShader", &[s_v3 as u64]);
        call(&mut c, "glCompileShader", &[s_f3 as u64]);
        call(&mut c, "glGetShaderiv", &[s_v3 as u64, 0x8b81, &mut ok as *mut i32 as u64]);
        assert_eq!(ok, 1, "ESSL 3.00 vertex shader failed to compile");
        call(&mut c, "glGetShaderiv", &[s_f3 as u64, 0x8b81, &mut ok as *mut i32 as u64]);
        assert_eq!(ok, 1, "ESSL 3.00 fragment shader failed to compile");
        let prog3 = call(&mut c, "glCreateProgram", &[]) as u32;
        call(&mut c, "glAttachShader", &[prog3 as u64, s_v3 as u64]);
        call(&mut c, "glAttachShader", &[prog3 as u64, s_f3 as u64]);
        call(&mut c, "glLinkProgram", &[prog3 as u64]);
        call(&mut c, "glGetProgramiv", &[prog3 as u64, 0x8b82, &mut ok as *mut i32 as u64]);
        assert_eq!(ok, 1, "ESSL 3.00 program failed to link");

        // Upload a 4x4 ETC1 compressed texture (individual mode, solid red R=255, G=0, B=0)
        // Base color 4-bit per channel: R1=15, R2=15 -> 0xff, G=0, B=0, diff=0, flip=0, tables=0, pixel indices=0 -> modifier +2 clamped
        let etc1_red: [u8; 8] = [0xff, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        let mut etc_tex = 0u32;
        call(&mut c, "glGenTextures", &[1, &mut etc_tex as *mut u32 as u64]);
        call(&mut c, "glBindTexture", &[0x0de1, etc_tex as u64]);
        call(&mut c, "glTexParameteri", &[0x0de1, 0x2801, 0x2600]);
        call(&mut c, "glTexParameteri", &[0x0de1, 0x2800, 0x2600]);
        call(&mut c, "glCompressedTexImage2D", &[0x0de1, 0, 0x8d64, 4, 4, 0, 8, etc1_red.as_ptr() as u64]);

        call(&mut c, "glUseProgram", &[prog3 as u64]);
        call(&mut c, "glDrawArrays", &[4, 0, 3]);
        assert_eq!(call(&mut c, "glGetError", &[]), 0, "GL error during ESSL 3.00 + ETC1 draw");

        let shown2 = host::swap(&mut c, &surf, true);
        let px2 = match shown2 {
            tinydroid_core::gl::Shown::Frame(frame) => {
                let mut out = vec![0u32; 64 * 64];
                frame.paint([0, 0, 64, 64], out.as_mut_ptr() as *mut u8, 64 * 4, F::Rgba8);
                out
            }
            _ => panic!("expected GPU frame for ESSL 3.00"),
        };
        let p2 = px2[32 * 64 + 32];
        let (r2, g2, b2, a2) = (p2 & 255, (p2 >> 8) & 255, (p2 >> 16) & 255, (p2 >> 24) & 255);
        assert!(r2 >= 245 && g2 <= 10 && b2 <= 10 && a2 >= 253, "unexpected ESSL 3.00 ETC1 pixel RGBA=({r2},{g2},{b2},{a2})");
    }
}
