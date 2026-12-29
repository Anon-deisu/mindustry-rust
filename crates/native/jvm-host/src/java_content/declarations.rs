// Source: core/src/mindustry/world/Block.java
// Source: core/src/mindustry/type/{ItemStack,UnitType}.java
//! Read the captured values of concrete Java content declarations. Content
//! references cross by their assigned short IDs; the game binds actual objects.
use super::*;
use jni::objects::JObjectArray;

type Fields = Vec<(&'static str, FieldValue)>;

fn reference(
    env: &mut JNIEnv,
    object: &JObject,
    fields: &mut Fields,
    key: &'static str,
    sig: &str,
) -> Result<()> {
    let value = env.get_field(object, key, sig)?.l()?;
    if !value.is_null() {
        fields.push((
            key,
            FieldValue::Reference(env.get_field(value, "id", "S")?.s()?),
        ));
    }
    Ok(())
}

fn stacks(env: &mut JNIEnv, array: JObjectArray) -> Result<Vec<(i16, i32)>> {
    let count = env.get_array_length(&array)?;
    (0..count)
        .map(|index| {
            env.with_local_frame(4, |env| {
                let stack = env.get_object_array_element(&array, index)?;
                let item = env
                    .get_field(&stack, "item", "Lmindustry/type/Item;")?
                    .l()?;
                let id = env.get_field(item, "id", "S")?.s()?;
                Ok((id, env.get_field(stack, "amount", "I")?.i()?))
            })
        })
        .collect()
}

pub(super) fn block(
    env: &mut JNIEnv,
    object: &JObject,
    class: &str,
    fields: &mut Fields,
) -> Result<&'static [&'static str]> {
    for key in [
        "itemCapacity",
        "variants",
        "health",
        "size",
        "sizeOffset",
        "timers",
        "unitCapModifier",
        "selectionRows",
        "selectionColumns",
        "envRequired",
        "envEnabled",
        "envDisabled",
        "schematicPriority",
        "outlineRadius",
        "outlinedIcon",
        "fogRadius",
        "maxConsecutive",
        "regionRotated1",
        "regionRotated2",
        "dumpTime",
    ] {
        fields.push((key, FieldValue::Int(env.get_field(object, key, "I")?.i()?)));
    }
    for key in [
        "depositCooldown",
        "liquidCapacity",
        "liquidPressure",
        "visualRotationOffset",
        "scaledHealth",
        "armor",
        "baseExplosiveness",
        "explosivenessScale",
        "flammabilityScale",
        "baseShake",
        "offset",
        "clipSize",
        "lightClipSize",
        "placeOverlapRange",
        "crushDamageMultiplier",
        "priority",
        "destroySoundVolume",
        "destroyPitchMin",
        "destroyPitchMax",
        "albedo",
        "lightRadius",
        "ambientSoundVolume",
        "buildTime",
        "buildCostMultiplier",
        "deconstructThreshold",
        "researchCostMultiplier",
        "selectScroll",
    ] {
        fields.push((
            key,
            FieldValue::Float(env.get_field(object, key, "F")?.f()?),
        ));
    }
    for key in [
        "hasItems",
        "hasLiquids",
        "hasPower",
        "outputsLiquid",
        "consumesPower",
        "outputsPower",
        "connectedPower",
        "conductivePower",
        "outputsPayload",
        "acceptsUnitPayloads",
        "acceptsPayload",
        "acceptsItems",
        "alwaysAllowDeposit",
        "allowedInPayloads",
        "separateItemCapacity",
        "outputFacing",
        "noSideBlend",
        "displayFlow",
        "inEditor",
        "editorConfigurable",
        "saveConfig",
        "copyConfig",
        "clearOnDoubleTap",
        "update",
        "destructible",
        "unloadable",
        "isDuct",
        "allowResupply",
        "solid",
        "solidifes",
        "teamPassable",
        "underBullets",
        "rotate",
        "rotateDraw",
        "rotateDrawEditor",
        "lockRotation",
        "ignoreLineRotation",
        "invertFlip",
        "drawArrow",
        "drawTeamOverlay",
        "saveData",
        "breakable",
        "unitMoveBreakable",
        "rebuildable",
        "privileged",
        "requiresWater",
        "placeableLiquid",
        "placeablePlayer",
        "placeableOn",
        "insulated",
        "squareSprite",
        "absorbLasers",
        "enableDrawStatus",
        "drawDisabled",
        "autoResetEnabled",
        "noUpdateDisabled",
        "updateInUnits",
        "alwaysUpdateInUnits",
        "canPickup",
        "deconstructDropAllLiquid",
        "useColor",
        "playerUnmineable",
        "destroyBulletSameTeam",
        "drawCracks",
        "createRubble",
        "floating",
        "crushFragile",
        "drawDynamic",
        "drawCached",
        "fillsTile",
        "forceDark",
        "alwaysReplace",
        "replaceable",
        "configurable",
        "ignoreResizeConfig",
        "commandable",
        "allowConfigInventory",
        "diagonalConfigInventory",
        "logicConfigurable",
        "delayLandingConfig",
        "consumesTap",
        "drawLiquidLight",
        "sync",
        "conveyorPlacement",
        "allowDiagonal",
        "swapDiagonalPlacement",
        "allowRectanglePlacement",
        "hasColor",
        "targetable",
        "attacks",
        "suppressable",
        "canOverdrive",
        "outlineIcon",
        "hasShadow",
        "customShadow",
        "placePitchChange",
        "breakPitchChange",
        "emitLight",
        "obstructsLight",
        "instantDeconstruct",
        "instantBuild",
        "ignoreBuildDarkness",
        "instantTransfer",
        "quickRotate",
        "allowDerelictRepair",
        "hasConsumers",
    ] {
        fields.push((key, FieldValue::Bool(env.get_field(object, key, "Z")?.z()?)));
    }
    for (key, sig) in [
        ("category", "Lmindustry/type/Category;"),
        ("group", "Lmindustry/world/meta/BlockGroup;"),
    ] {
        let value = env.get_field(object, key, sig)?.l()?;
        let name = env
            .call_method(value, "name", "()Ljava/lang/String;", &[])?
            .l()?;
        fields.push((key, FieldValue::Text(crate::vm::string(env, &name.into())?)));
    }
    let visibility = env
        .get_field(
            object,
            "buildVisibility",
            "Lmindustry/world/meta/BuildVisibility;",
        )?
        .l()?;
    fields.push((
        "buildVisibility",
        FieldValue::Text(string(env, &visibility, "key")?.unwrap()),
    ));
    for key in ["requirements", "researchCost"] {
        let list = env
            .get_field(object, key, "[Lmindustry/type/ItemStack;")?
            .l()?;
        if !list.is_null() {
            fields.push((key, FieldValue::Stacks(stacks(env, list.into())?)));
        }
    }
    reference(env, object, fields, "itemDrop", "Lmindustry/type/Item;")?;
    reference(
        env,
        object,
        fields,
        "lightLiquid",
        "Lmindustry/type/Liquid;",
    )?;
    match class {
        "mindustry.world.blocks.defense.Wall" => {
            for key in ["lightningChance", "lightningDamage", "chanceDeflect"] {
                fields.push((
                    key,
                    FieldValue::Float(env.get_field(object, key, "F")?.f()?),
                ));
            }
            fields.push((
                "lightningLength",
                FieldValue::Int(env.get_field(object, "lightningLength", "I")?.i()?),
            ));
            for key in ["flashHit", "autotile"] {
                fields.push((key, FieldValue::Bool(env.get_field(object, key, "Z")?.z()?)));
            }
            return Ok(&[
                "mapColor",
                "lightColor",
                "outlineColor",
                "lightningColor",
                "flashColor",
            ]);
        }
        "mindustry.world.blocks.storage.StorageBlock" => {
            fields.push((
                "coreMerge",
                FieldValue::Bool(env.get_field(object, "coreMerge", "Z")?.z()?),
            ));
        }
        "mindustry.world.blocks.distribution.Conveyor" => {
            for key in ["speed", "displayedSpeed"] {
                fields.push((
                    key,
                    FieldValue::Float(env.get_field(object, key, "F")?.f()?),
                ));
            }
            fields.push((
                "pushUnits",
                FieldValue::Bool(env.get_field(object, "pushUnits", "Z")?.z()?),
            ));
            for key in ["junctionReplacement", "bridgeReplacement"] {
                reference(env, object, fields, key, "Lmindustry/world/Block;")?;
            }
        }
        _ => {}
    }
    Ok(&["mapColor", "lightColor", "outlineColor"])
}

pub(super) fn unit(
    env: &mut JNIEnv,
    object: &JObject,
    fields: &mut Fields,
) -> Result<&'static [&'static str]> {
    for key in [
        "envRequired",
        "envEnabled",
        "envDisabled",
        "trailLength",
        "flowfieldPathType",
        "pathCostId",
        "outlineRadius",
        "itemCapacity",
        "ammoCapacity",
        "mineTier",
        "legCount",
        "legGroupSize",
        "treadFrames",
        "treadPullOffset",
        "segments",
        "segmentUnits",
    ] {
        fields.push((key, FieldValue::Int(env.get_field(object, key, "I")?.i()?)));
    }
    for key in [
        "speed",
        "boostMultiplier",
        "floorMultiplier",
        "rotateSpeed",
        "baseRotateSpeed",
        "drag",
        "accel",
        "hitSize",
        "deathShake",
        "stepShake",
        "rippleScale",
        "riseSpeed",
        "descentSpeed",
        "fallSpeed",
        "missileAccelTime",
        "health",
        "armor",
        "range",
        "maxRange",
        "mineRange",
        "buildRange",
        "circleTargetRadius",
        "crashDamageMultiplier",
        "wreckHealthMultiplier",
        "dpsEstimate",
        "clipSize",
        "drownTimeMultiplier",
        "strafePenalty",
        "researchCostMultiplier",
        "knockbackMultiplier",
        "groundLayer",
        "flyingLayer",
        "payloadCapacity",
        "buildSpeed",
        "aimDst",
        "buildBeamOffset",
        "mineBeamOffset",
        "targetPriority",
        "shadowElevation",
        "shadowElevationScl",
        "engineOffset",
        "engineSize",
        "engineLayer",
        "itemOffsetY",
        "lightRadius",
        "lightOpacity",
        "softShadowScl",
        "fogRadius",
        "waveTrailX",
        "waveTrailY",
        "trailScl",
        "deathSoundVolume",
        "wreckSoundVolume",
        "loopSoundVolume",
        "stepSoundVolume",
        "stepSoundPitch",
        "stepSoundPitchRange",
        "moveSoundVolume",
        "moveSoundPitchMin",
        "moveSoundPitchMax",
        "tankMoveVolume",
        "mineSpeed",
        "mineSoundVolume",
        "legLength",
        "legSpeed",
        "legForwardScl",
        "legBaseOffset",
        "legMoveSpace",
        "legExtension",
        "legPairOffset",
        "legLengthScl",
        "legStraightLength",
        "legMaxLength",
        "legMinLength",
        "legSplashDamage",
        "legSplashRange",
        "baseLegStraightness",
        "legStraightness",
        "mechLandShake",
        "mechSideSway",
        "mechFrontSway",
        "mechStride",
        "segmentMag",
        "segmentScl",
        "segmentPhase",
        "segmentRotSpeed",
        "segmentMaxRot",
        "segmentSpacing",
        "segmentRotationRange",
        "crawlSlowdown",
        "crushDamage",
        "crawlSlowdownFrac",
        "lifetime",
        "homingDelay",
    ] {
        fields.push((
            key,
            FieldValue::Float(env.get_field(object, key, "F")?.f()?),
        ));
    }
    for key in [
        "isEnemy",
        "flying",
        "wobble",
        "targetAir",
        "targetGround",
        "faceTarget",
        "circleTarget",
        "autoDropBombs",
        "targetBuildingsMobile",
        "canBoost",
        "boostWhenBuilding",
        "boostWhenMining",
        "logicControllable",
        "playerControllable",
        "controlSelectGlobal",
        "allowedInPayloads",
        "hittable",
        "killable",
        "targetable",
        "vulnerableWithPayloads",
        "pickupUnits",
        "physics",
        "canDrown",
        "useUnitCap",
        "coreUnitDock",
        "createWreck",
        "createScorch",
        "lowAltitude",
        "rotateToBuilding",
        "allowLegStep",
        "legPhysicsLayer",
        "hovering",
        "omniMovement",
        "rotateMoveFirst",
        "healFlash",
        "canHeal",
        "singleTarget",
        "forceMultiTarget",
        "canAttack",
        "hidden",
        "internal",
        "internalGenerateSprites",
        "bounded",
        "naval",
        "autoFindTarget",
        "targetUnderBlocks",
        "alwaysShootWhenMoving",
        "hoverable",
        "alwaysCreateOutline",
        "generateFullIcon",
        "squareShape",
        "drawBuildBeam",
        "drawMineBeam",
        "drawCell",
        "drawItems",
        "drawShields",
        "drawBody",
        "drawSoftShadow",
        "drawMinimap",
        "useEngineElevation",
        "allowChangeCommands",
        "outlines",
        "mineWalls",
        "mineFloor",
        "mineHardnessScaling",
        "legBaseUnder",
        "lockLegBase",
        "legContinuousMove",
        "flipBackLegs",
        "flipLegSide",
        "emitWalkSound",
        "emitWalkEffect",
        "mechStepParticles",
        "crushFragile",
        "segmentLayerOrder",
    ] {
        fields.push((key, FieldValue::Bool(env.get_field(object, key, "Z")?.z()?)));
    }
    let provider = env
        .get_field(object, "constructor", "Larc/func/Prov;")?
        .l()?;
    let sample = env
        .call_method(provider, "get", "()Ljava/lang/Object;", &[])?
        .l()?;
    let class_id = env.call_method(sample, "classId", "()I", &[])?.i()?;
    fields.push(("constructor", FieldValue::Int(class_id)));
    for key in ["segmentUnit", "segmentEndUnit"] {
        reference(env, object, fields, key, "Lmindustry/type/UnitType;")?;
    }
    let mine = env
        .get_field(object, "mineItems", "Larc/struct/Seq;")?
        .l()?;
    let count = env.get_field(&mine, "size", "I")?.i()?;
    let items = JObjectArray::from(env.get_field(&mine, "items", "[Ljava/lang/Object;")?.l()?);
    let mut ids = Vec::new();
    for index in 0..count {
        let item = env.get_object_array_element(&items, index)?;
        let item = env.auto_local(item);
        ids.push(env.get_field(&item, "id", "S")?.s()?);
    }
    fields.push(("mineItems", FieldValue::References(ids)));
    Ok(&[
        "healColor",
        "lightColor",
        "shieldColor",
        "engineColor",
        "engineColorInner",
        "trailColor",
        "outlineColor",
        "mechLegColor",
    ])
}
