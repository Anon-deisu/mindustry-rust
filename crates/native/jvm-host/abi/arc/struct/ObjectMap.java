// Source: Arc/arc-core/src/arc/struct/ObjectMap.java
package arc.struct;

import arc.func.Cons2;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.Map;

/** Content name index. Native ObjectMap supplies the backing-slot order. */
public class ObjectMap<K, V> implements Iterable<ObjectMap.Entry<K, V>> {
    public int size;
    private final LinkedHashMap<K, V> entries = new LinkedHashMap<>();
    public static class Entry<K, V> {
        public K key;
        public V value;
        @Override public String toString() { return key + "=" + value; }
    }
    public V get(K key) { return entries.get(key); }
    public V get(K key, V defaultValue) { return entries.getOrDefault(key, defaultValue); }
    public boolean containsKey(K key) { return entries.containsKey(key); }
    public boolean isEmpty() { return size == 0; }
    public boolean notEmpty() { return size != 0; }
    public V put(K key, V value) {
        V old = entries.put(key, value);
        size = entries.size();
        return old;
    }
    public V remove(K key) {
        V old = entries.remove(key);
        size = entries.size();
        return old;
    }
    public void clear() { entries.clear(); size = 0; }
    public void each(Cons2<K, V> action) { entries.forEach(action::get); }
    @Override public Entries<K, V> iterator() { return entries(); }
    public Entries<K, V> entries() { return new Entries<>(this); }
    public Keys<K> keys() { return new Keys<>(this); }
    public Values<V> values() { return new Values<>(this); }

    static abstract class MapIterator<K, V, T> implements Iterator<T>, Iterable<T> {
        private final ObjectMap<K, V> map;
        private Iterator<Map.Entry<K, V>> iterator;
        public boolean hasNext;
        public MapIterator(ObjectMap<K, V> map) { this.map = map; reset(); }
        public void reset() {
            iterator = map.entries.entrySet().iterator();
            hasNext = iterator.hasNext();
        }
        protected Map.Entry<K, V> advance() {
            Map.Entry<K, V> value = iterator.next();
            hasNext = iterator.hasNext();
            return value;
        }
        public boolean hasNext() { return hasNext; }
        public void remove() { iterator.remove(); map.size--; }
    }
    public static class Entries<K, V> extends MapIterator<K, V, Entry<K, V>> {
        private final Entry<K, V> current = new Entry<>();
        public Entries(ObjectMap<K, V> map) { super(map); }
        public Entry<K, V> next() {
            Map.Entry<K, V> entry = advance();
            current.key = entry.getKey();
            current.value = entry.getValue();
            return current;
        }
        public Entries<K, V> iterator() { return this; }
    }
    public static class Keys<K> extends MapIterator<K, Object, K> {
        @SuppressWarnings("unchecked")
        public Keys(ObjectMap<K, ?> map) { super((ObjectMap<K, Object>)map); }
        public K next() { return advance().getKey(); }
        public Keys<K> iterator() { return this; }
        public Seq<K> toSeq() { return toSeq(new Seq<>()); }
        public Seq<K> toSeq(Seq<K> seq) { while (hasNext) seq.add(next()); return seq; }
    }
    public static class Values<V> extends MapIterator<Object, V, V> {
        @SuppressWarnings("unchecked")
        public Values(ObjectMap<?, V> map) { super((ObjectMap<Object, V>)map); }
        public V next() { return advance().getValue(); }
        public Values<V> iterator() { return this; }
        public Seq<V> toSeq() { return toSeq(new Seq<>()); }
        public Seq<V> toSeq(Seq<V> seq) { while (hasNext) seq.add(next()); return seq; }
    }
}
