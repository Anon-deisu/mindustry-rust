// Source: core/src/mindustry/mod/DataPatcher.java
// Source: core/src/mindustry/world/blocks/distribution/ItemBridge.java
// Typed references to the live logistics definitions, never their Build state.
use super::{
    patch_blocks::BlockPatch,
    patch_fields::{Field, PatchObject},
};
use crate::{
    ctype::ContentType,
    world::blocks::campaign::{accelerator::Accelerator, landing_pad::LandingPad},
    world::blocks::distribution::StackConveyor,
    world::blocks::{
        distribution::MassDriver,
        power::{ImpactReactor, NuclearReactor, VariableReactor},
    },
    world::{
        Block,
        blocks::{
            campaign::launch_pad::LaunchPad,
            distribution::{
                BufferedItemBridge, Conveyor, DirectionBridge, DirectionLiquidBridge,
                DirectionalUnloader, Duct, DuctBridge, DuctJunction, DuctRouter, ItemBridge,
                Junction, OverflowDuct, OverflowGate, Router, Sorter, StackRouter,
                runtime::LogisticsBlock,
            },
            liquid::{Conduit, LiquidBridge, LiquidRouter},
            power::{
                Battery, ConsumeGenerator, PowerGenerator, PowerNode, SolarGenerator,
                ThermalGenerator,
            },
            sandbox::{
                item_source::ItemSource, item_void::ItemVoid, liquid_source::LiquidSource,
                liquid_void::LiquidVoid,
            },
            storage::{CoreBlock, StorageBlock, Unloader},
        },
    },
};

macro_rules! root_fields {
    ($type:ty, $( $name:literal => $variant:ident($field:ident $(, $kind:expr)?) ),* $(,)?) => {
        impl BlockPatch for $type {
            fn block_field<'a>(&'a mut self, canonical: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
                Ok(match name {
                    $( $name => Field::$variant(&mut self.$field $(, $kind)?), )*
                    _ => return canonical.field(name),
                })
            }
        }
    };
}
macro_rules! inherited_fields {
    ($type:ty, $parent:ident, $( $name:literal => $variant:ident($field:ident $(, $kind:expr)?) ),* $(,)?) => {
        impl BlockPatch for $type {
            fn block_field<'a>(&'a mut self, canonical: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
                Ok(match name {
                    $( $name => Field::$variant(&mut self.$field $(, $kind)?), )*
                    _ => return self.$parent.block_field(canonical, name),
                })
            }
        }
    };
}

root_fields!(Conveyor,
    "speed" => F32(speed), "displayedSpeed" => F32(displayed_speed), "pushUnits" => Bool(push_units),
    "junctionReplacement" => OptionalBlock(junction_replacement),
    "bridgeReplacement" => OptionalBlock(bridge_replacement),
);
root_fields!(Router, "speed" => F32(speed));
root_fields!(ItemSource, "itemsPerSecond" => I32(items_per_second));
root_fields!(ItemVoid,);
root_fields!(LiquidSource,);
root_fields!(LiquidVoid,);
root_fields!(crate::world::blocks::sandbox::PowerVoid,);
inherited_fields!(crate::world::blocks::sandbox::PowerSource, node, "powerProduction" => F32(power_production));
root_fields!(LandingPad,
    "arrivalDuration" => F32(arrival_duration),
    "cooldownTime" => F32(cooldown_time),
    "consumeLiquidAmount" => F32(consume_liquid_amount),
    "consumeLiquid" => Content(consume_liquid, ContentType::Liquid),
    "landEffect" => EffectName(land_effect),
    "coolingEffect" => EffectName(cooling_effect),
    "coolingEffectChance" => F32(cooling_effect_chance),
    "liquidPad" => F32(liquid_pad),
    "bottomColor" => Color(bottom_color),
    "landSoundVolume" => F32(land_sound_volume),
    "landSound" => SoundName(land_sound),
);
root_fields!(Accelerator,
    "launchBlock" => Block(launch_block),
    "powerBufferRequirement" => F32(power_buffer_requirement),
    "launchCandidates" => OptionalContentVec(launch_candidates, ContentType::Planet),
    "lightningSound" => SoundChoices(lightning_sounds, None),
    "lightningSoundVolume" => F32(lightning_sound_volume),
    "chargeSound" => SoundName(charge_sound),
    "launchSound" => SoundName(launch_sound),
    "constructSound" => SoundName(construct_sound),
    "launchDuration" => F32(launch_duration),
    "chargeDuration" => F32(charge_duration),
    "buildDuration" => F32(build_duration),
    "landZoomInterp" => InterpValue(land_zoom_interp),
    "chargeZoomInterp" => InterpValue(charge_zoom_interp),
    "landZoomFrom" => F32(land_zoom_from),
    "landZoomTo" => F32(land_zoom_to),
    "chargeZoomTo" => F32(charge_zoom_to),
    "chargeRings" => I32(charge_rings),
    "ringRadBase" => F32(ring_rad_base),
    "ringRadSpacing" => F32(ring_rad_spacing),
    "ringRadPow" => F32(ring_rad_pow),
    "ringStroke" => F32(ring_stroke),
    "ringSpeedup" => F32(ring_speedup),
    "chargeRingMerge" => F32(charge_ring_merge),
    "ringArrowRad" => F32(ring_arrow_rad),
    "ringHandleTilt" => F32(ring_handle_tilt),
    "ringHandleLen" => F32(ring_handle_len),
    "ringColor" => Color(ring_color),
    "launchLightning" => I32(launch_lightning),
    "lightningColor" => Color(lightning_color),
    "lightningDamage" => F32(lightning_damage),
    "lightningOffset" => F32(lightning_offset),
    "lightningLengthMin" => I32(lightning_length_min),
    "lightningLengthMax" => I32(lightning_length_max),
    "lightningLaunchChance" => F64(lightning_launch_chance),
    "capacities" => I32Vec(capacities),
);
root_fields!(MassDriver,
    "range" => F32(range),
    "rotateSpeed" => F32(rotate_speed),
    "translation" => F32(translation),
    "minDistribute" => I32(min_distribute),
    "knockback" => F32(knockback),
    "reload" => F32(reload),
    "bulletSpeed" => F32(bullet_speed),
    "bulletLifetime" => F32(bullet_lifetime),
    "shootEffect" => EffectName(shoot_effect),
    "smokeEffect" => EffectName(smoke_effect),
    "receiveEffect" => EffectName(receive_effect),
    "shootSound" => SoundName(shoot_sound),
    "receiveSound" => SoundName(receive_sound),
    "shootSoundVolume" => F32(shoot_sound_volume),
    "shake" => F32(shake),
);
inherited_fields!(NuclearReactor, generator,
    "timerFuel" => Usize(timer_fuel),
    "lightColor" => Color(light_color),
    "coolColor" => Color(cool_color),
    "hotColor" => Color(hot_color),
    "itemDuration" => F32(item_duration),
    "heating" => F32(heating),
    "heatOutput" => F32(heat_output),
    "heatWarmupRate" => F32(heat_warmup_rate),
    "heatConsumeRate" => F32(heat_consume_rate),
    "ambientCooldownTime" => F32(ambient_cooldown_time),
    "smokeThreshold" => F32(smoke_threshold),
    "flashThreshold" => F32(flash_threshold),
    "coolantPower" => F32(coolant_power),
    "fuelItem" => Content(fuel_item, ContentType::Item),
);
inherited_fields!(ImpactReactor, generator,
    "timerUse" => Usize(timer_use),
    "warmupSpeed" => F32(warmup_speed),
    "itemDuration" => F32(item_duration),
);
inherited_fields!(VariableReactor, generator,
    "lightsRegion" => Text(lights_region),
    "maxHeat" => F32(max_heat),
    "unstableSpeed" => F32(unstable_speed),
    "warmupSpeed" => F32(warmup_speed),
    "effect" => EffectName(effect),
    "effectChance" => F32(effect_chance),
    "effectColor" => Color(effect_color),
    "flashThreshold" => F32(flash_threshold),
    "flashAlpha" => F32(flash_alpha),
    "flashSpeed" => F32(flash_speed),
    "flashColor1" => Color(flash_color1),
    "flashColor2" => Color(flash_color2),
);
root_fields!(StackConveyor,
    "glowAlpha" => F32(glow_alpha),
    "glowColor" => Color(glow_color),
    "baseEfficiency" => F32(base_efficiency),
    "speed" => F32(speed),
    "outputRouter" => Bool(output_router),
    "recharge" => F32(recharge),
    "loadEffect" => EffectName(load_effect),
    "unloadEffect" => EffectName(unload_effect),
);
root_fields!(LaunchPad,
    "launchTime" => F32(launch_time),
    "launchSoundPitchRand" => F32(launch_sound_pitch_rand),
    "launchSound" => SoundName(launch_sound),
    "lightColor" => Color(light_color),
    "acceptMultipleItems" => Bool(accept_multiple_items),
    "lightStep" => F32(light_step),
    "lightSteps" => I32(light_steps),
    "liquidPad" => F32(liquid_pad),
    "drawLiquid" => OptionalContent(draw_liquid, ContentType::Liquid),
    "bottomColor" => Color(bottom_color),
);
root_fields!(Junction, "speed" => F32(speed), "displayedSpeed" => F32(displayed_speed), "capacity" => Usize(capacity));
root_fields!(OverflowGate, "speed" => F32(speed), "invert" => Bool(invert));
root_fields!(Sorter, "invert" => Bool(invert));
root_fields!(DirectionBridge, "range" => I32(range));
inherited_fields!(DuctBridge, bridge, "speed" => F32(speed));
inherited_fields!(DirectionLiquidBridge, bridge,
    "timerFlow" => I32(timer_flow),
    "speed" => F32(speed), "liquidPadding" => F32(liquid_padding),
);
root_fields!(ItemBridge,
    "timerCheckMoved" => I32(timer_check_moved),
    "range" => I32(range),
    "transportTime" => F32(transport_time),
    "fadeIn" => Bool(fade_in),
    "moveArrows" => Bool(move_arrows),
    "pulse" => Bool(pulse),
    "linkSameType" => Bool(link_same_type),
    "arrowSpacing" => F32(arrow_spacing),
    "arrowOffset" => F32(arrow_offset),
    "arrowPeriod" => F32(arrow_period),
    "arrowTimeScl" => F32(arrow_time_scale),
    "bridgeWidth" => F32(bridge_width),
    "noAcceptDisabled" => Bool(no_accept_disabled),
);
inherited_fields!(BufferedItemBridge, bridge,
    "timerAccept" => I32(timer_accept),
    "speed" => F32(speed), "displayedSpeed" => F32(displayed_speed),
    "bufferCapacity" => Usize(buffer_capacity),
);
inherited_fields!(LiquidBridge, bridge,);
root_fields!(Duct,
    "speed" => F32(speed),
    "armored" => Bool(armored),
    "bridgeReplacement" => OptionalBlock(bridge_replacement),
    "junctionReplacement" => OptionalBlock(junction_replacement),
);
root_fields!(DuctJunction, "speed" => F32(speed), "transparentColor" => Color(transparent_color));
root_fields!(DuctRouter, "speed" => F32(speed));
inherited_fields!(StackRouter, router,
    "baseEfficiency" => F32(base_efficiency),
    "glowAlpha" => F32(glow_alpha),
    "glowColor" => Color(glow_color),
);
root_fields!(OverflowDuct, "speed" => F32(speed), "invert" => Bool(invert));
root_fields!(Unloader, "speed" => F32(speed), "allowCoreUnload" => Bool(allow_core_unload));
root_fields!(DirectionalUnloader, "speed" => F32(speed), "allowCoreUnload" => Bool(allow_core_unload));
root_fields!(Conduit,
    "timerFlow" => I32(timer_flow),
    "padCorners" => Bool(pad_corners), "leaks" => Bool(leaks), "botColor" => Color(bottom_color),
    "junctionReplacement" => OptionalBlock(junction_replacement),
    "bridgeReplacement" => OptionalBlock(bridge_replacement),
    "rotBridgeReplacement" => OptionalBlock(rot_bridge_replacement),
);
root_fields!(LiquidRouter, "liquidPadding" => F32(liquid_padding));
root_fields!(StorageBlock, "coreMerge" => Bool(core_merge));
inherited_fields!(CoreBlock, storage,
    "isFirstTier" => Bool(is_first_tier),
    "allowSpawn" => Bool(allow_spawn),
    "unitType" => Content(unit_type, ContentType::Unit),
    "requiresCoreZone" => Bool(requires_core_zone),
    "incinerateNonBuildable" => Bool(incinerate_non_buildable),
    "thrusterLength" => F32(thruster_length),
    "thrusterOffset" => F32(thruster_offset),
    "landDuration" => F32(land_duration),
    "landMusic" => OptionalText(land_music),
    "launchSoundVolume" => F32(launch_sound_volume),
    "landSoundVolume" => F32(land_sound_volume),
    "launchSound" => SoundName(launch_sound),
    "landSound" => SoundName(land_sound),
    "launchEffect" => EffectName(launch_effect),
    "landZoomInterp" => InterpValue(land_zoom_interp),
    "landZoomFrom" => F32(land_zoom_from),
    "landZoomTo" => F32(land_zoom_to),
    "captureInvicibility" => F32(capture_invincibility),
);
root_fields!(PowerNode,
    "laserRange" => F32(laser_range),
    "maxNodes" => I32(max_nodes),
    "autolink" => Bool(autolink),
    "drawRange" => Bool(draw_range),
    "sameBlockConnection" => Bool(same_block_connection),
    "laserScale" => F32(laser_scale),
    "useLod" => Bool(use_lod),
    "powerLayer" => F32(power_layer),
    "laserColor1" => Color(laser_color1),
    "laserColor2" => Color(laser_color2),
);
inherited_fields!(crate::world::blocks::power::long_power_node::LongPowerNode, node,
    "glowColor" => Color(glow_color),
    "glowScl" => F32(glow_scl),
    "glowMag" => F32(glow_mag),
);
root_fields!(crate::world::blocks::power::BeamNode,
    "laser" => Text(laser),
    "laserEnd" => Text(laser_end),
    "range" => I32(range),
    "laserColor1" => Color(laser_color1),
    "laserColor2" => Color(laser_color2),
    "pulseScl" => F32(pulse_scl),
    "pulseMag" => F32(pulse_mag),
    "laserWidth" => F32(laser_width),
);
root_fields!(Battery,
    "emptyLightColor" => Color(empty_light_color), "fullLightColor" => Color(full_light_color),
);
root_fields!(PowerGenerator,
    "powerProduction" => F32(power_production),
    "explosionRadius" => I32(explosion_radius),
    "explosionDamage" => I32(explosion_damage),
    "explodeSound" => SoundName(explode_sound),
    "explodeEffect" => EffectName(explode_effect),
    "explosionPuddles" => I32(explosion_puddles),
    "explosionPuddleRange" => F32(explosion_puddle_range),
    "explosionPuddleAmount" => F32(explosion_puddle_amount),
    "explosionPuddleLiquid" => OptionalContent(explosion_puddle_liquid, ContentType::Liquid),
    "explosionMinWarmup" => F32(explosion_min_warmup),
    "explosionShake" => F32(explosion_shake),
    "explosionShakeDuration" => F32(explosion_shake_duration),
    "explosionBreaksProps" => Bool(explosion_breaks_props),
    "explosionScorchSize" => I32(explosion_scorch_size),
    "explosionIgnitionChance" => F32(explosion_ignition_chance),
    "explosionScaleIgnitionChance" => Bool(explosion_scale_ignition_chance),
    "explosionSpeed" => F32(explosion_speed),
    "explosionFireballs" => I32(explosion_fireballs),
);
inherited_fields!(SolarGenerator, generator,);
inherited_fields!(ThermalGenerator, generator,
    "attribute" => AttributeId(attribute),
    "outputLiquid" => OptionalLiquidStack(output_liquid),
    "generateEffect" => EffectName(generate_effect),
    "effectChance" => F32(effect_chance),
    "minEfficiency" => F32(min_efficiency),
    "displayEfficiencyScale" => F32(display_efficiency_scale),
    "displayEfficiency" => Bool(display_efficiency),
);
inherited_fields!(ConsumeGenerator, generator,
    "outputLiquid" => OptionalLiquidStack(output_liquid),
    "generateEffect" => EffectName(generate_effect),
    "consumeEffect" => EffectName(consume_effect),
    "itemDuration" => F32(item_duration),
    "warmupSpeed" => F32(warmup_speed),
    "effectChance" => F32(effect_chance),
    "generateEffectRange" => F32(generate_effect_range),
    "baseLightRadius" => F32(base_light_radius),
    "explodeOnFull" => Bool(explode_on_full),
    "filterItem" => Consumer(filter_item, "ConsumeItemFilter"),
    "filterLiquid" => Consumer(filter_liquid, "ConsumeLiquidFilter"),
    "itemDurationMultipliers" => ContentFloatMap(item_duration_multipliers, ContentType::Item),
);
inherited_fields!(crate::world::blocks::power::HeaterGenerator, consumer,
    "heatOutput" => F32(heat_output),
    "warmupRate" => F32(warmup_rate),
);

impl BlockPatch for LogisticsBlock {
    fn block_field<'a>(
        &'a mut self,
        canonical: &'a mut Block,
        name: &str,
    ) -> Result<Field<'a>, String> {
        if super::block_content::logistics::is_render_field(self.kind(), name)
            || matches!(
                (&*self, name),
                (Self::Accelerator(_), "arrowRegion" | "selectArrowRegion")
                    | (Self::LandingPad(_), "podRegion")
                    | (Self::LaunchPad(_), "lightRegion" | "podRegion" | "previewRegion")
                    | (Self::Core(_), "thruster1" | "thruster2")
                    | (Self::Unloader(_), "centerRegion")
                    | (Self::PowerNode(_) | Self::LongPowerNode(_) | Self::PowerSource(_), "laser" | "laserEnd")
                    | (Self::LongPowerNode(_), "glow")
                    | (Self::PowerDiode(_), "arrow")
                    | (Self::NuclearReactor(_), "topRegion" | "lightsRegion")
            )
        {
            return Err(format!("Unmapped {:?} texture field '{name}'", self.kind()));
        }
        if name == "generationType" && self.power_generator_mut().is_some() {
            return Err("Unmapped PowerGenerator field 'generationType'".into());
        }
        if name == "lastBuild" {
            let bridge = match self {
                Self::ItemBridge(bridge) => bridge,
                Self::BufferedItemBridge(config) => &mut config.bridge,
                Self::LiquidBridge(config) => &mut config.bridge,
                _ => return canonical.field(name),
            };
            return Ok(Field::Meta(super::patch_meta::MetaField::LastBridge(
                &mut bridge.last_build,
            )));
        }
        if name == "drawer" {
            if let Self::Battery(battery) = self {
                return Ok(Field::Draw(super::patch_draw::DrawField::OptionalDrawer(
                    &mut battery.drawer,
                    canonical,
                )));
            }
            return match self.power_generator_mut() {
                Some(generator) => Ok(Field::drawer(&mut generator.drawer, canonical)),
                None => canonical.field(name),
            };
        }
        match self {
            Self::ItemSource(v) => v.block_field(canonical, name),
            Self::ItemVoid(v) => v.block_field(canonical, name),
            Self::LiquidSource(v) => v.block_field(canonical, name),
            Self::LiquidVoid(v) => v.block_field(canonical, name),
            Self::DirectionBridge(v) => v.block_field(canonical, name),
            Self::DuctBridge(v) => v.block_field(canonical, name),
            Self::DirectionLiquidBridge(v) => v.block_field(canonical, name),
            Self::ItemBridge(v) => v.block_field(canonical, name),
            Self::BufferedItemBridge(v) => v.block_field(canonical, name),
            Self::LiquidBridge(v) => v.block_field(canonical, name),
            Self::Conveyor(v) | Self::ArmoredConveyor(v) => v.block_field(canonical, name),
            Self::Router(v) => v.block_field(canonical, name),
            Self::Junction(v) => v.block_field(canonical, name),
            Self::OverflowGate(v) => v.block_field(canonical, name),
            Self::Sorter(v) => v.block_field(canonical, name),
            Self::Conduit(v) | Self::ArmoredConduit(v) => v.block_field(canonical, name),
            Self::LiquidRouter(v) => v.block_field(canonical, name),
            Self::LiquidBlock | Self::LiquidJunction => canonical.field(name),
            Self::Storage(v) => v.block_field(canonical, name),
            Self::Core(v) => v.block_field(canonical, name),
            Self::PowerNode(v) => v.block_field(canonical, name),
            Self::LongPowerNode(v) => v.block_field(canonical, name),
            Self::PowerSource(v) => v.block_field(canonical, name),
            Self::PowerVoid(v) => v.block_field(canonical, name),
            Self::BeamNode(v) => v.block_field(canonical, name),
            Self::PowerDiode(_) => canonical.field(name),
            Self::Battery(v) => v.block_field(canonical, name),
            Self::PowerGenerator(v) => v.block_field(canonical, name),
            Self::SolarGenerator(v) => v.block_field(canonical, name),
            Self::ThermalGenerator(v) => v.block_field(canonical, name),
            Self::ConsumeGenerator(v) => v.block_field(canonical, name),
            Self::HeaterGenerator(v) => v.block_field(canonical, name),
            Self::Duct(v) => v.block_field(canonical, name),
            Self::DuctJunction(v) => v.block_field(canonical, name),
            Self::DuctRouter(v) => v.block_field(canonical, name),
            Self::StackRouter(v) => v.block_field(canonical, name),
            Self::LaunchPad(v) => v.block_field(canonical, name),
            Self::LandingPad(v) => v.block_field(canonical, name),
            Self::Accelerator(v) => v.block_field(canonical, name),
            Self::StackConveyor(v) => v.block_field(canonical, name),
            Self::NuclearReactor(v) => v.block_field(canonical, name),
            Self::ImpactReactor(v) => v.block_field(canonical, name),
            Self::VariableReactor(v) => v.block_field(canonical, name),
            Self::MassDriver(v) => v.block_field(canonical, name),
            Self::OverflowDuct(v) => v.block_field(canonical, name),
            Self::Unloader(v) => v.block_field(canonical, name),
            Self::DirectionalUnloader(v) => v.block_field(canonical, name),
        }
    }
}
