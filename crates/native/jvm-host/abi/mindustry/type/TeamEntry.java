// Source: core/src/mindustry/type/TeamEntry.java
package mindustry.type;
import mindustry.ctype.*;

public class TeamEntry extends UnlockableContent {
    public final mindustry.game.Team team;
    private TeamEntry(String name, short id) { super(name, id); team = null; }
    @Override public ContentType getContentType() { return ContentType.team; }
}
