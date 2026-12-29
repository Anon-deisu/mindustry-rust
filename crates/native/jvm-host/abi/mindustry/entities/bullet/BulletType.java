// Source: core/src/mindustry/entities/bullet/BulletType.java
package mindustry.entities.bullet;
import mindustry.ctype.*;

public class BulletType extends Content {
    public boolean pierce, pierceBuilding, removeAfterPierce, laserAbsorb, laserBullet, killShooter;
    public boolean instantDisappear, scaledSplashDamage, impact, targetBlocks, targetMissiles;
    public boolean collidesTiles, collidesTeam, collidesAir, collidesGround, collides, collideFloor;
    public boolean collideTerrain, keepVelocity, scaleKeepVelocity, scaleLife, hittable, reflectable;
    public boolean absorbable, ignoreSpawnAngle, makeFire, hitUnder, despawnHit, fragOnHit, fragOnDespawn;
    public boolean fragOnAbsorb, pierceArmor, sticky, setDefaults, delayFrags, underwater, showStats;
    public boolean faceOutwards, trailRotation, circleShooter, splashDamagePierce, weaveRandom;
    public boolean displayAmmoMultiplier;
    public int pierceCap, fragBullets, pierceFragCap, intervalBullets, despawnUnitCount, trailLength;
    public int incendAmount, lightning, lightningLength, lightningLengthRand, puddles;
    public float lifetime, lifeScaleRandMin, lifeScaleRandMax, speed, velocityScaleRandMin;
    public float velocityScaleRandMax, damage, hitSize, drawSize, angleOffset, randomAngleOffset, drag;
    public float accel, pierceDamageFactor, maxDamageFraction, optimalLifeFract, layer, hitSoundPitch;
    public float hitSoundPitchRange, hitSoundVolume, inaccuracy, ammoMultiplier, reloadMultiplier;
    public float buildingDamageMultiplier, shieldDamageMultiplier, recoil, splashDamage, knockback;
    public float statusDuration, statusChance, createChance, maxRange, rangeOverride, rangeChange;
    public float extraRangeMargin, range, minRangeChange, healPercent, healAmount, healSoundVolume;
    public float lifesteal, armorMultiplier, blockArmorMultiplier, stickyExtraLifetime, hitShake;
    public float despawnShake, fragRandomSpread, fragSpread, fragAngle, fragVelocityMin, fragVelocityMax;
    public float fragLifeMin, fragLifeMax, fragOffsetMin, fragOffsetMax, bulletInterval;
    public float intervalRandomSpread, intervalSpread, intervalAngle, intervalDelay;
    public float spawnBulletRandomSpread, despawnUnitChance, despawnUnitRadius, trailChance;
    public float trailInterval, trailMinVelocity, trailSpread, trailParam, trailWidth, trailSinMag;
    public float trailSinScl, circleShooterRadius, circleShooterRadiusSmooth, circleShooterRotateSpeed;
    public float splashDamageRadius, incendSpread, incendChance, homingPower, homingRange, homingDelay;
    public float followAimSpeed, suppressionRange, suppressionDuration, suppressionEffectChance;
    public float lightningDamage, lightningCone, lightningAngle, weaveScale, weaveMag, rotateSpeed;
    public float puddleRange, puddleAmount, statLiquidConsumed, lightRadius, lightOpacity;
    public arc.graphics.Color hitColor, healColor, trailColor, suppressColor, lightningColor, lightColor;
    public mindustry.type.StatusEffect status;
    public BulletType fragBullet, intervalBullet, lightningType;
    public mindustry.type.UnitType spawnUnit, despawnUnit;
    public mindustry.type.Liquid puddleLiquid;
    public arc.struct.Seq<BulletType> spawnBullets;
    private BulletType(short id) { this.id = id; }
    @Override public ContentType getContentType() { return ContentType.bullet; }
}
