// Source: core/src/mindustry/game/Rules.java
package mindustry.game;

import mindustry.type.Planet;

/** Read-only fields of GameState.rules, provided by the current Rust Rules. */
public class Rules {
    public boolean infiniteResources, waves, waveTimer = true, waveSending = true,
        pvp, attackMode, editor, canGameOver = true, waitEnemies, fog, staticFog = true,
        lighting, instantBuild, coreCapture, disableUnitCap;
    public float waveSpacing = 7200f, initialWaveSpacing, buildSpeedMultiplier = 1f,
        buildCostMultiplier = 1f, unitDamageMultiplier = 1f, unitHealthMultiplier = 1f,
        blockDamageMultiplier = 1f, blockHealthMultiplier = 1f;
    public int winWave, unitCap, env = 233;
    public Team defaultTeam = Team.sharded, waveTeam = Team.crux;
    public Planet planet;
}
