// Source: core/src/mindustry/entities/comp/{UnitComp,HealthComp,ShieldComp}.java
package mindustry.gen;

import mindustry.game.Team;
import mindustry.type.UnitType;

/** Object identity follows the native allocation, independent of the mutable network id. */
public abstract class Unit {
    public int id;
    public UnitType type;
    public Team team;
    public float x, y, rotation, elevation, hitSize, health, maxHealth, shield, armor, ammo;
    public boolean dead, spawnedByCore, isShooting;
    private boolean added;
    public abstract int classId();
    public int id() { return id; }
    public UnitType type() { return type; }
    public Team team() { return team; }
    public float x() { return x; }
    public float y() { return y; }
    public float getX() { return x; }
    public float getY() { return y; }
    public float rotation() { return rotation; }
    public float elevation() { return elevation; }
    public float hitSize() { return hitSize; }
    public float health() { return health; }
    public float maxHealth() { return maxHealth; }
    public float healthf() { return health / maxHealth; }
    public float shield() { return shield; }
    public float armor() { return armor; }
    public float ammo() { return ammo; }
    public boolean dead() { return dead; }
    public boolean spawnedByCore() { return spawnedByCore; }
    public boolean isShooting() { return isShooting; }
    public boolean isAdded() { return added; }
    public boolean isValid() { return added && !dead; }
}
