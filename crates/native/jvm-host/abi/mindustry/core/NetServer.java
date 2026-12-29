// Source: core/src/mindustry/core/NetServer.java
package mindustry.core;

import arc.func.Cons2;
import arc.struct.Seq;
import arc.util.CommandHandler;
import mindustry.gen.Player;
import java.util.HashMap;
import java.util.Objects;
import mindustry.rust.PacketHandlers;

public class NetServer {
    public CommandHandler clientCommands;
    public NetServer(CommandHandler handler) { clientCommands = handler; }

    private final HashMap<String, Seq<Cons2<Player, String>>> handlers = new HashMap<>();

    public Seq<Cons2<Player, String>> getPacketHandlers(String type) {
        Objects.requireNonNull(type);
        Seq<Cons2<Player, String>> list = handlers.get(type);
        if (list == null) {
            list = new PacketHandlers<>(true, false, type);
            handlers.put(type, list);
        }
        return list;
    }

    public void addPacketHandler(String type, Cons2<Player, String> handler) {
        getPacketHandlers(type).add(handler);
    }

    private final HashMap<String, Seq<Cons2<Player, byte[]>>> binaryHandlers = new HashMap<>();

    public Seq<Cons2<Player, byte[]>> getBinaryPacketHandlers(String type) {
        Objects.requireNonNull(type);
        Seq<Cons2<Player, byte[]>> list = binaryHandlers.get(type);
        if (list == null) {
            list = new PacketHandlers<>(true, true, type);
            binaryHandlers.put(type, list);
        }
        return list;
    }

    public void addBinaryPacketHandler(String type, Cons2<Player, byte[]> handler) {
        getBinaryPacketHandlers(type).add(handler);
    }
}
