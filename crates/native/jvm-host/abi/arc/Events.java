// Source: Arc/arc-core/src/arc/Events.java
package arc;

import arc.func.Cons;
import mindustry.game.EventType.Trigger;
import mindustry.rust.Bridge;

public class Events {
    public static <T> void on(Class<T> type, Cons<T> listener) {
        Bridge.subscribe(type, type.getName(), listener);
    }
    public static void run(Object type, Runnable listener) {
        Cons<Object> wrapper = ignored -> listener.run();
        String name = type instanceof Trigger ? ((Trigger)type).name()
            : type instanceof Class ? ((Class<?>)type).getName() : null;
        Bridge.subscribe(type, name, wrapper);
    }
    public static <T> boolean remove(Class<T> type, Cons<T> listener) {
        return Bridge.unsubscribe(type, listener);
    }
    public static <T extends Enum<T>> void fire(Enum<T> type) { Bridge.fire(type, type); }
    public static <T> void fire(T event) { Bridge.fire(event.getClass(), event); }
    public static <T> void fire(Class<?> type, T event) { Bridge.fire(type, event); }
    public static void clear() { Bridge.clearEvents(); }
}
