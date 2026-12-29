// Source: Arc/arc-core/src/arc/files/Fi.java
package arc.files;

import java.io.File;
import java.io.ByteArrayOutputStream;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;

/** File handles returned from Mod.getConfigFolder and Mod.getConfig. */
public class Fi {
    protected final File file;
    public Fi(File file) { this.file = file; }
    public Fi(String path) { this(new File(path)); }
    public File file() { return file; }
    public String name() { return file.getName(); }
    public String path() { return file.getPath().replace('\\', '/'); }
    public String absolutePath() { return file.getAbsolutePath().replace('\\', '/'); }
    public String toString() { return path(); }
    public Fi child(String name) { return new Fi(new File(file, name)); }
    public Fi parent() { return new Fi(file.getParentFile()); }
    public boolean exists() { return file.exists(); }
    public boolean isDirectory() { return file.isDirectory(); }
    public long length() { return file.length(); }
    public boolean mkdirs() { return file.mkdirs(); }
    public byte[] readBytes() {
        try (FileInputStream input = new FileInputStream(file)) {
            ByteArrayOutputStream output = new ByteArrayOutputStream();
            byte[] buffer = new byte[8192];
            int count;
            while ((count = input.read(buffer)) != -1) output.write(buffer, 0, count);
            return output.toByteArray();
        } catch (IOException e) { throw new RuntimeException(e); }
    }
    public String readString() { return new String(readBytes(), StandardCharsets.UTF_8); }
    public void writeString(String text) { writeString(text, false); }
    public void writeBytes(byte[] bytes) { writeBytes(bytes, false); }
    public void writeString(String text, boolean append) {
        writeBytes(text.getBytes(StandardCharsets.UTF_8), append);
    }
    public void writeBytes(byte[] bytes, boolean append) {
        File parent = file.getParentFile();
        if (parent != null) parent.mkdirs();
        try (FileOutputStream output = new FileOutputStream(file, append)) {
            output.write(bytes);
        } catch (IOException e) { throw new RuntimeException(e); }
    }
}
