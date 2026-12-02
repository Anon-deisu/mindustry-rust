// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java

use super::StorageBlock;
use crate::{
    ContentId, TeamId,
    arc::math::Vec2,
    world::{Block, meta::BlockFlag},
};
use std::io::{self, Read, Write};

/// Core-specific simulation configuration. Launch visuals and player-spawn
/// integration are separate portions of the upstream class still to migrate.
#[derive(Debug, Clone)]
pub struct CoreBlock {
    pub is_first_tier: bool,
    pub allow_spawn: bool,
    pub unit_type: ContentId,
    pub requires_core_zone: bool,
    pub incinerate_non_buildable: bool,
    pub thruster_length: f32,
    pub thruster_offset: f32,
    pub land_duration: f32,
    pub land_zoom_from: f32,
    pub land_zoom_to: f32,
    pub capture_invincibility: f32,
}

impl Default for CoreBlock {
    fn default() -> Self {
        Self {
            is_first_tier: false,
            allow_spawn: true,
            unit_type: crate::content::UnitTypes::ALPHA,
            requires_core_zone: false,
            incinerate_non_buildable: false,
            thruster_length: 3.5,
            thruster_offset: 0.0,
            land_duration: 160.0,
            land_zoom_from: 0.02,
            land_zoom_to: 4.0,
            capture_invincibility: 900.0,
        }
    }
}

impl CoreBlock {
    pub fn request_spawn(
        world: &mut crate::core::World,
        position: crate::TilePosition,
        units: &mut crate::entities::UnitWorld,
        player: &mut crate::entities::comp::player_comp::Player,
        rules: &crate::game::Rules,
        campaign: bool,
    ) -> Option<crate::EntityId> {
        let building = world.build_at(position)?;
        let crate::world::blocks::distribution::runtime::LogisticsBlock::Core(config) =
            world.logistics.definitions.get(&building.block)?
        else {
            return None;
        };
        if !config.allow_spawn || !units.unit_type(config.unit_type).supports_env(rules.env) {
            return None;
        }
        if units.network_client {
            world
                .logistics
                .core_spawn_events
                .push(CoreSpawnEvent::Request {
                    core: position,
                    player: player.id,
                });
            return None;
        }
        Self::player_spawn(world, position, units, player, rules, campaign)
    }

    /// Server/local implementation of CoreBlock.playerSpawn. The unit is placed
    /// in the canonical UnitWorld and controlled through Player's real handle.
    pub fn player_spawn(
        world: &mut crate::core::World,
        position: crate::TilePosition,
        units: &mut crate::entities::UnitWorld,
        player: &mut crate::entities::comp::player_comp::Player,
        rules: &crate::game::Rules,
        campaign: bool,
    ) -> Option<crate::EntityId> {
        let building = world.build_at(position)?;
        let crate::world::blocks::distribution::runtime::LogisticsBlock::Core(config) =
            world.logistics.definitions.get(&building.block)?
        else {
            return None;
        };
        let (type_id, team, x, y, visible) = (
            config.unit_type,
            building.team,
            building.x,
            building.y,
            building.was_visible,
        );
        player.x = x;
        player.y = y;
        if visible {
            world
                .logistics
                .core_spawn_events
                .push(CoreSpawnEvent::Effect { x, y });
        }
        let id = if !units.network_client {
            let mut unit = units.create_detached_with_rng(type_id, team, &mut world.rng);
            for mount in &mut unit.mounts {
                mount.reload = units.unit_type(type_id).weapons[mount.weapon_index].reload;
            }
            unit.x = x;
            unit.y = y;
            unit.rotation = 90.0;
            unit.impulse(Vec2::new(0.0, 3.0));
            unit.spawned_by_core = true;
            let id = units.add(unit);
            player.set_unit(Some(id), units, rules);
            Some(id)
        } else {
            None
        };
        if campaign && player.local {
            world
                .logistics
                .core_spawn_events
                .push(CoreSpawnEvent::UnlockUnit(type_id));
        }
        id
    }
    pub fn apply(&self, block: &mut Block) {
        StorageBlock::default().apply(block);
        block.solid = true;
        block.update = true;
        block.has_items = true;
        block.always_allow_deposit = true;
        block.priority = 2.0;
        block.flags = vec![BlockFlag::Core];
        block.unit_cap_modifier = 10;
        block.sync = false;
        block.draw_disabled = false;
        block.can_overdrive = false;
        block.commandable = true;
        block.env_enabled |= 2;
        block.draw_cached = false;
        block.draw_dynamic = true;
        block.allowed_in_payloads = false;
        block.replaceable = false;
        block.destroy_sound_volume = 1.6;
    }
}

#[derive(Clone, Debug)]
pub enum CoreSpawnEvent {
    Request {
        core: crate::TilePosition,
        player: crate::EntityId,
    },
    Effect {
        x: f32,
        y: f32,
    },
    UnlockUnit(ContentId),
}

#[derive(Debug, Clone)]
pub struct CoreBuild {
    pub storage_capacity: i32,
    pub no_effect: bool,
    pub last_damage: TeamId,
    pub iframes: f32,
    pub thruster_time: f32,
    pub command_position: Option<Vec2>,
    pub cloud_seed: f32,
    pub land_particle_timer: f32,
}

impl CoreBuild {
    pub const VERSION: u8 = 1;
    pub fn new(storage_capacity: i32) -> Self {
        Self {
            storage_capacity,
            no_effect: false,
            last_damage: 0,
            iframes: -1.0,
            thruster_time: 0.0,
            command_position: None,
            cloud_seed: 0.0,
            land_particle_timer: 0.0,
        }
    }
    pub fn update(&mut self, delta: f32) {
        self.iframes -= delta;
        self.thruster_time -= delta / 90.0;
    }
    pub fn is_commandable(team: TeamId, default_team: TeamId, editor: bool) -> bool {
        team != default_team && editor
    }
    pub fn command(&mut self, target: Vec2) {
        self.command_position = Some(target);
    }
    pub fn can_unload(unloadable: bool, allow_core_unloaders: bool) -> bool {
        unloadable && allow_core_unloaders
    }
    pub fn maximum_accepted(&self, core_incinerates: bool) -> i32 {
        if core_incinerates {
            i32::MAX / 2
        } else {
            self.storage_capacity
        }
    }
    pub fn accept_item(&self, current: i32, core_incinerates: bool) -> bool {
        core_incinerates || current < self.maximum_accepted(core_incinerates)
    }
    pub fn stack_amount(&self, current: i32, amount: i32, incinerate: bool) -> i32 {
        if incinerate {
            0
        } else {
            amount.min(self.storage_capacity - current)
        }
    }
    pub fn write(&self, output: &mut impl Write) -> io::Result<()> {
        let (x, y) = self.command_position.map_or(
            (f32::from_bits(0x7fc00000), f32::from_bits(0x7fc00000)),
            |position| (position.x, position.y),
        );
        output.write_all(&x.to_be_bytes())?;
        output.write_all(&y.to_be_bytes())
    }
    pub fn read(&mut self, input: &mut impl Read, revision: u8) -> io::Result<()> {
        if revision >= 1 {
            let mut bytes = [0; 8];
            input.read_exact(&mut bytes)?;
            let x = f32::from_be_bytes(bytes[..4].try_into().unwrap());
            let y = f32::from_be_bytes(bytes[4..].try_into().unwrap());
            self.command_position = if x.is_nan() || y.is_nan() {
                None
            } else {
                Some(Vec2::new(x, y))
            };
        }
        Ok(())
    }
}
