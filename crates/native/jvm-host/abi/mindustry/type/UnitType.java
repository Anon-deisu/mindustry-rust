// Source: core/src/mindustry/type/UnitType.java
package mindustry.type;

import arc.func.Prov;
import arc.graphics.Color;
import arc.struct.Seq;
import mindustry.content.Items;
import mindustry.ctype.*;
import mindustry.gen.*;

/** Constructor samples identify the same generated entity family used by
 * the Rust unit factory, save layer and network synchronizer. */
public class UnitType extends UnlockableContent {
    public boolean isEnemy = true, flying, wobble = true, targetAir = true, targetGround = true, faceTarget = true;
    public boolean circleTarget, autoDropBombs, targetBuildingsMobile = true, canBoost, boostWhenBuilding = true;
    public boolean boostWhenMining = true, logicControllable = true, playerControllable = true;
    public boolean controlSelectGlobal = true, allowedInPayloads = true, hittable = true, killable = true;
    public boolean targetable = true, vulnerableWithPayloads, pickupUnits = true, physics = true, canDrown = true;
    public boolean useUnitCap = true, coreUnitDock, createWreck = true, createScorch = true, lowAltitude;
    public boolean rotateToBuilding = true, allowLegStep, legPhysicsLayer = true, hovering, omniMovement = true;
    public boolean rotateMoveFirst, healFlash = true, canHeal, singleTarget, forceMultiTarget, canAttack = true;
    public boolean hidden, internal, internalGenerateSprites, bounded = true, naval, autoFindTarget = true;
    public boolean targetUnderBlocks = true, alwaysShootWhenMoving, hoverable = true, alwaysCreateOutline;
    public boolean generateFullIcon = true, squareShape, drawBuildBeam = true, drawMineBeam = true, drawCell = true;
    public boolean drawItems = true, drawShields = true, drawBody = true, drawSoftShadow = true, drawMinimap = true;
    public boolean useEngineElevation = true, allowChangeCommands = true, outlines = true, mineWalls;
    public boolean mineFloor = true, mineHardnessScaling = true, legBaseUnder, lockLegBase, legContinuousMove;
    public boolean flipBackLegs = true, flipLegSide, emitWalkSound = true, emitWalkEffect = true, mechStepParticles;
    public boolean crushFragile, segmentLayerOrder = true;
    public int envRequired, envEnabled = 1, envDisabled = 16, trailLength, flowfieldPathType = -1, pathCostId;
    public int outlineRadius = 3, itemCapacity = -1, ammoCapacity = 1, mineTier = -1, legCount = 4;
    public int legGroupSize = 2, treadFrames = 18, treadPullOffset, segments, segmentUnits = 1;
    public float speed = 1.1f, boostMultiplier = 1f, floorMultiplier = 1f, rotateSpeed = 5f, baseRotateSpeed = 5f;
    public float drag = 0.3f, accel = 0.5f, hitSize = 6f, deathShake = -1f, stepShake = -1f, rippleScale = 1f;
    public float riseSpeed = 0.08f, descentSpeed = 0.08f, fallSpeed = 0.018f, missileAccelTime, health = 200f;
    public float armor, range = -1, maxRange = -1f, mineRange = 70f, buildRange = 220f, circleTargetRadius = 80f;
    public float crashDamageMultiplier = 1f, wreckHealthMultiplier = 0.25f, dpsEstimate = -1, clipSize = -1;
    public float drownTimeMultiplier = 1f, strafePenalty = 0.5f, researchCostMultiplier = 50;
    public float knockbackMultiplier = 1f, groundLayer = 60f, flyingLayer = -1, payloadCapacity = 8;
    public float buildSpeed = -1f, aimDst = -1f, buildBeamOffset = 3.8f, mineBeamOffset = Float.NEGATIVE_INFINITY;
    public float targetPriority, shadowElevation = -1f, shadowElevationScl = 1f, engineOffset = 5f;
    public float engineSize = 2.5f, engineLayer = -1f, itemOffsetY = 3f, lightRadius = -1f, lightOpacity = 0.6f;
    public float softShadowScl = 1f, fogRadius = -1f, waveTrailX = 4f, waveTrailY = -3f, trailScl = 1f;
    public float deathSoundVolume = 1f, wreckSoundVolume = 1f, loopSoundVolume = 0.5f, stepSoundVolume = 0.5f;
    public float stepSoundPitch = 1f, stepSoundPitchRange = 0.1f, moveSoundVolume = 1f, moveSoundPitchMin = 1f;
    public float moveSoundPitchMax = 1f, tankMoveVolume = 0.5f, mineSpeed = 1f, mineSoundVolume = 0.6f;
    public float legLength = 10f, legSpeed = 0.1f, legForwardScl = 1f, legBaseOffset, legMoveSpace = 1f;
    public float legExtension, legPairOffset, legLengthScl = 1f, legStraightLength = 1f, legMaxLength = 1.75f;
    public float legMinLength, legSplashDamage, legSplashRange = 5, baseLegStraightness, legStraightness;
    public float mechLandShake, mechSideSway = 0.54f, mechFrontSway = 0.1f, mechStride = -1f, segmentMag = 2f;
    public float segmentScl = 4f, segmentPhase = 5f, segmentRotSpeed = 1f, segmentMaxRot = 30f;
    public float segmentSpacing = -1f, segmentRotationRange = 80f, crawlSlowdown = 0.5f, crushDamage;
    public float crawlSlowdownFrac = 0.55f, lifetime = 60f * 5f, homingDelay = 10f;
    public Color healColor = Color.valueOf("98ffa9"), lightColor = Color.valueOf("fbd367");
    public Color engineColorInner = Color.white, outlineColor = Color.valueOf("565666");
    public Color mechLegColor = Color.valueOf("6e7080"), shieldColor, engineColor, trailColor;
    public UnitType segmentUnit, segmentEndUnit;
    public Prov<? extends Unit> constructor = UnitEntity::create;
    public Seq<Item> mineItems = new Seq<>(new Item[]{Items.copper, Items.lead, Items.titanium, Items.thorium});
    private final String nativeType;

    public UnitType(String name) { this(name, "UnitType"); }
    protected UnitType(String name, String nativeType) {
        super(name);
        this.nativeType = nativeType;
        selectionSize = 30f;
    }
    protected UnitType(String name, short id) {
        super(name, id);
        this.nativeType = getClass().getSimpleName();
        selectionSize = 30f;
    }
    private void bindConstructor(int classId) {
        switch (classId) {
            case 0: constructor = UnitEntityLegacyAlpha::create; break;
            case 2: constructor = BlockUnitUnit::create; break;
            case 3: constructor = UnitEntity::create; break;
            case 4: constructor = MechUnit::create; break;
            case 5: constructor = PayloadUnit::create; break;
            case 16: constructor = UnitEntityLegacyMono::create; break;
            case 17: constructor = MechUnitLegacyNova::create; break;
            case 18: constructor = UnitEntityLegacyPoly::create; break;
            case 19: constructor = MechUnitLegacyPulsar::create; break;
            case 20: constructor = UnitWaterMove::create; break;
            case 21: constructor = LegsUnitLegacySpiroct::create; break;
            case 23: constructor = PayloadUnitLegacyQuad::create; break;
            case 24: constructor = LegsUnit::create; break;
            case 26: constructor = PayloadUnitLegacyOct::create; break;
            case 29: constructor = LegsUnitLegacyArkyid::create; break;
            case 30: constructor = UnitEntityLegacyBeta::create; break;
            case 31: constructor = UnitEntityLegacyGamma::create; break;
            case 32: constructor = MechUnitLegacyQuasar::create; break;
            case 33: constructor = LegsUnitLegacyToxopid::create; break;
            case 36: constructor = BuildingTetherPayloadUnit::create; break;
            case 39: constructor = TimedKillUnit::create; break;
            case 43: constructor = TankUnit::create; break;
            case 45: constructor = ElevationMoveUnit::create; break;
            case 46: constructor = CrawlUnit::create; break;
            case 49: constructor = TargetDummyUnit::create; break;
            default: throw new IllegalArgumentException("Unknown generated unit class " + classId);
        }
    }
    @Override public ContentType getContentType() { return ContentType.unit; }
}
