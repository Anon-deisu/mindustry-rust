// Source: Arc/arc-core/src/arc/Events.java
package arc;

import arc.func.Cons;
import mindustry.rust.Bridge;

public class Events {
    public static <T> void on(Class<T> type, Cons<T> listener) {
        Bridge.subscribe(type, listener);
    }
    public static <T> boolean remove(Class<T> type, Cons<T> listener) {
        return Bridge.unsubscribe(type, listener);
    }
}
