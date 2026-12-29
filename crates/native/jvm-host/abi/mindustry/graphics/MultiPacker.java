// Source: core/src/mindustry/graphics/MultiPacker.java
package mindustry.graphics;

import arc.graphics.Pixmap;
import arc.graphics.g2d.PixmapRegion;

public class MultiPacker {
    public boolean registerOutlined(String name) { return outlined(name, true); }
    public boolean isOutlined(String name) { return outlined(name, false); }
    public boolean has(String name) { return hasPacked(-1, name); }
    public boolean has(PageType page, String name) { return hasPacked(page.ordinal(), name); }
    public PixmapRegion get(String name) { return lookup(name, false); }
    public PixmapRegion getPacked(String name) { return lookup(name, true); }
    private PixmapRegion lookup(String name, boolean packed) {
        Pixmap result = read(name, packed);
        return result == null ? null : new PixmapRegion(result);
    }
    public void add(PageType page, String name, Pixmap pixmap) {
        add(page, name, new PixmapRegion(pixmap));
    }
    public void add(PageType page, String name, PixmapRegion region) {
        add(page, name, region, null, null);
    }
    public void add(PageType page, String name, PixmapRegion region, int[] splits, int[] pads) {
        Pixmap image = region.pixmap;
        pack(page.ordinal(), name, image.width, image.height, image.bytes(),
            region.x, region.y, region.width, region.height, splits, pads);
    }
    private static Pixmap fromBytes(int width, int height, byte[] data) {
        Pixmap image = new Pixmap(width, height);
        image.pixels.put(data);
        image.pixels.rewind();
        return image;
    }
    private static native boolean outlined(String name, boolean register);
    private static native boolean hasPacked(int page, String name);
    private static native Pixmap read(String name, boolean packed);
    private static native void pack(int page, String name, int width, int height, byte[] data,
        int x, int y, int w, int h, int[] splits, int[] pads);
    public static native Pixmap decode(byte[] encoded);
    public static native Pixmap outline(int width, int height, byte[] data, int color, int radius);
    public static native byte[] draw(int width, int height, byte[] data,
        int sourceWidth, int sourceHeight, byte[] source, int x, int y,
        int sx, int sy, int w, int h, boolean blend);

    public enum PageType {
        main(4096, 4096), environment(4096, 4096), ui(4096, 4096), rubble(4096, 2048);
        public static final PageType[] all = values();
        public int width, height;
        PageType(int width, int height) {
            this.width = width;
            this.height = height;
        }
    }
}
