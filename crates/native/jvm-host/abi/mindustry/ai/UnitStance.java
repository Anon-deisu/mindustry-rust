// Source: core/src/mindustry/ai/UnitStance.java
package mindustry.ai;
import mindustry.ctype.*;

public class UnitStance extends MappableContent {
    public static UnitStance stop, holdFire, pursueTarget, patrol, ram, boost, holdPosition, mineAuto;
    public boolean toggle;
    public String icon;
    public arc.struct.Seq<UnitCommand> incompatibleCommands;
    public arc.struct.Seq<UnitStance> incompatibleStances;
    protected UnitStance(String name, short id) { super(name, id); }
    @Override public ContentType getContentType() { return ContentType.unitStance; }
}
