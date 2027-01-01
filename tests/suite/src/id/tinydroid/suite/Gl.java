package id.tinydroid.suite;

import android.graphics.*;
import android.opengl.*;
import android.view.*;
import java.nio.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicInteger;
import javax.microedition.khronos.opengles.GL10;
import static android.opengl.GLES20.*;
import static id.tinydroid.suite.Suite.eq;

/** OpenGL ES from the inside of an app: what is drawn is read back and compared. */
final class Gl {
    static final int W = 64, H = 48;
    static EGLDisplay d; static EGLContext c; static EGLSurface p; static EGLConfig f;
    static void open(int version) {
        d = EGL14.eglGetDisplay(EGL14.EGL_DEFAULT_DISPLAY); int[] v = new int[2]; eq(EGL14.eglInitialize(d, v, 0, v, 1), true); eq(v[0], 1);
        EGLConfig[] l = new EGLConfig[1]; int[] n = new int[1];
        eq(EGL14.eglChooseConfig(d, new int[] { EGL14.EGL_RED_SIZE, 8, EGL14.EGL_ALPHA_SIZE, 8, EGL14.EGL_DEPTH_SIZE, 16, EGL14.EGL_STENCIL_SIZE, 8, EGL14.EGL_RENDERABLE_TYPE, version == 1 ? 1 : 4, EGL14.EGL_NONE }, 0, l, 0, 1, n, 0), true); eq(n[0], 1); f = l[0];
        for (int[] q : new int[][] { { EGL14.EGL_RED_SIZE, 8 }, { EGL14.EGL_ALPHA_SIZE, 8 }, { EGL14.EGL_STENCIL_SIZE, 8 } }) { eq(EGL14.eglGetConfigAttrib(d, f, q[0], v, 0), true); eq(v[0], q[1]); }
        c = EGL14.eglCreateContext(d, f, EGL14.EGL_NO_CONTEXT, new int[] { EGL14.EGL_CONTEXT_CLIENT_VERSION, version, EGL14.EGL_NONE }, 0);
        p = EGL14.eglCreatePbufferSurface(d, f, new int[] { EGL14.EGL_WIDTH, W, EGL14.EGL_HEIGHT, H, EGL14.EGL_NONE }, 0);
        eq(EGL14.eglMakeCurrent(d, p, p, c), true); eq(EGL14.eglGetError(), EGL14.EGL_SUCCESS); eq(EGL14.eglGetCurrentContext(), c);
        glViewport(0, 0, W, H);
    }
    static void close() { eq(glGetError(), 0); EGL14.eglMakeCurrent(d, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_CONTEXT); EGL14.eglDestroySurface(d, p); EGL14.eglDestroyContext(d, c); eq(EGL14.eglGetCurrentContext(), EGL14.EGL_NO_CONTEXT); }
    static int pixel(int x, int y) { ByteBuffer b = ByteBuffer.allocateDirect(4).order(ByteOrder.BIG_ENDIAN); glReadPixels(x, y, 1, 1, GL_RGBA, GL_UNSIGNED_BYTE, b); return b.getInt(0); }
    /** Colours as RRGGBBAA; a little apart is all right */
    static void near(int got, int want, int by) { for (int s = 0; s < 32; s += 8) if (Math.abs((got >>> s & 255) - (want >>> s & 255)) > by) throw new AssertionError("got " + Integer.toHexString(got) + ", want " + Integer.toHexString(want)); }
    static int shader(int kind, String s) { int h = glCreateShader(kind); glShaderSource(h, s); glCompileShader(h); int[] ok = new int[1]; glGetShaderiv(h, GL_COMPILE_STATUS, ok, 0); if (ok[0] == 0) throw new AssertionError(glGetShaderInfoLog(h)); return h; }
    static int program(String v, String f) { int h = glCreateProgram(); glAttachShader(h, shader(GL_VERTEX_SHADER, v)); glAttachShader(h, shader(GL_FRAGMENT_SHADER, f)); glBindAttribLocation(h, 0, "a"); glLinkProgram(h); int[] ok = new int[1]; glGetProgramiv(h, GL_LINK_STATUS, ok, 0); if (ok[0] == 0) throw new AssertionError(glGetProgramInfoLog(h)); glUseProgram(h); return h; }
    static FloatBuffer floats(float... v) { FloatBuffer b = ByteBuffer.allocateDirect(v.length * 4).order(ByteOrder.nativeOrder()).asFloatBuffer(); b.put(v).position(0); return b; }
    static final FloatBuffer ALL = floats(-1, -1, 1, -1, -1, 1, 1, 1);
    static void all() { glVertexAttribPointer(0, 2, GL_FLOAT, false, 0, ALL); glEnableVertexAttribArray(0); glDrawArrays(GL_TRIANGLE_STRIP, 0, 4); }
    static void corners() { glVertexAttribPointer(0, 2, GL_FLOAT, false, 0, floats(-1, -1, 1, -1, -1, 1, 1, 1)); }
    static java.lang.ref.WeakReference<Object> lent() { FloatBuffer b = floats(1, 2, 3, 4); glEnableVertexAttribArray(0); glVertexAttribPointer(0, 2, GL_FLOAT, false, 0, b); return new java.lang.ref.WeakReference<>(b); }
    static int texture(int target) { int[] t = new int[1]; glGenTextures(1, t, 0); glBindTexture(target, t[0]); glTexParameteri(target, GL_TEXTURE_MIN_FILTER, GL_NEAREST); glTexParameteri(target, GL_TEXTURE_MAG_FILTER, GL_NEAREST); return t[0]; }

    /** Draw what such a texture shows, the right way up, over everything. */
    static void outer(SurfaceTexture x) {
        float[] m = new float[16]; x.getTransformMatrix(m);
        int h = program("attribute vec2 a; varying vec2 v; uniform mat4 m; void main() { v = (m * vec4(a * .5 + .5, 0., 1.)).xy; gl_Position = vec4(a, 0., 1.); }", "#extension GL_OES_EGL_image_external : require\nprecision mediump float; varying vec2 v; uniform samplerExternalOES s; void main() { gl_FragColor = texture2D(s, v); }");
        glUniformMatrix4fv(glGetUniformLocation(h, "m"), 1, false, m, 0); all();
    }
    static void run(Suite s) {
        s.test("media effects", () -> {
            open(2);
            // left half dark red, right half light blue
            Bitmap b = Bitmap.createBitmap(32, 32, Bitmap.Config.ARGB_8888); for (int y = 0; y < 32; y++) for (int x = 0; x < 32; x++) b.setPixel(x, y, x < 16 ? 0xff602010 : 0xffa0b0f0);
            int from = texture(GL_TEXTURE_2D); GLUtils.texImage2D(GL_TEXTURE_2D, 0, b, 0);
            android.media.effect.EffectContext e = android.media.effect.EffectContext.createWithCurrentGlContext(); android.media.effect.EffectFactory f = e.getFactory();
            int[] fbo = new int[1]; glGenFramebuffers(1, fbo, 0);
            Object[][] all = { { "EFFECT_NEGATIVE", 0x9fdfefff, 0x5f4f0fff }, { "EFFECT_GRAYSCALE", 0x343434ff, 0xb2b2b2ff }, { "EFFECT_FLIP", 0xa0b0f0ff, 0x602010ff, "horizontal", true }, { "EFFECT_BRIGHTNESS", 0xc04020ff, 0xffffffff, "brightness", 2f }, { "EFFECT_AUTOFIX", 0, 0, "scale", .5f } };
            for (Object[] a : all) {
                android.media.effect.Effect x = f.createEffect((String) android.media.effect.EffectFactory.class.getField((String) a[0]).get(null)); if (a.length > 3) x.setParameter((String) a[3], a[4]);
                // nobody has given this one a size or a filter
                int[] n = new int[1]; glGenTextures(1, n, 0); int to = n[0]; x.apply(from, 32, 32, to); x.release(); eq(glGetError(), 0);
                glBindTexture(GL_TEXTURE_2D, to); glGetTexParameteriv(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, n, 0); eq(n[0], GL_LINEAR);
                glBindFramebuffer(GL_FRAMEBUFFER, fbo[0]); glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, to, 0); glFinish(); int l = pixel(4, 9), r = pixel(27, 9); glBindFramebuffer(GL_FRAMEBUFFER, 0);
                if ((Integer) a[1] != 0) { near(l, (Integer) a[1], 3); near(r, (Integer) a[2], 3); } else if (l >>> 24 < 0x20 || (r >>> 8 & 255) < 0x80) throw new AssertionError("fixed: " + Integer.toHexString(l) + " " + Integer.toHexString(r));
            }
            e.release();
            // the numbers that a shader draws with are there until it has drawn, however often memory is collected in between
            e = android.media.effect.EffectContext.createWithCurrentGlContext(); android.media.effect.Effect[] two = { e.getFactory().createEffect(android.media.effect.EffectFactory.EFFECT_NEGATIVE), e.getFactory().createEffect(android.media.effect.EffectFactory.EFFECT_GRAYSCALE) }; int to = texture(GL_TEXTURE_2D);
            java.util.concurrent.atomic.AtomicBoolean end = new java.util.concurrent.atomic.AtomicBoolean(); Thread g = new Thread(() -> { while (!end.get()) Runtime.getRuntime().gc(); }); g.start(); long stop = System.nanoTime() + 1000000000L;
            try { for (int i = 0; System.nanoTime() < stop; i++) { two[i & 1].apply(from, 32, 32, to); glBindFramebuffer(GL_FRAMEBUFFER, fbo[0]); glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, to, 0); int l = pixel(4, 9), r = pixel(27, 9); glBindFramebuffer(GL_FRAMEBUFFER, 0); near(l, (Integer) all[i & 1][1], 3); near(r, (Integer) all[i & 1][2], 3); } } finally { end.set(true); g.join(); }
            e.release(); close();
        });
        s.test("vertices that only opengl knows of", () -> {
            open(2); program("attribute vec2 a; void main() { gl_Position = vec4(a, 0., 1.); }", "void main() { gl_FragColor = vec4(1.); }"); glEnableVertexAttribArray(0); glClearColor(0, 0, 0, 1);
            for (int i = 0; i < 3; i++) {
                corners(); java.lang.ref.WeakReference<Object> next = new java.lang.ref.WeakReference<>(floats(i));
                // what was made after them has been collected, and something else is where it was
                for (int k = 0; next.get() != null && k < 1000; k++) { Runtime.getRuntime().gc(); Thread.sleep(1); } eq(next.get(), null); FloatBuffer[] others = new FloatBuffer[1000]; for (int k = 0; k < others.length; k++) others[k] = floats(new float[8]);
                glClear(GL_COLOR_BUFFER_BIT); glDrawArrays(GL_TRIANGLE_STRIP, 0, 4); near(pixel(5, 5), 0xffffffff, 0);
            }
            // and not longer: another one comes in its place, nothing reads there any more, or what remembers it is deleted
            for (int way = 0; way < 3; way++) {
                int[] v = new int[1]; if (way == 2) { GLES30.glGenVertexArrays(1, v, 0); GLES30.glBindVertexArray(v[0]); }
                java.lang.ref.WeakReference<Object> b = lent(); if (way == 0) corners(); else if (way == 1) glDisableVertexAttribArray(0); else GLES30.glDeleteVertexArrays(1, v, 0);
                for (int k = 0; b.get() != null && k < 1000; k++) { Runtime.getRuntime().gc(); Thread.sleep(1); } eq(b.get(), null);
            }
            close();
        });
        s.test("egl", () -> {
            open(2);
            if (!glGetString(GL_VERSION).startsWith("OpenGL ES 2") && !glGetString(GL_VERSION).startsWith("OpenGL ES 3")) throw new AssertionError(glGetString(GL_VERSION));
            int[] v = new int[1]; eq(EGL14.eglQuerySurface(d, p, EGL14.EGL_WIDTH, v, 0), true); eq(v[0], W);
            eq(EGL14.eglQuerySurface(d, p, 0x1234, v, 0), false); eq(EGL14.eglGetError(), EGL14.EGL_BAD_ATTRIBUTE);
            glClearColor(1, 0.5f, 0, 1); glClear(GL_COLOR_BUFFER_BIT); near(pixel(3, 3), 0xff8000ff, 1);
            glEnable(GL_SCISSOR_TEST); glScissor(8, 8, 8, 8); glClearColor(0, 0, 1, 1); glClear(GL_COLOR_BUFFER_BIT); glDisable(GL_SCISSOR_TEST);
            near(pixel(8, 15), 0x0000ffff, 0); near(pixel(7, 15), 0xff8000ff, 1); near(pixel(8, 16), 0xff8000ff, 1);
            glEnable(0x1234); eq(glGetError(), GL_INVALID_ENUM); eq(glGetError(), 0);
            close();
        });
        s.test("shaders", () -> {
            open(2);
            int h = program("attribute vec2 a; varying vec2 v; void main() { v = a * .5 + .5; gl_Position = vec4(a, 0., 1.); }",
                "precision mediump float; varying vec2 v; uniform vec4 u[2]; uniform mat2 m; void main() { vec2 q = m * v; float s = 0.; for (int i = 0; i < 4; i++) s += .1; gl_FragColor = v.x < .5 ? vec4(q, s, 1.) : u[1] * (v.y > .5 ? 1. : .5); }");
            glUniform4fv(glGetUniformLocation(h, "u"), 2, new float[] { 0, 0, 0, 0, 1, .5f, .25f, 1 }, 0);
            glUniformMatrix2fv(glGetUniformLocation(h, "m"), 1, false, new float[] { 0, 1, 1, 0 }, 0);
            all();
            near(pixel(16, 12), 0x424266ff, 3); near(pixel(48, 40), 0xff8040ff, 1); near(pixel(48, 8), 0x80402080, 1);
            // blending, and depth in front of it
            glEnable(GL_BLEND); glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA); glClearColor(0, 0, 0, 1); glClear(GL_COLOR_BUFFER_BIT);
            program("attribute vec2 a; void main() { gl_Position = vec4(a, 0., 1.); }", "precision mediump float; void main() { gl_FragColor = vec4(1., 1., 1., .5); }"); all(); all();
            near(pixel(20, 20), 0xbfbfbfff & 0xffffff00 | 0xbf, 80); int g = pixel(20, 20) >>> 24; if (Math.abs(g - 191) > 2) throw new AssertionError("blended to " + g);
            int bad = glCreateShader(GL_FRAGMENT_SHADER); glShaderSource(bad, "precision mediump float;\nvoid main() {\n gl_FragColor = vec3(1.);\n}"); glCompileShader(bad); int[] ok = new int[1]; glGetShaderiv(bad, GL_COMPILE_STATUS, ok, 0); eq(ok[0], 0);
            if (!glGetShaderInfoLog(bad).contains("0:3")) throw new AssertionError(glGetShaderInfoLog(bad));
            close();
        });
        s.test("textures", () -> {
            open(2);
            Bitmap b = Bitmap.createBitmap(4, 4, Bitmap.Config.ARGB_8888); for (int i = 0; i < 16; i++) b.setPixel(i & 3, i >> 2, 0xff000000 | i * 16 << 16 | 255 - i * 16);
            int t = texture(GL_TEXTURE_2D); GLUtils.texImage2D(GL_TEXTURE_2D, 0, b, 0);
            String v = "attribute vec2 a; varying vec2 v; uniform float k; void main() { v = (a * .5 + .5) * k; gl_Position = vec4(a, 0., 1.); }", q = "precision mediump float; varying vec2 v; uniform sampler2D s; void main() { gl_FragColor = texture2D(s, v); }";
            int h = program(v, q); glUniform1f(glGetUniformLocation(h, "k"), 1); all();
            near(pixel(8, 6), 0x0000ffff, 0); near(pixel(24, 6), 0x1000efff, 0); near(pixel(63, 47), 0xf0000fff, 0);
            glUniform1f(glGetUniformLocation(h, "k"), 2); all(); near(pixel(36, 3), 0x0000ffff, 0);
            // into a texture, and from there to the screen
            int to = texture(GL_TEXTURE_2D); glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, 16, 16, 0, GL_RGBA, GL_UNSIGNED_BYTE, null); int[] fb = new int[1]; glGenFramebuffers(1, fb, 0); glBindFramebuffer(GL_FRAMEBUFFER, fb[0]);
            glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, to, 0); eq(glCheckFramebufferStatus(GL_FRAMEBUFFER), GL_FRAMEBUFFER_COMPLETE);
            glViewport(0, 0, 16, 16); glClearColor(0, 1, 0, 1); glClear(GL_COLOR_BUFFER_BIT); near(pixel(5, 5), 0x00ff00ff, 0); glBindFramebuffer(GL_FRAMEBUFFER, 0); glViewport(0, 0, W, H); all(); near(pixel(5, 5), 0x00ff00ff, 0);
            close();
        });
        s.test("textures in astc", () -> {
            open(2); eq((" " + glGetString(GL_EXTENSIONS) + " ").contains(" GL_KHR_texture_compression_astc_ldr "), true);
            // two by two blocks of 6 x 6 pixels, each of one colour, and then another one in place of the last
            int[] l = { 0xff0000ff, 0x00ff0080, 0x0000ffff, 0x20406080, 0xf0c010ff }; ByteBuffer b = ByteBuffer.allocateDirect(80); for (int c : l) { b.putLong(0xfcfdffffffffffffL); for (int k = 24; k >= 0; k -= 8) b.put((byte) (c >> k)).put((byte) (c >> k)); }
            texture(GL_TEXTURE_2D); glCompressedTexImage2D(GL_TEXTURE_2D, 0, 0x93b4, 12, 12, 0, 64, b.position(0)); eq(glGetError(), 0);
            program("attribute vec2 a; varying vec2 v; void main() { v = a * .5 + .5; gl_Position = vec4(a, 0., 1.); }", "precision mediump float; varying vec2 v; uniform sampler2D s; void main() { gl_FragColor = texture2D(s, v); }"); all();
            near(pixel(8, 6), l[0], 0); near(pixel(56, 6), l[1], 0); near(pixel(8, 42), l[2], 0); near(pixel(56, 42), l[3], 0);
            glCompressedTexSubImage2D(GL_TEXTURE_2D, 0, 6, 6, 6, 6, 0x93b4, 16, b.position(64)); all(); near(pixel(56, 42), l[4], 0); near(pixel(8, 42), l[2], 0);
            close();
        });
        s.test("opengl es 3", () -> {
            open(3);
            int[] n = new int[4]; GLES30.glGenVertexArrays(1, n, 0); GLES30.glBindVertexArray(n[0]); glGenBuffers(2, n, 1);
            glBindBuffer(GL_ARRAY_BUFFER, n[1]); glBufferData(GL_ARRAY_BUFFER, 32, floats(-1, -1, -.5f, -1, -1, 1, -.5f, 1), GL_STATIC_DRAW); glVertexAttribPointer(0, 2, GL_FLOAT, false, 0, 0); glEnableVertexAttribArray(0);
            int h = program("#version 300 es\nin vec2 a; layout(std140) uniform B { vec4 c[4]; }; flat out vec4 v; void main() { v = c[gl_InstanceID]; gl_Position = vec4(a.x + float(gl_InstanceID) * .5, a.y, 0., 1.); }",
                "#version 300 es\nprecision highp float; flat in vec4 v; out vec4 o; void main() { uint k = uint(v.w * 255.); o = vec4(v.rgb, float(k & 15u) / 15.); }");
            glBindBuffer(GLES30.GL_UNIFORM_BUFFER, n[2]); glBufferData(GLES30.GL_UNIFORM_BUFFER, 64, floats(1, 0, 0, 1, 0, 1, 0, 1, 0, 0, 1, 1, 1, 1, 0, 1), GL_STATIC_DRAW); GLES30.glUniformBlockBinding(h, GLES30.glGetUniformBlockIndex(h, "B"), 3); GLES30.glBindBufferBase(GLES30.GL_UNIFORM_BUFFER, 3, n[2]);
            GLES30.glDrawArraysInstanced(GL_TRIANGLE_STRIP, 0, 4, 4);
            near(pixel(8, 20), 0xff0000ff, 0); near(pixel(24, 20), 0x00ff00ff, 0); near(pixel(40, 20), 0x0000ffff, 0); near(pixel(56, 20), 0xffff00ff, 0);
            close();
        });
        s.test("opengl es 1", () -> {
            open(1);
            GLES10.glViewport(0, 0, W, H); GLES10.glMatrixMode(GL10.GL_PROJECTION); GLES10.glLoadIdentity(); GLES10.glOrthof(0, W, 0, H, -1, 1); GLES10.glMatrixMode(GL10.GL_MODELVIEW); GLES10.glLoadIdentity(); GLES10.glTranslatef(16, 0, 0);
            GLES10.glClear(GL_COLOR_BUFFER_BIT); GLES10.glEnableClientState(GL10.GL_VERTEX_ARRAY); GLES10.glVertexPointer(2, GL_FLOAT, 0, floats(0, 0, 16, 0, 0, 48, 16, 48)); GLES10.glColor4f(1, 0, .5f, 1); GLES10.glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
            near(pixel(20, 20), 0xff0080ff, 1); near(pixel(12, 20) & ~255, 0, 0); near(pixel(36, 20) & ~255, 0, 0);
            close();
        });
        s.test("surface texture", () -> {
            open(2);
            int t = texture(GLES11Ext.GL_TEXTURE_EXTERNAL_OES); SurfaceTexture x = new SurfaceTexture(t); x.setDefaultBufferSize(32, 32); Surface u = new Surface(x);
            Canvas k = u.lockCanvas(null); k.drawColor(0xff102030); Paint r = new Paint(); r.setColor(0xffff0000); k.drawRect(0, 0, 16, 16, r); u.unlockCanvasAndPost(k);
            for (int i = 0; i < 100 && x.getTimestamp() == 0; i++) { Thread.sleep(2); x.updateTexImage(); }
            outer(x); near(pixel(8, 40), 0xff0000ff, 0); near(pixel(8, 8), 0x102030ff, 0); near(pixel(40, 40), 0x102030ff, 0);
            u.release(); x.release(); close();
        });
        s.test("one picture after a window has got another size", () -> {
            // Flutter does this when the device is turned: it asks for the size, draws once, and the page stays like that
            open(2); SurfaceTexture t = new SurfaceTexture(false); t.setDefaultBufferSize(64, 32); Surface w = new Surface(t);
            EGLSurface z = EGL14.eglCreateWindowSurface(d, f, w, new int[] { EGL14.EGL_NONE }, 0); eq(EGL14.eglMakeCurrent(d, z, z, c), true); int[] n = { 0 };
            glViewport(0, 0, 64, 32); glClearColor(0, 1, 0, 1); glClear(GL_COLOR_BUFFER_BIT); eq(EGL14.eglSwapBuffers(d, z), true);
            t.setDefaultBufferSize(32, 64);
            EGL14.eglQuerySurface(d, z, EGL14.EGL_WIDTH, n, 0); eq(n[0], 32); EGL14.eglQuerySurface(d, z, EGL14.EGL_HEIGHT, n, 0); eq(n[0], 64);
            glViewport(0, 0, 32, 64); glClearColor(1, 0, 0, 1); glClear(GL_COLOR_BUFFER_BIT);
            ByteBuffer b = ByteBuffer.allocateDirect(4); glReadPixels(5, 60, 1, 1, GL_RGBA, GL_UNSIGNED_BYTE, b); eq(b.get(0) & 255, 255); eq(b.get(1) & 255, 0);
            // in the middle of a picture nothing changes: it is finished as it was begun
            t.setDefaultBufferSize(16, 16); b.clear(); glReadPixels(5, 60, 1, 1, GL_RGBA, GL_UNSIGNED_BYTE, b); eq(b.get(0) & 255, 255); eq(EGL14.eglSwapBuffers(d, z), true);
            EGL14.eglMakeCurrent(d, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_CONTEXT); EGL14.eglDestroySurface(d, z); w.release(); t.release();
        });
        s.test("a picture has the size that its window had when it was begun", () -> {
            open(3); glClearColor(0, 0, 1, 1); glClear(GL_COLOR_BUFFER_BIT); SurfaceTexture t = new SurfaceTexture(false); Surface w = new Surface(t); int red = 0xff0000ff; int[] n = new int[4];
            EGLSurface z = EGL14.eglCreateWindowSurface(d, f, w, new int[] { EGL14.EGL_NONE }, 0); eq(EGL14.eglMakeCurrent(d, z, z, c), true); glViewport(0, 0, 64, 64); glClearColor(1, 0, 0, 1);
            program("attribute vec2 a; void main() { gl_Position = vec4(a, 0., 1.); }", "precision mediump float; void main() { gl_FragColor = vec4(1., 0., 0., 1.); }");
            int x = texture(GL_TEXTURE_2D); glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, 64, 64, 0, GL_RGBA, GL_UNSIGNED_BYTE, null); glGenFramebuffers(1, n, 0); int o = n[0];
            Runnable[] ways = { () -> glClear(GL_COLOR_BUFFER_BIT), () -> GLES30.glClearBufferfv(GLES30.GL_COLOR, 0, new float[] { 1, 0, 0, 1 }, 0), Gl::all };
            for (Runnable draw : ways) {
                t.setDefaultBufferSize(64, 32); draw.run(); eq(EGL14.eglSwapBuffers(d, z), true);
                // what goes into a framebuffer object is not in the window yet, and the window may change while one is bound
                glBindFramebuffer(GL_FRAMEBUFFER, o); glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, x, 0); glClear(GL_COLOR_BUFFER_BIT);
                t.setDefaultBufferSize(32, 64); near(pixel(5, 60), red, 0); glClear(GL_COLOR_BUFFER_BIT); glBindFramebuffer(GL_FRAMEBUFFER, 0);
                draw.run(); near(pixel(5, 60), red, 0);
                t.setDefaultBufferSize(16, 16); near(pixel(5, 60), red, 0); eq(EGL14.eglSwapBuffers(d, z), true);
            }
            // the same for a window that keeps its picture, and for one that is not read from
            eq(EGL14.eglSurfaceAttrib(d, z, EGL14.EGL_SWAP_BEHAVIOR, EGL14.EGL_BUFFER_PRESERVED), true); glClear(GL_COLOR_BUFFER_BIT); eq(EGL14.eglSwapBuffers(d, z), true);
            t.setDefaultBufferSize(32, 64); glClear(GL_COLOR_BUFFER_BIT); near(pixel(5, 60), red, 0); eq(EGL14.eglSwapBuffers(d, z), true);
            eq(EGL14.eglMakeCurrent(d, z, p, c), true); glClear(GL_COLOR_BUFFER_BIT); eq(EGL14.eglSwapBuffers(d, z), true);
            t.setDefaultBufferSize(48, 80); glClear(GL_COLOR_BUFFER_BIT); near(pixel(5, 40), 0x0000ffff, 0); eq(EGL14.eglMakeCurrent(d, z, z, c), true); near(pixel(40, 75), red, 0);
            glGetIntegerv(GL_VIEWPORT, n, 0); eq(n[2], 64); eq(n[3], 64); eq(glGetError(), 0);
            EGL14.eglMakeCurrent(d, p, p, c); EGL14.eglDestroySurface(d, z); w.release(); t.release(); close();
        });
        s.test("opengl contexts", () -> {
            open(3);
            int[] n = new int[4], want = { EGL14.EGL_CONTEXT_CLIENT_VERSION, 3, EGL14.EGL_NONE };
            String v = "attribute vec2 a; void main() { gl_Position = vec4(a, 0., 1.); }", q = "precision mediump float; uniform sampler2D s; void main() { gl_FragColor = texture2D(s, vec2(.5)); }";
            // "0" is the window, whatever stands behind it
            glGetIntegerv(GL_FRAMEBUFFER_BINDING, n, 0); eq(n[0], 0); eq(glCheckFramebufferStatus(GL_FRAMEBUFFER), GL_FRAMEBUFFER_COMPLETE);
            glGetFramebufferAttachmentParameteriv(GL_FRAMEBUFFER, GL_BACK, GL_FRAMEBUFFER_ATTACHMENT_OBJECT_TYPE, n, 0); eq(n[0], 0x8218);
            glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, 0, 0); eq(glGetError(), GL_INVALID_OPERATION);
            // two contexts with the same textures, and one that has nothing to do with them
            int t = texture(GL_TEXTURE_2D); IntBuffer px = ByteBuffer.allocateDirect(4).order(ByteOrder.BIG_ENDIAN).asIntBuffer(); px.put(0, 0x10203040); glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, 1, 1, 0, GL_RGBA, GL_UNSIGNED_BYTE, px); glFinish();
            EGLContext one = c, two = EGL14.eglCreateContext(d, f, one, want, 0), other = EGL14.eglCreateContext(d, f, EGL14.EGL_NO_CONTEXT, want, 0);
            eq(EGL14.eglMakeCurrent(d, p, p, other), true); eq(glIsTexture(t), false); glClearColor(1, 1, 1, 1);
            eq(EGL14.eglMakeCurrent(d, p, p, two), true); eq(glIsTexture(t), true); glGetIntegerv(GL_TEXTURE_BINDING_2D, n, 0); eq(n[0], 0); glViewport(0, 0, W, H);
            glBindTexture(GL_TEXTURE_2D, t); program(v, q); all(); near(pixel(5, 5), 0x10203040, 0);
            // framebuffer objects belong to one context, what they lead to does not
            glGenFramebuffers(1, n, 1); glBindFramebuffer(GL_FRAMEBUFFER, n[1]); glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, t, 0); glClearColor(1, 0, 1, 1); glClear(GL_COLOR_BUFFER_BIT); near(pixel(0, 0), 0xff00ffff, 0);
            GLES30.glBindFramebuffer(GLES30.GL_DRAW_FRAMEBUFFER, 0); glGetIntegerv(GL_FRAMEBUFFER_BINDING, n, 0); eq(n[0], 0); glGetIntegerv(GLES30.GL_READ_FRAMEBUFFER_BINDING, n, 0); eq(n[0], n[1]);
            GLES30.glBlitFramebuffer(0, 0, 1, 1, 8, 8, 16, 16, GL_COLOR_BUFFER_BIT, GL_NEAREST); glDeleteFramebuffers(1, n, 1); near(pixel(8, 8), 0xff00ffff, 0); near(pixel(7, 8), 0x10203040, 0); eq(glGetError(), 0); glFinish();
            eq(EGL14.eglMakeCurrent(d, p, p, one), true); glBindTexture(GL_TEXTURE_2D, t); program(v, q); all(); near(pixel(5, 5), 0xff00ffff, 0); eq(glGetError(), 0);
            // another thread loads while this one draws
            int[] made = new int[1]; Object[] bad = new Object[1]; EGLSurface small = EGL14.eglCreatePbufferSurface(d, f, new int[] { EGL14.EGL_WIDTH, 1, EGL14.EGL_HEIGHT, 1, EGL14.EGL_NONE }, 0);
            Thread x = new Thread(() -> { try { eq(EGL14.eglMakeCurrent(d, small, small, two), true); IntBuffer b = ByteBuffer.allocateDirect(4).order(ByteOrder.BIG_ENDIAN).asIntBuffer(); int k = 0; for (int i = 0; i < 20; i++) { b.put(0, i << 24 | 0x8040ff); int u = texture(GL_TEXTURE_2D); glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, 1, 1, 0, GL_RGBA, GL_UNSIGNED_BYTE, b); k = u; Thread.sleep(1); } glFinish(); eq(glGetError(), 0); EGL14.eglMakeCurrent(d, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_CONTEXT); made[0] = k; } catch (Throwable e) { bad[0] = e; } });
            x.start(); while (x.isAlive()) { all(); near(pixel(9, 9), 0xff00ffff, 0); Thread.sleep(1); } if (bad[0] != null) throw new AssertionError(bad[0]);
            glBindTexture(GL_TEXTURE_2D, made[0]); all(); near(pixel(5, 5), 0x138040ff, 0);
            EGL14.eglDestroySurface(d, small); EGL14.eglDestroyContext(d, two); EGL14.eglDestroyContext(d, other); all(); near(pixel(5, 5), 0x138040ff, 0);
            close();
        });
        s.test("views with opengl", () -> {
            CountDownLatch done = new CountDownLatch(30); AtomicInteger first = new AtomicInteger(); long[] at = new long[2]; View[] v = new View[2]; Bitmap[] got = new Bitmap[1]; CountDownLatch seen = new CountDownLatch(1);
            s.runOnUiThread(() -> {
                GLSurfaceView g = new GLSurfaceView(s); g.setEGLContextClientVersion(2);
                g.setRenderer(new GLSurfaceView.Renderer() {
                    public void onSurfaceCreated(GL10 q, javax.microedition.khronos.egl.EGLConfig e) { first.set(glGetString(GL_VERSION) == null ? -1 : 1); }
                    public void onSurfaceChanged(GL10 q, int w, int h) { glViewport(0, 0, w, h); first.set(w); }
                    public void onDrawFrame(GL10 q) { if (at[0] == 0) at[0] = System.nanoTime(); at[1] = System.nanoTime(); glClearColor(0, 1, 1, 1); glClear(GL_COLOR_BUFFER_BIT); done.countDown(); }
                });
                TextureView t = new TextureView(s);
                t.setSurfaceTextureListener(new TextureView.SurfaceTextureListener() {
                    public void onSurfaceTextureAvailable(SurfaceTexture x, int w, int h) { new Thread(() -> { open(2); EGLSurface z = EGL14.eglCreateWindowSurface(d, f, x, new int[] { EGL14.EGL_NONE }, 0); eq(EGL14.eglMakeCurrent(d, z, z, c), true); glViewport(0, 0, w, h); glClearColor(1, 0, 1, 1); glClear(GL_COLOR_BUFFER_BIT); eq(EGL14.eglSwapBuffers(d, z), true); EGL14.eglMakeCurrent(d, p, p, c); EGL14.eglDestroySurface(d, z); close(); }).start(); }
                    public void onSurfaceTextureSizeChanged(SurfaceTexture x, int w, int h) { }
                    public boolean onSurfaceTextureDestroyed(SurfaceTexture x) { return true; }
                    public void onSurfaceTextureUpdated(SurfaceTexture x) { got[0] = t.getBitmap(); seen.countDown(); }
                });
                s.addContentView(g, new ViewGroup.LayoutParams(200, 100)); s.addContentView(t, new ViewGroup.LayoutParams(100, 100)); v[0] = g; v[1] = t;
            });
            eq(done.await(5, TimeUnit.SECONDS), true); eq(first.get(), 200); eq(seen.await(5, TimeUnit.SECONDS), true); eq(Integer.toHexString(got[0].getPixel(50, 50)), "ffff00ff");
            // no more than one frame for each beat of the screen
            long ms = (at[1] - at[0]) / 1000000; if (ms < 400) throw new AssertionError("30 frames in " + ms + " ms");
            s.runOnUiThread(() -> { ((GLSurfaceView) v[0]).onPause(); for (View x : v) ((ViewGroup) x.getParent()).removeView(x); });
        });
    }
}
