// Source: core/src/mindustry/ai/UnitCommand.java
package mindustry.ai;
import mindustry.ctype.*;

public class UnitCommand extends MappableContent {
    public boolean switchToMove, drawTarget, resetTarget, snapToBuilding, exactArrival, refreshOnSelect;
    public String icon;
    public arc.struct.Seq<UnitStance> extraStances;
    private UnitCommand(String name, short id) { super(name, id); }
    @Override public ContentType getContentType() { return ContentType.unitCommand; }
}
