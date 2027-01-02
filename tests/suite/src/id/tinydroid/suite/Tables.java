package id.tinydroid.suite;

import id.tinydroid.suite.neighbour.Neighbour;
import java.lang.reflect.*;
import java.util.*;

/** Methods and fields get their records when somebody asks for them the first time (core/src/class.rs): what comes out must not depend on who asks when. */
public class Tables {
    static void eq(Object a, Object b) { Suite.eq(a, b); }

    public static class Base {
        int own() { return 1; }
        protected int shared() { return 10; }
        public int both() { return own() * 100 + shared(); }
        public final int inherited(int x) { return x + 1; }
    }
    /** In the same package again */
    static class Child extends Base { int own() { return 3; } }
    static class Grandchild extends Child { protected int shared() { return 30; } long wide(long a, int b, double c) { return a * b + (long) c; } }

    static class Slow { int work(int x) { return x * 3 + 1; } int quiet() { return 5; } int loop(int n) { int s = 0; for (int i = 0; i < n; i++) s = s * 31 + work(i); return s; } int ask() { return quiet(); } }
    /** Is loaded long after the code of the one above was translated */
    static class Arrives extends Slow { @Override int work(int x) { return x ^ 5; } @Override int quiet() { return 6; } }

    /** Fields of all sizes, so that there are holes, and somebody who fills them */
    static class Content { byte a = 1; long b = 2; Object c = "three"; short d = 4; }
    static class Full extends Content { boolean e = true; double f = 6.5; char g = 'g'; String h = "h"; int i = 9; byte j = 10; float k = 11.5f; static long L = 1L << 40; static byte M = 13; static String N = "n"; static final double O = 15.25; static int P = 16; short c = 17; }

    interface Fixed { int ONE = 1; String TWO = "two"; long THREE = 3; }
    static class Owns implements Fixed { static final int FOUR = 4; static String FIVE = "five"; }
    interface Many { int a(int x); String b(String s, long l); void c() throws java.io.IOException; default int d() { return a(20) + 1; } }

    static int naive(int n) { int s = 0; for (int i = 0; i < n; i++) s = s * 31 + (i * 3 + 1); return s; }
    static int xor(int n) { int s = 0; for (int i = 0; i < n; i++) s = s * 31 + (i ^ 5); return s; }
    static Object read(Object o, Class<?> c, String n) throws Exception { Field f = c.getDeclaredField(n); f.setAccessible(true); return f.get(o); }
    static String names(Member[] l) { TreeSet<String> s = new TreeSet<>(); for (Member m : l) if (!m.isSynthetic()) s.add(m.getName()); return s.toString(); }

    interface Derived extends Fixed {}
    static class Parent implements Derived {}
    static class Leaf extends Parent {}

    static void all(Suite s) {
        s.test("interface table before method lookup", () -> {
            Object[] direct = (Object[]) read(Derived.class, Class.class, "ifTable");
            eq(direct.length, 2); eq(direct[0], Fixed.class);
            Object[] inherited = (Object[]) read(Leaf.class, Class.class, "ifTable");
            eq(inherited.length, 4); eq(inherited[0], Fixed.class); eq(inherited[2], Derived.class);
            eq(read(Leaf.class, Class.class, "ifTable") == inherited, true);
            eq(Leaf.class.getInterfaces().length, 0);
        });
        s.test("who overrides whom", () -> {
            eq(new Base().both(), 110); eq(new Neighbour().both(), 120); eq(new Neighbour().own(), 2); eq(new Child().both(), 310); eq(new Grandchild().both(), 330); eq(((Base) new Grandchild()).own(), 3);
            Method m = Base.class.getDeclaredMethod("own"); eq(m.invoke(new Neighbour()), 1); eq(m.invoke(new Grandchild()), 3);
        });
        s.test("a class comes late", () -> {
            Slow a = new Slow(); int want = naive(1000); for (int i = 0; i < 300; i++) eq(a.loop(1000), want);
            Slow b = (Slow) Class.forName("id.tinydroid.suite.Tables$Arrives").getDeclaredConstructor().newInstance();
            for (int i = 0; i < 50; i++) { eq(b.loop(1000), xor(1000)); eq(a.loop(1000), want); }
            // nobody had asked for this one before
            eq(b.ask(), 6); eq(a.ask(), 5);
        });
        s.test("only its own methods", () -> {
            // the file has a number for `inherited` of this class, too, because it is called like that here
            Grandchild c = new Grandchild(); eq(c.inherited(4), 5); eq(c.wide(1L << 33, 3, 7.9), (3L << 33) + 7);
            eq(names(Grandchild.class.getDeclaredMethods()), "[shared, wide]"); eq(names(Base.class.getDeclaredMethods()), "[both, inherited, own, shared]");
            try { Grandchild.class.getDeclaredMethod("inherited", int.class); eq(1, 2); } catch (NoSuchMethodException e) { }
            eq(Grandchild.class.getMethod("inherited", int.class).getDeclaringClass(), Base.class); eq(Modifier.toString(Base.class.getDeclaredMethod("inherited", int.class).getModifiers()), "public final");
        });
        s.test("fields of all sizes", () -> {
            Full p = new Full(); p.k = 1.25f; p.j = -3; ((Content) p).c = "other"; p.a = 100;
            eq(p.a + " " + p.b + " " + ((Content) p).c + " " + p.d + " " + p.e + " " + p.f + " " + p.g + " " + p.h + " " + p.i + " " + p.j + " " + p.k + " " + p.c, "100 2 other 4 true 6.5 g h 9 -3 1.25 17");
            eq(read(p, Content.class, "c"), "other"); eq(read(p, Full.class, "c"), (short) 17); eq(read(p, Full.class, "f"), 6.5); eq(read(p, Content.class, "d"), (short) 4); eq(read(p, Full.class, "j"), (byte) -3);
            eq(read(null, Full.class, "L"), 1L << 40); eq(read(null, Full.class, "M"), (byte) 13); eq(read(null, Full.class, "N"), "n"); eq(read(null, Full.class, "O"), 15.25); Full.P++; eq(read(null, Full.class, "P"), 17);
            eq(names(Full.class.getDeclaredFields()), "[L, M, N, O, P, c, e, f, g, h, i, j, k]"); eq(Modifier.toString(Full.class.getDeclaredField("O").getModifiers()), "static final");
            // no two of them lie in the same place
            for (Class<?> c : new Class<?>[] { Content.class, Full.class }) for (Field f : c.getDeclaredFields()) if (!Modifier.isStatic(f.getModifiers()) && f.getType() == byte.class) { f.setAccessible(true); Object[] was = every(p); f.setByte(p, (byte) 77); Object[] is = every(p); int n = 0; for (int i = 0; i < is.length; i++) if (!is[i].equals(was[i])) n++; eq(n, 1); }
        });
        s.test("constants from above", () -> {
            eq(Owns.class.getField("TWO").get(null), "two"); eq(Owns.class.getField("THREE").getLong(null), 3L); eq(read(null, Owns.class, "FOUR"), 4); eq(read(null, Owns.class, "FIVE"), "five"); eq(Owns.class.getFields().length, 3);
        });
        s.test("a proxy knows its methods", () -> {
            StringBuilder log = new StringBuilder();
            Many b = (Many) Proxy.newProxyInstance(Tables.class.getClassLoader(), new Class<?>[] { Many.class }, (o, m, a) -> { log.append(m.getName()).append(a == null ? 0 : a.length); switch (m.getName()) { case "a": return (Integer) a[0] * 2; case "b": return a[0] + "" + a[1]; case "c": throw new java.io.IOException("from c"); case "d": return 7; default: return null; } });
            eq(b.a(4), 8); eq(b.b("x", 5L), "x5"); eq(b.d(), 7); try { b.c(); eq(1, 2); } catch (java.io.IOException e) { eq(e.getMessage(), "from c"); } eq(log.toString(), "a1b2d0c0");
        });
    }
    static Object[] every(Full p) { return new Object[] { p.a, p.b, ((Content) p).c, p.d, p.e, p.f, p.g, p.h, p.i, p.j, p.k, p.c }; }
}
