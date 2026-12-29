// Source: Arc/arc-core/src/arc/struct/Seq.java
package arc.struct;

import arc.func.Cons;
import arc.func.Boolf;
import arc.func.Func;
import arc.util.Eachable;
import java.util.Arrays;
import java.util.Iterator;

/** Binary sequence shared by command metadata and declaration arrays. */
public class Seq<T> implements Iterable<T>, Eachable<T> {
    public T[] items;
    public int size;
    public boolean ordered;
    public Seq() { this(16); }
    public Seq(int capacity) { this(true, capacity); }
    public Seq(boolean ordered) { this(ordered, 16); }
    @SuppressWarnings("unchecked")
    public Seq(boolean ordered, int capacity) {
        this.ordered = ordered;
        items = (T[])new Object[capacity];
    }
    public Seq(T[] values) { ordered = true; items = values.clone(); size = values.length; }
    @SafeVarargs public static <T> Seq<T> with(T... values) { return new Seq<>(values); }
    public Seq<T> add(T value) {
        if (size == items.length) items = Arrays.copyOf(items, Math.max(8, (int)(size * 1.75f)));
        items[size++] = value;
        return this;
    }
    public Seq<T> add(T a, T b) { return add(a).add(b); }
    public Seq<T> add(T a, T b, T c) { return add(a, b).add(c); }
    public Seq<T> add(T a, T b, T c, T d) { return add(a, b, c).add(d); }
    public Seq<T> add(Seq<? extends T> seq) { return addAll(seq); }
    public Seq<T> add(T[] values) { return addAll(values); }
    @SafeVarargs public final Seq<T> addAll(T... values) { return addAll(values, 0, values.length); }
    public Seq<T> addAll(Seq<? extends T> seq) { return addAll(seq.items, 0, seq.size); }
    public Seq<T> addAll(Seq<? extends T> seq, int start, int count) {
        return addAll(seq.items, start, count);
    }
    public Seq<T> addAll(Iterable<? extends T> values) {
        for (T item : values) add(item);
        return this;
    }
    public Seq<T> addAll(T[] values, int from, int count) {
        int end = size + count;
        if (end > items.length) items = Arrays.copyOf(items, Math.max(8, (int)(end * 1.75f)));
        System.arraycopy(values, from, items, size, count);
        size = end;
        return this;
    }
    public Seq<T> clear() {
        Arrays.fill(items, 0, size, null);
        size = 0;
        return this;
    }
    public boolean isEmpty() { return size == 0; }
    public boolean any() { return size != 0; }
    public T first() { return get(0); }
    public T peek() { return get(size - 1); }
    public boolean contains(T value) { return contains(value, false); }
    public boolean contains(T value, boolean identity) { return indexOf(value, identity) >= 0; }
    public boolean contains(Boolf<T> test) { return indexOf(test) >= 0; }
    public int indexOf(T value) { return indexOf(value, false); }
    public int indexOf(T value, boolean identity) {
        for (int i = 0; i < size; i++)
            if (identity || value == null ? items[i] == value : value.equals(items[i])) return i;
        return -1;
    }
    public int indexOf(Boolf<T> test) {
        for (int i = 0; i < size; i++) if (test.get(items[i])) return i;
        return -1;
    }
    public T find(Boolf<T> test) {
        int i = indexOf(test);
        return i == -1 ? null : items[i];
    }
    public int count(Boolf<T> test) {
        int result = 0;
        for (int i = 0; i < size; i++) if (test.get(items[i])) result++;
        return result;
    }
    public T get(int index) {
        if (index >= size) throw new IndexOutOfBoundsException(index + " >= " + size);
        return items[index];
    }
    public void set(int index, T value) {
        if (index >= size) throw new IndexOutOfBoundsException(index + " >= " + size);
        items[index] = value;
    }
    public void set(Seq<? extends T> values) {
        if (this != values) { clear(); addAll(values); }
    }
    public void set(T[] values) { clear(); addAll(values); }
    public void insert(int index, T value) {
        if (index > size) throw new IndexOutOfBoundsException(index + " > " + size);
        if (size == items.length) items = Arrays.copyOf(items, Math.max(8, (int)(size * 1.75f)));
        if (ordered) System.arraycopy(items, index, items, index + 1, size - index);
        else items[size] = items[index];
        items[index] = value;
        size++;
    }
    public void swap(int first, int second) {
        T tmp = get(first);
        items[first] = get(second);
        items[second] = tmp;
    }
    public boolean remove(T value) { return remove(value, false); }
    public boolean remove(T value, boolean identity) {
        int index = indexOf(value, identity);
        if (index < 0) return false;
        remove(index);
        return true;
    }
    public boolean remove(Boolf<T> test) {
        int index = indexOf(test);
        if (index < 0) return false;
        remove(index);
        return true;
    }
    public T remove(int index) {
        T value = get(index);
        size--;
        if (ordered) System.arraycopy(items, index + 1, items, index, size - index);
        else items[index] = items[size];
        items[size] = null;
        return value;
    }
    public T pop() { return remove(size - 1); }
    public void each(Cons<? super T> action) {
        for (int i = 0; i < size; i++) action.get(items[i]);
    }
    @SuppressWarnings("unchecked")
    public <E extends T> void each(Boolf<? super T> test, Cons<E> action) {
        for (int i = 0; i < size; i++) if (test.get(items[i])) action.get((E)items[i]);
    }
    public Seq<T> select(Boolf<T> test) {
        Seq<T> selected = new Seq<>();
        for (int i = 0; i < size; i++) if (test.get(items[i])) selected.add(items[i]);
        return selected;
    }
    public <R> Seq<R> map(Func<T, R> func) {
        Seq<R> mapped = new Seq<>(size);
        for (int i = 0; i < size; i++) mapped.add(func.get(items[i]));
        return mapped;
    }
    public T[] toArray() { return Arrays.copyOf(items, size); }
    @SuppressWarnings("unchecked")
    public <V> V[] toArray(Class<?> type) {
        V[] result = (V[])java.lang.reflect.Array.newInstance(type, size);
        System.arraycopy(items, 0, result, 0, size);
        return result;
    }
    public Iterator<T> iterator() {
        return new Iterator<T>() {
            int index;
            public boolean hasNext() { return index < size; }
            public T next() {
                if (!hasNext()) throw new java.util.NoSuchElementException(String.valueOf(index));
                return items[index++];
            }
            public void remove() { Seq.this.remove(--index); }
        };
    }
}
