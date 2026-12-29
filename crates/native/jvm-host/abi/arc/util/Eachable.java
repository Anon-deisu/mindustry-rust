// Source: Arc/arc-core/src/arc/util/Eachable.java
package arc.util;

import arc.func.Cons;

@FunctionalInterface
public interface Eachable<T> { void each(Cons<? super T> action); }
