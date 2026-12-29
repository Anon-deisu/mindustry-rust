// Source: Arc/arc-core/src/arc/struct/Seq.java
// Source: core/src/mindustry/core/NetClient.java (getPacketHandlers)
// Source: core/src/mindustry/core/NetServer.java (getPacketHandlers)
package mindustry.rust;

import arc.struct.Seq;

/** The public Seq is kept live while Rust owns the cross-language order. */
public final class PacketHandlers<T> extends Seq<T> {
    private final boolean server, binary;
    private final String type;

    public PacketHandlers(boolean server, boolean binary, String type) {
        this.server = server;
        this.binary = binary;
        this.type = type;
    }

    private void changed() {
        Bridge.packetChanged(server, binary, type, this);
    }

    @Override public Seq<T> add(T handler) {
        super.add(handler);
        changed();
        return this;
    }

    @Override public Seq<T> addAll(T[] values, int from, int count) {
        super.addAll(values, from, count);
        changed();
        return this;
    }

    @Override public void set(int index, T handler) {
        super.set(index, handler);
        changed();
    }

    @Override public void insert(int index, T handler) {
        super.insert(index, handler);
        changed();
    }

    @Override public void swap(int first, int second) {
        super.swap(first, second);
        changed();
    }

    @Override public T remove(int index) {
        T old = super.remove(index);
        changed();
        return old;
    }

    @Override public Seq<T> clear() {
        super.clear();
        changed();
        return this;
    }

    // Unload already removed the callback from Rust; no mod scope is active.
    void removeUnloaded(int index) { super.remove(index); }
}
