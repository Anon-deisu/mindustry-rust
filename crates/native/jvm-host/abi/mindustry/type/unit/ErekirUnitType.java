// Source: core/src/mindustry/type/unit/ErekirUnitType.java
package mindustry.type.unit;

import arc.graphics.Color;
import mindustry.type.UnitType;

public class ErekirUnitType extends UnitType {
    protected ErekirUnitType(String name, short id) { super(name, id); }
    public ErekirUnitType(String name) { this(name, "ErekirUnitType"); }
    protected ErekirUnitType(String name, String nativeType) {
        super(name, nativeType);
        outlineColor = Color.valueOf("2d2f39");
        envDisabled = 2;
        researchCostMultiplier = 10f;
    }
}
