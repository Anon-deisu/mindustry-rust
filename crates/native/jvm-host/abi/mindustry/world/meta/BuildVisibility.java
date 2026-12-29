// Source: core/src/mindustry/world/meta/BuildVisibility.java
package mindustry.world.meta;

/** Stable declaration keys. Visibility is evaluated by the Rust game rules. */
public class BuildVisibility {
    private final String key;
    private BuildVisibility(String key) { this.key = key; }
    public static final BuildVisibility
        hidden = new BuildVisibility("hidden"),
        shown = new BuildVisibility("shown"),
        debugOnly = new BuildVisibility("debugOnly"),
        editorOnly = new BuildVisibility("editorOnly"),
        coreZoneOnly = new BuildVisibility("coreZoneOnly"),
        worldProcessorOnly = new BuildVisibility("worldProcessorOnly"),
        sandboxOnly = new BuildVisibility("sandboxOnly"),
        campaignOnly = new BuildVisibility("campaignOnly"),
        legacyLaunchPadOnly = new BuildVisibility("legacyLaunchPadOnly"),
        notLegacyLaunchPadOnly = new BuildVisibility("notLegacyLaunchPadOnly"),
        lightingOnly = new BuildVisibility("lightingOnly"),
        fogOnly = new BuildVisibility("fogOnly");
}
