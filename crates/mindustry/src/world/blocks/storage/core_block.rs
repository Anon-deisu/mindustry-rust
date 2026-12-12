// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java

use super::StorageBlock;
use crate::{
    TeamId,
    arc::math::{Interp, Vec2},
    world::{Block, command_building::CommandPositionRef, meta::BlockFlag},
};
use std::cell::RefCell;
use std::io::{self, Read, Write};

/// Built-in cores are constructed before the client creates Musics.land.
#[derive(Debug, Clone, Copy)]
pub enum LandingMusic {
    Land,
    Bound(crate::audio::MusicId),
}

/// Core-specific simulation configuration.
#[derive(Debug, Clone)]
pub struct CoreBlock {
    pub storage: StorageBlock,
    pub is_first_tier: bool,
    pub allow_spawn: bool,
    pub unit_type: crate::ctype::ContentRef,
    pub requires_core_zone: bool,
    pub incinerate_non_buildable: bool,
    pub thruster_length: f32,
    pub thruster_offset: f32,
    pub(crate) declared_thrusters: Vec<String>,
    pub land_duration: f32,
    pub launch_sound: String,
    pub land_sound: String,
    pub land_music: Option<LandingMusic>,
    pub launch_sound_volume: f32,
    pub land_sound_volume: f32,
    pub launch_effect: String,
    pub land_zoom_interp: Interp,
    pub land_zoom_from: f32,
    pub land_zoom_to: f32,
    pub capture_invincibility: f32,
}

impl CoreBlock {
    pub fn new(unit_type: crate::ctype::ContentRef) -> Self {
        Self {
            storage: StorageBlock::default(),
            is_first_tier: false,
            allow_spawn: true,
            unit_type,
            requires_core_zone: false,
            incinerate_non_buildable: false,
            thruster_length: 3.5,
            thruster_offset: 0.0,
            declared_thrusters: Vec::new(),
            land_duration: 160.0,
            launch_sound: "coreLaunch".into(),
            land_sound: "coreLand".into(),
            land_music: Some(LandingMusic::Land),
            launch_sound_volume: 1.0,
            land_sound_volume: 1.0,
            launch_effect: "launch".into(),
            land_zoom_interp: Interp::POW3,
            land_zoom_from: 0.02,
            land_zoom_to: 4.0,
            capture_invincibility: 900.0,
        }
    }
}

impl CoreBlock {
    pub const CLOUD_SCALING: f32 = 1700.0;
    pub const C_FIN_SCL: f32 = -2.0;
    pub const C_FIN_OFFSET: f32 = 0.3;
    pub const C_ALPHA_FIN_OFFSET: f32 = 0.25;
    pub const CLOUD_ALPHA: f32 = 0.81;
    pub const CLOUD_ALPHAS: [f32; 6] = [0.0, 0.5, 1.0, 0.1, 0.0, 0.0];
    pub const THRUSTER_SIZES: [f32; 14] = [
        0.0, 0.0, 0.0, 0.0, 0.3, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0,
    ];
    pub fn can_control_select(
        world: &crate::core::World,
        units: &crate::entities::UnitWorld,
        _core: &crate::world::BuildingRef,
        unit: &crate::entities::UnitRef,
    ) -> bool {
        units.resolve_ref(world, unit, None).is_player()
    }

    pub fn on_control_select(
        world: &mut crate::core::World,
        units: &mut crate::entities::UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        core: &crate::world::BuildingRef,
        unit: &crate::entities::UnitRef,
        controlled_type: Option<&mut Option<crate::ctype::ContentRef>>,
    ) -> io::Result<()> {
        let selected = units.resolve_ref(world, unit, None);
        let crate::entities::units::UnitControllerKind::Player(player) = &selected.controller else {
            return Ok(());
        };
        let building = world.resolve_building_ref(units, core, None);
        let allow_spawn = {
            let definition = world.logistics.definitions[&building.block.object_id()].borrow();
            let crate::world::blocks::distribution::runtime::LogisticsBlock::Core(config) =
                &*definition
            else {
                unreachable!("CoreBuild.onControlSelect requires its CoreBlock definition")
            };
            config.allow_spawn
        };
        if !allow_spawn {
            return Ok(());
        }
        let player = player.clone();
        let actor = frame.players.resolve_handle(&player);
        let (x, y) = (actor.x, actor.y);
        frame.emit_position_effect(world, "spawn", x, y, 0.0, crate::arc::graphics::Color::WHITE);
        if frame.services.net.client()
            && frame.services.local_player_id.is_some_and(|id| {
                frame.players.player(id).reference.ptr_eq(&player)
            })
        {
            *controlled_type.unwrap() = None;
        }
        frame.set_player_unit(world, units, combat, &player, None)?;
        frame.players.resolve_handle_mut(&player).death_timer =
            crate::entities::comp::Player::DEATH_DELAY + 1.0;
        Self::request_spawn(world, units, combat, frame, core, &player)
    }

    pub fn request_spawn(
        world: &mut crate::core::World,
        units: &mut crate::entities::UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        core: &crate::world::BuildingRef,
        player: &crate::entities::entity_pool::EntityHandle,
    ) -> io::Result<()> {
        use crate::net::{rpc::RpcPacket, rpc_schema::RpcId};
        let position = {
            let building = world.resolve_building_ref(units, core, None);
            let definition = world.logistics.definitions[&building.block.object_id()].borrow();
            let crate::world::blocks::distribution::runtime::LogisticsBlock::Core(config) =
                &*definition
            else {
                unreachable!("CoreBuild.requestSpawn requires its CoreBlock definition")
            };
            if !units.resolve_unit_type(&config.unit_type).supports_env(frame.state.rules.borrow().env)
                || !config.allow_spawn
            {
                return Ok(());
            }
            building.tile
        };
        if frame.services.net.invokes_locally(RpcId::PlayerSpawn) {
            Self::player_spawn(world, units, combat, frame, Some(position), Some(player))?;
        }
        if frame.services.net.transmits(RpcId::PlayerSpawn) {
            frame.services.net.send_rpc(&RpcPacket::new(RpcId::PlayerSpawn, |output| {
                output.write_i32(position)?;
                output.write_i32(player.id())
            })?)?;
        }
        Ok(())
    }

    /// The local CoreBlock.playerSpawn body, including its nullable RPC arguments.
    pub fn player_spawn(
        world: &mut crate::core::World,
        units: &mut crate::entities::UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        position: Option<crate::TilePosition>,
        player: Option<&crate::entities::entity_pool::EntityHandle>,
    ) -> io::Result<()> {
        let (Some(position), Some(player)) = (position, player) else {
            return Ok(());
        };
        let Some(building) = world.build_at(position) else {
            return Ok(());
        };
        let Some(definition) =
            world.logistics.definitions.get(&building.block.object_id())
        else {
            return Ok(());
        };
        let unit_type = {
            let definition = definition.borrow();
            let crate::world::blocks::distribution::runtime::LogisticsBlock::Core(config) =
                &*definition
            else {
                return Ok(());
            };
            config.unit_type.clone()
        };
        let spawn_type = unit_type;
        let (team, x, y) = (building.team, building.x, building.y);
        if building.was_visible {
            frame.emit_position_effect(world, "spawn", x, y, 0.0, crate::arc::graphics::Color::WHITE);
        }
        let player_body = frame.players.resolve_handle_mut(player);
        player_body.x = x;
        player_body.y = y;
        if !frame.services.net.client() {
            let mut detached = units.create_detached_ref(
                &spawn_type, team, &frame.state.rules.borrow(), world,
            )?;
            for reference in &detached.unit.mounts {
                let weapon = reference.borrow().weapon.clone();
                reference.borrow_mut().reload = weapon.borrow().reload;
            }
            detached.unit.x = x;
            detached.unit.y = y;
            detached.unit.rotation = 90.0;
            detached.unit.impulse(Vec2::new(0.0, 3.0));
            detached.unit.spawned_by_core = true;
            // UnitComp.controller assigns the player before calling PlayerComp.unit.
            // Consequently PlayerComp.unit does not save the discarded AI's command.
            detached.unit.controller = crate::entities::units::UnitControllerKind::Player(player.clone());
            let reference = detached.unit.unit_ref();
            drop(detached.controller);
            units.retain_removed_with_controller(detached.unit, None);
            frame.set_player_unit(world, units, combat, player, Some(reference.clone()))?;
            units.add_retained(
                &reference,
                &mut crate::entities::unit_creation::UnitCreateContext { world, frame },
            )?;
        }
        if frame.state.is_campaign()
            && frame.services.local_player_id.is_some_and(|id| {
                frame.players.player(id).reference.ptr_eq(player)
            })
        {
            let mut event = None;
            units.resolve_unit_type(&spawn_type).unlock(&mut crate::ctype::RuntimeUnlockContext {
                state: frame.state,
                network_client: frame.services.net.client(),
                settings: frame.services.settings,
                unlocked_event: |content| {
                    event = Some(crate::game::event_type::UnlockEvent::new(content));
                },
            });
            if let Some(mut event) = event {
                frame.fire_combat_event(world, units, combat, &mut event, None, None, None)?;
            }
        }
        Ok(())
    }
    pub fn apply(&self, block: &mut Block) {
        self.storage.apply(block);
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
        block.destroy_sound = "explosionCore".into();
        block.destroy_sound_volume = 1.6;
    }

    pub(crate) fn init(
        &self,
        block: &mut Block,
        items: &crate::type_::ItemStore,
        liquids: &crate::type_::LiquidStore,
    ) {
        // Block.init derives the light clip and fog flag from these values.
        block.light_radius = 30.0 + 20.0 * block.size as f32;
        block.fog_radius = block.fog_radius.max((block.light_radius / 8.0 * 3.0) as i32 + 13);
        block.emit_light = true;
        block.initialize_content(items, liquids, false);
    }

    pub(crate) fn post_init(&self, block: &Block, units: &mut crate::entities::UnitWorld) {
        let unit = units.resolve_unit_type_mut(&self.unit_type);
        unit.shown_planets.extend(block.shown_planets.iter().copied());
    }

    pub(crate) fn load_regions(&mut self, atlas: &dyn crate::graphics::draw::RegionSource) {
        // @Load replaces explicit regions. CoreRegions::load resolves the current team
        // and both block-name suffixes from the active atlas when drawing.
        for name in self.declared_thrusters.drain(..) {
            if !atlas.is_found(&atlas.region(&name)) {
                eprintln!("Sprite not found: '{name}'");
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct CoreBuild {
    pub storage_capacity: i32,
    pub no_effect: bool,
    pub last_damage: TeamId,
    pub iframes: f32,
    pub thruster_time: f32,
    pub command_position: Option<CommandPositionRef>,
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
    pub fn command(&mut self, target: &CommandPositionRef) {
        self.command_position = Some(target.clone());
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
        let (x, y) = self.command_position.as_ref().map_or(
            (f32::from_bits(0x7fc00000), f32::from_bits(0x7fc00000)),
            |position| {
                let position = position.borrow();
                (position.x, position.y)
            },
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
                Some(CommandPositionRef::new(RefCell::new(Vec2::new(x, y))))
            };
        }
        Ok(())
    }
}
