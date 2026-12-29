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
    public Iterator<Entry<K, V>> iterator() {
        Iterator<Map.Entry<K, V>> source = entries.entrySet().iterator();
        return new Iterator<Entry<K, V>>() {
            private final Entry<K, V> current = new Entry<>();
            public boolean hasNext() { return source.hasNext(); }
            public Entry<K, V> next() {
                Map.Entry<K, V> entry = source.next();
                current.key = entry.getKey();
                current.value = entry.getValue();
                return current;
            }
        };
    }
}
