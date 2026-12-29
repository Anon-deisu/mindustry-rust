// Source: core/src/mindustry/type/Planet.java
package mindustry.type;
import mindustry.ctype.*;

public class Planet extends UnlockableContent {
    public boolean drawOrbit, tidalLock, accessible, updateLighting, bloom, visible, hasAtmosphere;
    public boolean allowLaunchSchematics, allowLaunchLoadout, allowSectorInvasion, allowLegacyLaunchPads;
    public boolean clearSectorOnLose, enemyInfiniteItems, enemyCoreSpawnReplace, prebuildBase, allowWaves;
    public boolean allowLaunchToNumbered, allowCampaignRules, alwaysPlayMusic, allowSelfSectorLaunch;
    public boolean autoAssignPlanet, showRtsAIRule, loadPlanetData;
    public int defaultEnv, startSector, sectorSeed;
    public float orbitSpacing, radius, camRadius, minZoom, maxZoom, atmosphereRadIn, atmosphereRadOut;
    public float clipRadius, orbitRadius, totalRadius, orbitTime, rotateTime, orbitOffset;
    public float sectorApproxRadius, lightSrcFrom, lightSrcTo, lightDstFrom, lightDstTo;
    public float launchCapacityMultiplier, enemyBuildSpeedMultiplier, enemyFactoryActivationDelay;
    public String icon;
    public arc.graphics.Color landCloudColor, lightColor, atmosphereColor, iconColor;
    public Planet parent, solarSystem, statParent;
    public arc.struct.Seq<Planet> children, launchCandidates;
    private Planet(String name, short id) { super(name, id); }
    @Override public ContentType getContentType() { return ContentType.planet; }
}
