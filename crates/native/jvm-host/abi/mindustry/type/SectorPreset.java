// Source: core/src/mindustry/type/SectorPreset.java
package mindustry.type;
import mindustry.ctype.*;

public class SectorPreset extends UnlockableContent {
    public boolean addStartingItems, noLighting, isLastSector, requireUnlock, showHidden;
    public boolean showSectorLandInfo, overrideLaunchDefaults, allowLaunchSchematics, allowLaunchLoadout;
    public boolean attackAfterWaves, outline;
    public int captureWave, originalPosition, outlineRadius;
    public float difficulty, startWaveTimeMultiplier;
    public arc.graphics.Color outlineColor;
    public Planet planet;
    private SectorPreset(String name, short id) { super(name, id); }
    @Override public ContentType getContentType() { return ContentType.sector; }
}
