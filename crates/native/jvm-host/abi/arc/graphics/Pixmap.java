// Source: Arc/arc-core/src/arc/graphics/Pixmap.java
package arc.graphics;

import arc.files.Fi;
import arc.graphics.g2d.PixmapRegion;
import arc.util.Disposable;
import java.nio.ByteBuffer;
import java.util.Arrays;
import mindustry.graphics.MultiPacker;

/** Java keeps ownership of its writable RGBA buffer. Image operations and
 * atlas insertion cross JNI by value; no Rust page pointer escapes. */
public class Pixmap implements Disposable {
    public int width, height;
    public ByteBuffer pixels;
    private boolean owned;

    public Pixmap(int width, int height) {
        this(ByteBuffer.allocateDirect(Math.multiplyExact(Math.multiplyExact(width, height), 4)), width, height);
        owned = true;
    }
    public Pixmap(ByteBuffer buffer, int width, int height) {
        if (!buffer.isDirect()) throw new IllegalArgumentException("Pixmaps may only use direct/native ByteBuffers!");
        this.width = width;
        this.height = height;
        pixels = buffer;
        pixels.clear();
    }
    public Pixmap(byte[] encoded) {
        Pixmap decoded = MultiPacker.decode(encoded);
        width = decoded.width;
        height = decoded.height;
        pixels = decoded.pixels;
        owned = true;
    }
    public Pixmap(byte[] encoded, int offset, int length) {
        this(Arrays.copyOfRange(encoded, offset, offset + length));
    }
    public Pixmap(Fi file) { this(file.readBytes()); }
    public Pixmap(String path) { this(new Fi(path)); }
    public int getWidth() { return width; }
    public int getHeight() { return height; }
    public int getGLFormat() { return 0x1908; }
    public int getGLInternalFormat() { return 0x1908; }
    public int getGLType() { return 0x1401; }
    public boolean in(int x, int y) { return 0 <= x && x < width && 0 <= y && y < height; }
    public int getRaw(int x, int y) { return pixels.getInt((x + y * width) * 4); }
    public int get(int x, int y) { return in(x, y) ? getRaw(x, y) : 0; }
    public int getClamp(int x, int y) {
        return getRaw(Math.max(0, Math.min(x, width - 1)), Math.max(0, Math.min(y, height - 1)));
    }
    public int getA(int x, int y) { return pixels.get((x + y * width) * 4 + 3) & 255; }
    public boolean empty(int x, int y) { return getA(x, y) == 0; }
    public static boolean empty(int color) { return (color & 255) == 0; }
    public void setRaw(int x, int y, int color) { pixels.putInt((x + y * width) * 4, color); }
    public void set(int x, int y, int color) { if (in(x, y)) setRaw(x, y, color); }
    public void set(int x, int y, Color color) { set(x, y, color.rgba()); }
    public void fill(int color) {
        for (int i = 0; i < width * height * 4; i += 4) pixels.putInt(i, color);
    }
    public void fill(Color color) { fill(color.rgba()); }
    public Pixmap copy() {
        Pixmap copy = new Pixmap(width, height);
        ByteBuffer input = getPixels().duplicate();
        input.clear();
        copy.pixels.put(input);
        copy.pixels.rewind();
        return copy;
    }
    public Pixmap crop(int x, int y, int width, int height) {
        Pixmap copy = new Pixmap(width, height);
        copy.draw(this, 0, 0, x, y, width, height);
        return copy;
    }
    public Pixmap outline(Color color, int radius) { return outline(color.rgba(), radius); }
    public Pixmap outline(int color, int radius) {
        return MultiPacker.outline(width, height, bytes(), color, radius);
    }
    public void draw(Pixmap source) { draw(source, 0, 0); }
    public void draw(Pixmap source, boolean blend) { draw(source, 0, 0, blend); }
    public void draw(Pixmap source, int x, int y) { draw(source, x, y, false); }
    public void draw(Pixmap source, int x, int y, boolean blend) {
        drawPart(source, x, y, 0, 0, source.width, source.height, blend);
    }
    public void draw(Pixmap source, int x, int y, int sx, int sy, int w, int h) {
        drawPart(source, x, y, sx, sy, w, h, false);
    }
    public void draw(PixmapRegion region) { draw(region, 0, 0); }
    public void draw(PixmapRegion region, boolean blend) {
        drawPart(region.pixmap, 0, 0, region.x, region.y, region.width, region.height, blend);
    }
    public void draw(PixmapRegion region, int x, int y) {
        draw(region.pixmap, x, y, region.x, region.y, region.width, region.height);
    }
    public void draw(PixmapRegion region, int x, int y, int sx, int sy, int w, int h) {
        draw(region.pixmap, x, y, region.x + sx, region.y + sy, w, h);
    }
    private void drawPart(Pixmap source, int x, int y, int sx, int sy, int w, int h, boolean blend) {
        byte[] result = MultiPacker.draw(width, height, bytes(), source.width, source.height, source.bytes(),
            x, y, sx, sy, w, h, blend);
        ByteBuffer output = pixels.duplicate();
        output.clear();
        output.put(result);
    }
    public ByteBuffer getPixels() {
        if (isDisposed()) throw new IllegalStateException("Pixmap already disposed");
        return pixels;
    }
    public byte[] bytes() {
        byte[] data = new byte[Math.multiplyExact(Math.multiplyExact(width, height), 4)];
        ByteBuffer input = getPixels().duplicate();
        input.clear();
        input.get(data);
        return data;
    }
    public void dispose() { if (owned) pixels = null; }
    public boolean isDisposed() { return pixels == null; }
}
