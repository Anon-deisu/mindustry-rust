// Source: core/src/mindustry/type/unit/NeoplasmUnitType.java
package mindustry.type.unit;

import arc.graphics.Color;
import mindustry.type.UnitType;

public class NeoplasmUnitType extends UnitType {
    private NeoplasmUnitType(String name, short id) { super(name, id); }
    public NeoplasmUnitType(String name) {
        super(name, "NeoplasmUnitType");
        outlineColor = Color.valueOf("2e191d");
        envDisabled = 0;
        drawCell = false;
        healFlash = true;
        healColor = Color.valueOf("f98f4a");
    }
}
