// Source: core/src/mindustry/game/EventType.java
package mindustry.game;

import mindustry.gen.Player;

/** Marker event classes have no payload in the upstream binary API. */
public class EventType {
    public static class SaveWriteEvent {}
    public static class ClientCreateEvent {}
    public static class ServerLoadEvent {}
    public static class DisposeEvent {}
    public static class PlayEvent {}
    public static class ResetEvent {}
    public static class HostEvent {}
    public static class WaveEvent {}
    public static class TurnEvent {}
    public static class LineConfirmEvent {}
    public static class BlockInfoEvent {}
    public static class ContentInitEvent {}
    public static class ModContentLoadEvent {}
    public static class ClientLoadEvent {}
    public static class MusicRegisterEvent {}
    public static class FileTreeInitEvent {}
    public static class WorldLoadEvent {}
    public static class WorldLoadBeginEvent {}
    public static class WorldLoadEndEvent {}
    public static class PlayerConnectionConfirmed {
        public final Player player;
        public PlayerConnectionConfirmed(Player player) { this.player = player; }
    }
    public static class PlayerJoin {
        public final Player player;
        public PlayerJoin(Player player) { this.player = player; }
    }
    public static class PlayerConnect {
        public final Player player;
        public PlayerConnect(Player player) { this.player = player; }
    }
    public static class PlayerLeave {
        public final Player player;
        public PlayerLeave(Player player) { this.player = player; }
    }
}
