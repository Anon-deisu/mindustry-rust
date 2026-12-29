// Source: core/src/mindustry/core/NetClient.java
package mindustry.core;

import arc.func.Cons;
import arc.struct.Seq;
import java.util.HashMap;
import java.util.Objects;
import mindustry.rust.PacketHandlers;

public class NetClient {
    private final HashMap<String, Seq<Cons<String>>> handlers = new HashMap<>();

    public Seq<Cons<String>> getPacketHandlers(String type) {
        Objects.requireNonNull(type);
        Seq<Cons<String>> list = handlers.get(type);
        if (list == null) {
            list = new PacketHandlers<>(false, false, type);
            handlers.put(type, list);
        }
        return list;
    }

    public void addPacketHandler(String type, Cons<String> handler) {
        getPacketHandlers(type).add(handler);
    }

    private final HashMap<String, Seq<Cons<byte[]>>> binaryHandlers = new HashMap<>();

    public Seq<Cons<byte[]>> getBinaryPacketHandlers(String type) {
        Objects.requireNonNull(type);
        Seq<Cons<byte[]>> list = binaryHandlers.get(type);
        if (list == null) {
            list = new PacketHandlers<>(false, true, type);
            binaryHandlers.put(type, list);
        }
        return list;
    }

    public void addBinaryPacketHandler(String type, Cons<byte[]> handler) {
        getBinaryPacketHandlers(type).add(handler);
    }
}
