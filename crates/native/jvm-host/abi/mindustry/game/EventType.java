// Source: core/src/mindustry/game/EventType.java
package mindustry.game;

import mindustry.gen.Player;
import mindustry.gen.Unit;
import mindustry.gen.Building;
import mindustry.graphics.MultiPacker;
import mindustry.world.Tile;

/** Marker event classes have no payload in the upstream binary API. */
public class EventType {
    public enum Trigger {
        shock, cannotUpgrade, fireCreate, openConsole, blastFreeze, impactPower,
        blastGenerator, shockwaveTowerUse, forceProjectorBreak, thoriumReactorOverheat,
        neoplasmReact, fireExtinguish, acceleratorUse, newGame, tutorialComplete, flameAmmo,
        resupplyTurret, turretCool, enablePixelation, exclusionDeath, suicideBomb, openWiki,
        teamCoreDamage, socketConfigChanged, update, beforeGameUpdate, afterGameUpdate,
        unitCommandChange, unitCommandPosition, unitCommandAttack, unitCommandBoost,
        importMod, draw, drawOver, preDraw, postDraw, uiDrawBegin, uiDrawEnd,
        universeDrawBegin, universeDraw, universeDrawEnd
    }

    public static class WinEvent {}
    public static class LoseEvent {}
    public static class ResizeEvent {}
    public static class MapMakeEvent {}
    public static class MapPublishEvent {}
    public static class SaveWriteEvent {}
    public static class SaveLoadEvent {
        public final boolean isMap;
        public SaveLoadEvent(boolean isMap) { this.isMap = isMap; }
    }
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
    public static class AtlasPackEvent {
        public final MultiPacker multiPacker;
        public AtlasPackEvent(MultiPacker multiPacker) { this.multiPacker = multiPacker; }
    }
    public static class ModContentLoadEvent {}
    public static class ClientLoadEvent {}
    public static class MusicRegisterEvent {}
    public static class FileTreeInitEvent {}
    public static class WorldLoadEvent {}
    public static class WorldLoadBeginEvent {}
    public static class WorldLoadEndEvent {}
    public static class GameOverEvent {
        public final Team winner;
        public GameOverEvent(Team winner) { this.winner = winner; }
    }
    public static class UnitCreateEvent {
        public final Unit unit, spawnerUnit;
        public final Building spawner;
        public UnitCreateEvent(Unit unit, Building spawner, Unit spawnerUnit) {
            this.unit = unit;
            this.spawner = spawner;
            this.spawnerUnit = spawnerUnit;
        }
    }
    public static class UnitDestroyEvent {
        public final Unit unit;
        public UnitDestroyEvent(Unit unit) { this.unit = unit; }
    }
    public static class UnitDrownEvent {
        public final Unit unit;
        public UnitDrownEvent(Unit unit) { this.unit = unit; }
    }
    public static class UnitUnloadEvent {
        public final Unit unit;
        public UnitUnloadEvent(Unit unit) { this.unit = unit; }
    }
    public static class UnitSpawnEvent {
        public final Unit unit;
        public UnitSpawnEvent(Unit unit) { this.unit = unit; }
    }
    public static class BlockBuildEndEvent {
        public final Tile tile;
        public final Unit unit;
        public final Team team;
        public final boolean breaking;
        public final Object config;
        public BlockBuildEndEvent(Tile tile, Unit unit, Team team, boolean breaking, Object config) {
            this.tile = tile;
            this.unit = unit;
            this.team = team;
            this.breaking = breaking;
            this.config = config;
        }
    }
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
    public static class PlayerChatEvent {
        public final Player player;
        public final String message;
        public PlayerChatEvent(Player player, String message) {
            this.player = player;
            this.message = message;
        }
    }
}
