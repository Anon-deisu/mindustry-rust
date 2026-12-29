// Source: core/src/mindustry/ctype/Content.java
package mindustry.ctype;

public abstract class Content implements Comparable<Content> {
    public short id;
    public boolean removed;
    public abstract ContentType getContentType();

    @Override public int compareTo(Content other) {
        return Short.compare(id, other.id);
    }
    @Override public String toString() { return getContentType().name() + "#" + id; }
}
