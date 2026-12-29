// Source: core/src/mindustry/type/unit/MissileUnitType.java
package mindustry.type.unit;

import arc.graphics.Color;
import mindustry.type.UnitType;
import mindustry.gen.TimedKillUnit;

public class MissileUnitType extends UnitType {
    private MissileUnitType(String name, short id) { super(name, id); }
    public MissileUnitType(String name) {
        super(name, "MissileUnitType");
        playerControllable = logicControllable = createWreck = createScorch = false;
        isEnemy = useUnitCap = drawCell = allowedInPayloads = false;
        flying = true;
        constructor = TimedKillUnit::create;
        envEnabled = -1;
        envDisabled = 0;
        physics = bounded = hoverable = false;
        trailLength = 7;
        hidden = true;
        speed = 4f;
        lifetime = 60f * 1.7f;
        rotateSpeed = 2.5f;
        range = 6f;
        targetPriority = -1f;
        outlineColor = Color.valueOf("2d2f39");
        fogRadius = 2f;
        loopSoundVolume = 0.05f;
        drawMinimap = false;
    }
}
