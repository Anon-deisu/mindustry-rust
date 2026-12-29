// Source: core/src/mindustry/ctype/UnlockableContent.java
package mindustry.ctype;

/** Mutable declaration fields read by the native loader after loadContent. */
public abstract class UnlockableContent extends MappableContent {
    public String localizedName, description, details, credit;
    public boolean alwaysUnlocked, inlineDescription = true, hideDetails = true;
    public boolean hideDatabase, generateIcons = true, allDatabaseTabs;
    public float selectionSize = 24f;
    public String fullOverride = "", databaseCategory, databaseTag;

    public UnlockableContent(String name) {
        super(name);
        localizedName = this.name;
    }
    protected UnlockableContent(String name, short id) {
        super(name, id);
        localizedName = this.name;
    }
}
