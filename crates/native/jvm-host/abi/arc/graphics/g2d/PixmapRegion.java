// Source: Arc/arc-core/src/arc/graphics/g2d/PixmapRegion.java
package arc.graphics.g2d;

import arc.graphics.Color;
import arc.graphics.Pixmap;

public class PixmapRegion {
    public Pixmap pixmap;
    public int x, y, width, height;
    public PixmapRegion(Pixmap pixmap) { set(pixmap); }
    public PixmapRegion(Pixmap pixmap, int x, int y, int width, int height) {
        set(pixmap, x, y, width, height);
    }
    public PixmapRegion set(Pixmap pixmap) { return set(pixmap, 0, 0, pixmap.width, pixmap.height); }
    public PixmapRegion set(Pixmap pixmap, int x, int y, int width, int height) {
        this.pixmap = pixmap;
        this.x = x;
        this.y = y;
        this.width = width;
        this.height = height;
        return this;
    }
    public int get(int x, int y) { return pixmap.get(this.x + x, this.y + y); }
    public int get(int x, int y, Color color) {
        int value = get(x, y);
        color.rgba8888(value);
        return value;
    }
    public int getRaw(int x, int y) { return pixmap.getRaw(this.x + x, this.y + y); }
    public int getA(int x, int y) { return pixmap.getA(this.x + x, this.y + y); }
    public Pixmap crop() { return pixmap.crop(x, y, width, height); }
    public Pixmap crop(int x, int y, int width, int height) {
        return pixmap.crop(this.x + x, this.y + y, width, height);
    }
}
