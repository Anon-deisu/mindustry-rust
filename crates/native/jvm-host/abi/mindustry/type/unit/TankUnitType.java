// Source: core/src/mindustry/type/unit/TankUnitType.java
package mindustry.type.unit;

public class TankUnitType extends ErekirUnitType {
    private TankUnitType(String name, short id) { super(name, id); }
    public TankUnitType(String name) {
        super(name, "TankUnitType");
        squareShape = rotateMoveFirst = true;
        omniMovement = false;
        rotateSpeed = 1.3f;
        envDisabled = 0;
        speed = 0.8f;
    }
}
