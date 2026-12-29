// Source: core/src/mindustry/type/Weather.java
package mindustry.type;
import mindustry.ctype.*;

public class Weather extends UnlockableContent {
    public boolean hidden, statusAir, statusGround;
    public float duration, opacityMultiplier, soundVol, soundVolMin, soundVolOscMag, soundVolOscScl;
    public float statusDuration;
    public StatusEffect status;
    private Weather(String name, short id) { super(name, id); }
    @Override public ContentType getContentType() { return ContentType.weather; }
}
