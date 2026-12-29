// Source: Arc/arc-core/src/arc/struct/Seq.java
package arc.struct;

import arc.func.Cons;
import java.util.Arrays;
import java.util.Iterator;

/** Typed view of the Rust command registry returned by getCommandList(). */
public class Seq<T> implements Iterable<T> {
    public T[] items;
    public int size;
    public Seq(T[] values) { items = values; size = values.length; }
    public boolean isEmpty() { return size == 0; }
    public boolean any() { return size != 0; }
    public T first() { return get(0); }
    public T get(int index) { return items[index]; }
    public void each(Cons<? super T> action) {
        for (int i = 0; i < size; i++) action.get(items[i]);
    }
    public Iterator<T> iterator() { return Arrays.asList(items).iterator(); }
}
