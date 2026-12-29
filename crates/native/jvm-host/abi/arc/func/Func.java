// Source: Arc/arc-core/src/arc/func/Func.java
package arc.func;

@FunctionalInterface
public interface Func<P, R> { R get(P value); }
