// Source: Arc/arc-core/src/arc/graphics/Color.java
package arc.graphics;

/** Binary-facing color value. The bridge transmits all four floats without quantizing. */
public class Color {
    public float r, g, b, a;
    public static final Color white = new Color(0xffffffff), black = new Color(0x000000ff);
    public static final Color lightGray = new Color(0xbfbfbfff), gray = new Color(0x7f7f7fff);
    public static final Color darkGray = new Color(0x3f3f3fff), clear = new Color(0);
    public static final Color blue = new Color(0x0000ffff), navy = new Color(0f, 0f, 0.5f);
    public static final Color royal = new Color(0x4169e1ff), slate = new Color(0x708090ff);
    public static final Color sky = new Color(0x87ceebff), cyan = new Color(0x00ffffff);
    public static final Color teal = new Color(0f, 0.5f, 0.5f), green = new Color(0x00ff00ff);
    public static final Color acid = new Color(0x7fff00ff), lime = new Color(0x32cd32ff);
    public static final Color forest = new Color(0x228b22ff), olive = new Color(0x6b8e23ff);
    public static final Color yellow = new Color(0xffff00ff), gold = new Color(0xffd700ff);
    public static final Color goldenrod = new Color(0xdaa520ff), orange = new Color(0xffa500ff);
    public static final Color brown = new Color(0x8b4513ff), tan = new Color(0xd2b48cff);
    public static final Color brick = new Color(0xb22222ff), red = new Color(0xff0000ff);
    public static final Color scarlet = new Color(0xff341cff), crimson = new Color(0xdc143cff);
    public static final Color coral = new Color(0xff7f50ff), salmon = new Color(0xfa8072ff);
    public static final Color pink = new Color(0xff69b4ff), magenta = new Color(0xff00ffff);
    public static final Color purple = new Color(0xa020f0ff), violet = new Color(0xee82eeff);
    public static final Color maroon = new Color(0xb03060ff);

    public Color() {}
    public Color(int rgba) { rgba8888(rgba); }
    public Color(Color color) { set(color); }
    public Color(float r, float g, float b) { this(r, g, b, 1f); }
    public Color(float r, float g, float b, float a) { set(r, g, b, a); }

    public static Color rgb(int r, int g, int b) { return new Color(r / 255f, g / 255f, b / 255f); }
    public static Color valueOf(String hex) { return valueOf(new Color(), hex); }
    public static Color valueOf(Color out, String hex) {
        int i = hex.startsWith("#") ? 1 : 0;
        return out.set(channel(hex, i), channel(hex, i + 2), channel(hex, i + 4),
            hex.length() - i == 8 ? channel(hex, i + 6) : 1f);
    }
    private static float channel(String text, int i) {
        return (Character.digit(text.charAt(i), 16) * 16 + Character.digit(text.charAt(i + 1), 16)) / 255f;
    }
    public Color cpy() { return new Color(this); }
    public Color set(Color color) {
        r = color.r; g = color.g; b = color.b; a = color.a;
        return this;
    }
    public Color set(float r, float g, float b, float a) {
        this.r = r; this.g = g; this.b = b; this.a = a;
        return clamp();
    }
    public Color clamp() {
        r = Math.max(0f, Math.min(r, 1f));
        g = Math.max(0f, Math.min(g, 1f));
        b = Math.max(0f, Math.min(b, 1f));
        a = Math.max(0f, Math.min(a, 1f));
        return this;
    }
    public Color a(float alpha) { a = alpha; return this; }
    public Color mul(float value) { return set(r * value, g * value, b * value, a); }
    public Color mul(Color color) { return set(r * color.r, g * color.g, b * color.b, a * color.a); }
    public Color lerp(Color other, float t) {
        return set(r + (other.r - r) * t, g + (other.g - g) * t, b + (other.b - b) * t, a + (other.a - a) * t);
    }
    public Color rgba8888(int value) {
        return set((value >>> 24) / 255f, (value >>> 16 & 255) / 255f, (value >>> 8 & 255) / 255f, (value & 255) / 255f);
    }
    public int rgba8888() { return (int)(r * 255) << 24 | (int)(g * 255) << 16 | (int)(b * 255) << 8 | (int)(a * 255); }
    public int rgba() { return rgba8888(); }
    @Override public String toString() { return String.format("%08x", rgba()); }
}
