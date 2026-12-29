// Source: Arc/arc-core/src/arc/math/geom/Point2.java
package arc.math.geom;

public class Point2 {
    public int x, y;
    public Point2() {}
    public Point2(int x, int y) { this.x = x; this.y = y; }
    public static int pack(int x, int y) { return (x << 16) | (y & 65535); }
    public static short x(int position) { return (short)(position >>> 16); }
    public static short y(int position) { return (short)position; }
    public static Point2 unpack(int position) { return new Point2(x(position), y(position)); }
    public int pack() { return pack(x, y); }
}
