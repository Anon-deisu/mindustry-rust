// Source: Arc/arc-core/src/arc/util/Disposable.java
package arc.util;

public interface Disposable {
    void dispose();
    default boolean isDisposed() { return false; }
}
