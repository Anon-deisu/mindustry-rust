// Source: core/src/mindustry/world/Block.java
package mindustry.world;

import arc.graphics.Color;
import java.util.Arrays;
import mindustry.ctype.*;
import mindustry.type.*;
import mindustry.world.meta.*;

/** Binary declaration object. The native BlockClass factory supplies the
 * concrete runtime, consumers and building state for this content ID. */
public class Block extends UnlockableContent {
    public boolean hasItems, hasLiquids, hasPower, outputsLiquid, consumesPower = true, outputsPower;
    public boolean connectedPower = true, conductivePower, outputsPayload, acceptsUnitPayloads, acceptsPayload;
    public boolean acceptsItems, alwaysAllowDeposit, allowedInPayloads = true, separateItemCapacity;
    public boolean outputFacing = true, noSideBlend, displayFlow = true, inEditor = true, editorConfigurable;
    public boolean saveConfig, copyConfig = true, clearOnDoubleTap, update, destructible, unloadable = true, isDuct;
    public boolean allowResupply, solid, solidifes, teamPassable, underBullets, rotate, rotateDraw = true;
    public boolean rotateDrawEditor = true, lockRotation = true, ignoreLineRotation, invertFlip, drawArrow = true;
    public boolean drawTeamOverlay = true, saveData, breakable, unitMoveBreakable, rebuildable = true, privileged;
    public boolean requiresWater, placeableLiquid, placeablePlayer = true, placeableOn = true, insulated;
    public boolean squareSprite = true, absorbLasers, enableDrawStatus = true, drawDisabled = true;
    public boolean autoResetEnabled = true, noUpdateDisabled, updateInUnits = true, alwaysUpdateInUnits;
    public boolean canPickup = true, deconstructDropAllLiquid, useColor = true, playerUnmineable;
    public boolean destroyBulletSameTeam, drawCracks = true, createRubble = true, floating, crushFragile;
    public boolean drawDynamic = true, drawCached, fillsTile = true, forceDark, alwaysReplace, replaceable = true;
    public boolean configurable, ignoreResizeConfig, commandable, allowConfigInventory = true;
    public boolean diagonalConfigInventory, logicConfigurable, delayLandingConfig, consumesTap;
    public boolean drawLiquidLight = true, sync, conveyorPlacement, allowDiagonal = true, swapDiagonalPlacement;
    public boolean allowRectanglePlacement, hasColor, targetable = true, attacks, suppressable, canOverdrive = true;
    public boolean outlineIcon, hasShadow = true, customShadow, placePitchChange = true, breakPitchChange = true;
    public boolean emitLight, obstructsLight = true, instantDeconstruct, instantBuild, ignoreBuildDarkness;
    public boolean instantTransfer, quickRotate = true, allowDerelictRepair = true, hasConsumers;
    public int itemCapacity = 10, variants, health = -1, size = 1, sizeOffset, timers = 1, unitCapModifier;
    public int selectionRows = 5, selectionColumns = 4, envRequired, envEnabled = 1, envDisabled;
    public int schematicPriority, outlineRadius = 4, outlinedIcon = -1, fogRadius = -1, maxConsecutive = 2;
    public int regionRotated1 = -1, regionRotated2 = -1, dumpTime = 5;
    public float depositCooldown = -1f, liquidCapacity = -1f, liquidPressure = 1f, visualRotationOffset;
    public float scaledHealth = -1, armor, baseExplosiveness, explosivenessScale = 1f, flammabilityScale = 1f;
    public float baseShake = 3f, offset, clipSize = -1f, lightClipSize, placeOverlapRange = 50f;
    public float crushDamageMultiplier = 1f, priority, destroySoundVolume = 1f, destroyPitchMin = 1f;
    public float destroyPitchMax = 1f, albedo, lightRadius = 60f, ambientSoundVolume = 0.05f, buildTime = -1f;
    public float buildCostMultiplier = 1f, deconstructThreshold, researchCostMultiplier = 1, selectScroll;
    public BlockGroup group = BlockGroup.none;
    public Color mapColor = Color.black.cpy(), outlineColor = Color.valueOf("404049"), lightColor = Color.white.cpy();
    public Item itemDrop;
    public Liquid lightLiquid;
    public ItemStack[] requirements = {}, researchCost;
    public Category category = Category.distribution;
    public BuildVisibility buildVisibility = BuildVisibility.hidden;
    public Class<?> subclass;
    protected final int timerDump = 0;
    private final String nativeType;

    public Block(String name) { this(name, "mindustry.world.Block"); }
    protected Block(String name, String nativeType) {
        super(name);
        this.nativeType = nativeType;
        this.selectionSize = 28f;
        this.subclass = getClass().isAnonymousClass() ? getClass().getSuperclass() : getClass();
    }
    private Block(String name, short id) {
        super(name, id);
        this.nativeType = "mindustry.world.Block";
        this.selectionSize = 28f;
        this.subclass = Block.class;
    }
    @Override public ContentType getContentType() { return ContentType.block; }
    public void setupRequirements(Category category, ItemStack[] stacks) { requirements(category, stacks); }
    public void setupRequirements(Category category, BuildVisibility visibility, ItemStack[] stacks) {
        requirements(category, visibility, stacks);
    }
    public void requirements(Category category, ItemStack[] stacks, boolean unlocked) {
        requirements(category, stacks);
        alwaysUnlocked = unlocked;
    }
    public void requirements(Category category, ItemStack[] stacks) {
        requirements(category, BuildVisibility.shown, stacks);
    }
    public void requirements(Category category, BuildVisibility visibility, ItemStack[] stacks) {
        this.category = category;
        this.buildVisibility = visibility;
        this.requirements = stacks;
        Arrays.sort(stacks);
    }
    public boolean synthetic() { return update || destructible; }
    public boolean hasBuilding() { return update || destructible; }
    public boolean isAccessible() { return hasItems && itemCapacity > 0; }
    public boolean isMultiblock() { return size > 1; }
}
