// Source: core/src/mindustry/type/StatusEffect.java
package mindustry.type;

import arc.graphics.Color;
import mindustry.ctype.*;

public class StatusEffect extends UnlockableContent {
    public float damageMultiplier = 1f, healthMultiplier = 1f, speedMultiplier = 1f;
    public float reloadMultiplier = 1f, buildSpeedMultiplier = 1f, dragMultiplier = 1f;
    public float transitionDamage, damage, intervalDamageTime, intervalDamage, effectChance = 0.15f;
    public boolean disarm, intervalDamagePierce, parentizeEffect, permanent, reactive, dynamic;
    public boolean show = true, applyExtend, parentizeApplyEffect, outline = true;
    public Color color = Color.white.cpy(), applyColor = Color.white.cpy();

    public StatusEffect(String name) {
        super(name);
        allDatabaseTabs = true;
    }
    private StatusEffect(String name, short id) { super(name, id); }
    @Override public ContentType getContentType() { return ContentType.status; }
    @Override public String toString() { return localizedName; }
    public boolean isHidden() { return localizedName.equals(name) || !show; }
}
