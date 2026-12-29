// Source: core/src/mindustry/core/GameState.java
package mindustry.core;

import mindustry.game.Rules;
import mindustry.maps.Map;
import mindustry.type.Planet;

/** Rust refreshes these fields on entry to a mod or plugin callback. */
public class GameState {
    public int wave = 1, serverTps = -1, enemies;
    public float wavetime;
    public double tick;
    public long updateId;
    public boolean gameOver, afterGameOver, won;
    public Map map = new Map();
    public Rules rules = new Rules();
    private boolean campaign, hasSpawns;
    private Planet planet;
    private State state = State.menu;
    public enum State { paused, playing, menu }

    public boolean hasSpawns() { return hasSpawns; }
    public boolean isCampaign() { return campaign; }
    public boolean hasSector() { return campaign; }
    public Planet getPlanet() { return planet; }
    public boolean isEditor() { return rules.editor; }
    public boolean isPaused() { return state == State.paused; }
    public boolean isPlaying() { return state == State.playing; }
    public boolean isGame() { return state != State.menu; }
    public boolean isMenu() { return state == State.menu; }
    public boolean is(State value) { return state == value; }
    public State getState() { return state; }
}
