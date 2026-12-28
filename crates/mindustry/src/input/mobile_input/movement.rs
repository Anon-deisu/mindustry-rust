// Source: core/src/mindustry/input/MobileInput.java (checkTargets, longPress, updateMovement)
// Source: core/src/mindustry/input/InputHandler.java (tryDropPayload)
// Source: core/src/mindustry/entities/comp/PayloadComp.java (canDropPayload)
use super::{MobileContext, MobileInput};
use crate::{
    ai::types::AiContext,
    arc::math::{Angles, Mathf, Rect, Vec2, geom::Geometry},
    core::World,
    entities::{Unit, UnitRef, UnitWorld, predict::Predict, units::WeaponTargetRef},
    game::team::DERELICT,
    io::player_serialization,
    net::{payload_calls, rpc::RpcPacket, rpc_schema::RpcId},
    type_::{UnitEntityKind, UnitType},
    world::{
        BuildingRef,
        blocks::{
            control_block::ControlBlock, distribution::runtime::LogisticsState, payloads::Payload,
        },
        build::Build,
    },
};
use std::io;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MobileTarget {
    Unit(UnitRef),
    Building(BuildingRef),
}

#[derive(Clone, Debug)]
pub enum PayloadTarget {
    Unit(UnitRef),
    Building(BuildingRef),
    Position(Vec2),
}

impl MobileTarget {
    fn weapon_target(&self) -> WeaponTargetRef {
        match self {
            Self::Unit(unit) => WeaponTargetRef::Unit(unit.clone()),
            Self::Building(build) => WeaponTargetRef::Building(build.clone()),
        }
    }

    fn valid(&self, view: &AiContext<'_>, unit: &Unit, ty: &UnitType) -> bool {
        if ty.can_heal
            && let Self::Building(reference) = self
        {
            let building = view.world.resolve_building_ref(view.units, reference, None);
            if building.team == unit.team {
                return view.world.building_is_valid(building)
                    && building.damaged()
                    && unit.within(building.x, building.y, ty.range);
            }
        }
        !view.invalid(
            Some(&self.weapon_target()),
            unit.team,
            unit.x,
            unit.y,
            ty.range,
        )
    }
}

impl MobileContext<'_, '_, '_> {
    fn targeting(&self, delta: f32) -> AiContext<'_> {
        AiContext {
            world: self.world,
            units: self.units,
            state: self.frame.state,
            paths: self.frame.paths,
            combat: self.combat,
            fog: self.frame.fog,
            spawns: self.frame.spawner.get_spawns(),
            avoidance: self.units.ai.avoidance.visible_avoidance(),
            time: self.world.time,
            delta,
        }
    }
}

impl MobileInput {
    pub fn target_position(&self, world: &World, units: &UnitWorld) -> Option<Vec2> {
        Some(match self.target.as_ref()? {
            MobileTarget::Unit(reference) => {
                let unit = units.resolve_ref(world, reference, None);
                Vec2::new(unit.x, unit.y)
            }
            MobileTarget::Building(reference) => {
                let build = world.resolve_building_ref(units, reference, None);
                Vec2::new(build.x, build.y)
            }
        })
    }

    pub(super) fn check_targets(&mut self, ctx: &mut MobileContext<'_, '_, '_>, point: Vec2) {
        let player = ctx.frame.players.resolve_handle(ctx.player);
        if player.dead(ctx.world, ctx.units) {
            return;
        }
        let ty = ctx
            .units
            .unit_type(player.unit(ctx.world, ctx.units).unwrap().type_id);
        let enemy = ctx.targeting(ctx.units.last_delta).closest_enemy(
            player.team,
            point.x,
            point.y,
            20.0,
            |other, _| !other.dead,
        );
        let target = if ty.can_attack
            && let Some(WeaponTargetRef::Unit(unit)) = enemy
        {
            MobileTarget::Unit(unit)
        } else if let Some(build) = ctx.world.build_world(point.x, point.y)
            && ((ty.can_attack
                && build.team != player.team
                && (build.team != DERELICT || ctx.frame.state.rules.core_capture))
                || (ty.can_heal && build.team == player.team && build.damaged()))
        {
            MobileTarget::Building(build.object_ref())
        } else {
            return;
        };
        player.unit_mut(ctx.world, ctx.units).unwrap().mine_tile = None;
        self.target = Some(target);
    }

    pub(super) fn begin_payload_or_shooting(
        &mut self,
        ctx: &mut MobileContext<'_, '_, '_>,
        point: Vec2,
    ) -> io::Result<()> {
        let player = ctx.frame.players.resolve_handle(ctx.player);
        let unit = player.unit(ctx.world, ctx.units).unwrap();
        if unit.is_payload_carrier() {
            let ty = ctx.units.unit_type(unit.type_id);
            let radius = 8.0;
            let nearby = ctx.units.units_in_rect(
                ctx.world,
                Some(player.team),
                Rect::new(
                    point.x - radius,
                    point.y - radius,
                    radius * 2.0,
                    radius * 2.0,
                ),
            );
            let other = Geometry::find_closest(
                point.x,
                point.y,
                nearby
                    .iter()
                    .map(|other| ctx.units.resolve_ref(ctx.world, other, None)),
                |other| Vec2::new(other.x, other.y),
                |other| {
                    other.within(point.x, point.y, radius + other.hit_size / 2.0)
                        && other.is_valid()
                        && other.is_ai()
                        && other.is_grounded()
                        && ctx
                            .units
                            .can_pickup_unit_payload(ctx.world, unit, ty, other)
                        && other.within(point.x, point.y, other.hit_size + 8.0)
                },
            );
            if let Some(other) = other {
                self.payload_target = Some(PayloadTarget::Unit(other.unit_ref()));
                return Ok(());
            }
            if let Some(build) = ctx.world.build_world(point.x, point.y)
                && build.team == player.team
            {
                if unit
                    .can_pickup_building(ty, ctx.world, build.id)
                    .map_err(io::Error::other)?
                    || ctx
                        .world
                        .building_payload(build.id)
                        .map_err(io::Error::other)?
                        .is_some_and(|payload| unit.can_pickup_payload(ty, payload, ctx.world))
                {
                    self.payload_target = Some(PayloadTarget::Building(build.object_ref()));
                    return Ok(());
                }
            }
            if unit.has_payload() {
                self.payload_target = Some(PayloadTarget::Position(point));
                return Ok(());
            }
        }
        self.manual_shooting = true;
        self.target = None;
        Ok(())
    }

    pub(super) fn update_movement(
        &mut self,
        ctx: &mut MobileContext<'_, '_, '_>,
        cursor_world: Vec2,
        delta: f32,
    ) -> io::Result<()> {
        let player = ctx.frame.players.resolve_handle(ctx.player);
        let unit = player.unit(ctx.world, ctx.units).unwrap();
        let reference = unit.unit_ref();
        let ty = ctx.units.unit_type_ref(unit.type_id);
        let boosted = unit.is_mech && unit.is_flying();
        if ctx.frame.state.is_editor()
            || self
                .target
                .as_ref()
                .is_some_and(|target| !target.valid(&ctx.targeting(delta), unit, &ty))
        {
            self.target = None;
        }

        self.target_pos = ctx.camera.position();
        let speed = unit.speed(&ty, unit.floor_speed_multiplier(&ty, ctx.world));
        let range = if ty.has_weapons() { ty.max_range } else { 0.0 };
        let angle = if ty.omni_movement
            && player.shooting
            && ty.has_weapons()
            && !boosted
            && ty.face_target
        {
            Angles::angle(unit.aim_x - unit.x, unit.aim_y - unit.y)
        } else if unit.actively_building(
            &ty,
            ctx.world,
            &ctx.frame.state.rules,
            ctx.frame.state.is_editor(),
        ) {
            unit.pref_rotation(&ty, ctx.world)
        } else {
            unit.pref_rotation_without_building(&ty)
        };
        ctx.units
            .resolve_ref_mut(ctx.world, &reference, None)
            .look_at(angle, &ty, delta);

        let attract_dst = self.update_payload_target(ctx, &reference, delta)?;
        let player = ctx.frame.players.resolve_handle_mut(ctx.player);
        self.movement
            .set_vec(self.target_pos)
            .sub_xy(player.x, player.y)
            .limit(speed);
        ctx.units
            .with_unit_ref_mut(ctx.world, &reference, |unit, world| {
                self.movement.set_angle(Mathf::slerp(
                    self.movement.angle(),
                    unit.vel.angle(),
                    0.05,
                ));
                if Mathf::within(
                    player.x,
                    player.y,
                    self.target_pos.x,
                    self.target_pos.y,
                    attract_dst,
                ) {
                    self.movement.set_zero();
                    let speed = unit.speed(&ty, unit.floor_speed_multiplier(&ty, world));
                    unit.vel
                        .approach_delta(Vec2::ZERO, speed * ty.accel / 2.0, delta);
                }
                let mut rect = unit.hitbox.hitbox(unit.x, unit.y);
                rect.grow(4.0);
                player.boosting = world
                    .collisions
                    .overlaps_tile(rect, Some(&mut |x, y| world.solid(x, y)))
                    || !unit.within(self.target_pos.x, self.target_pos.y, 85.0);
                unit.move_pref(self.movement, &ty, delta);
            });

        let unit = ctx.units.resolve_ref(ctx.world, &reference, None);
        let state = &*ctx.frame.state;
        let aim = if !unit.actively_building(&ty, ctx.world, &state.rules, state.is_editor())
            && unit.mine_tile.is_none()
            && !state.is_editor()
        {
            let aim = if self.manual_shooting {
                Some(cursor_world)
            } else if let Some(target) = &self.target {
                let target = target
                    .weapon_target()
                    .view(ctx.world, ctx.units, ctx.combat, None);
                Some(if ty.weapons.iter().any(|weapon| weapon.predict_target) {
                    let bullet = &ctx.combat.bullet_types[ty.weapons[0].bullet as usize];
                    Predict::intercept_moving(
                        Vec2::new(unit.x, unit.y),
                        Vec2::new(unit.delta_x, unit.delta_y),
                        target.position,
                        target.delta,
                        Vec2::ZERO,
                        bullet.keep_velocity,
                        bullet.speed,
                        delta,
                    )
                } else {
                    self.movement_scratch = target.position;
                    target.position
                })
            } else {
                // Acquiring a target and shooting it are two different updates.
                if ctx.frame.services.settings.get_bool("autotarget")
                    && should_auto_target(ctx, unit)
                {
                    self.target = auto_target(ctx, unit, &ty, range, delta);
                }
                None
            };
            let player = ctx.frame.players.resolve_handle_mut(ctx.player);
            player.shooting = aim.is_some() && !boosted;
            if let Some(aim) = aim {
                player.mouse_x = aim.x;
                player.mouse_y = aim.y;
            }
            Some(aim.unwrap_or(cursor_world))
        } else {
            None
        };
        let shooting = ctx.frame.players.resolve_handle(ctx.player).shooting && !boosted;
        let unit = ctx.units.resolve_ref_mut(ctx.world, &reference, None);
        if let Some(point) = aim {
            unit.aim(point.x, point.y, &ty, true);
        }
        unit.control_weapons(shooting, shooting, &ty);
        Ok(())
    }
}

fn should_auto_target(ctx: &MobileContext<'_, '_, '_>, unit: &Unit) -> bool {
    if unit.entity_kind == UnitEntityKind::Block
        && let Some(tile) = ctx.units.unit_block_building(&unit.reference)
        && let Some(LogisticsState::Router(router)) = ctx.world.logistics.states.get_ref(&tile)
    {
        return router.should_auto_target();
    }
    true
}

fn auto_target(
    ctx: &MobileContext<'_, '_, '_>,
    unit: &Unit,
    ty: &UnitType,
    range: f32,
    delta: f32,
) -> Option<MobileTarget> {
    if ty.can_attack
        && let Some(target) = ctx.targeting(delta).find_target_filtered(
            unit.team,
            unit.x,
            unit.y,
            range,
            |other, _| other.check_target(ty.target_air, ty.target_ground),
            |_| ty.target_ground && ty.target_buildings_mobile,
        )
    {
        return Some(match target {
            WeaponTargetRef::Unit(unit) => MobileTarget::Unit(unit),
            WeaponTargetRef::Building(build) => MobileTarget::Building(build),
            _ => unreachable!("Units.closestTarget only returns units and buildings"),
        });
    }
    if !ty.can_heal {
        return None;
    }
    let team = ctx.frame.players.resolve_handle(ctx.player).team;
    let damaged = ctx.world.block_indexer.damaged(ctx.world, team);
    Geometry::find_closest(
        unit.x,
        unit.y,
        damaged.iter().map(|id| &ctx.world.buildings[id]),
        |build| Vec2::new(build.x, build.y),
        |_| true,
    )
    .filter(|build| unit.within(build.x, build.y, range))
    .map(|build| MobileTarget::Building(build.object_ref()))
}

impl MobileInput {
    /// A valid payload destination overrides the camera and its 15-unit dead zone,
    /// including the frame that issues the pickup/drop.
    fn update_payload_target(
        &mut self,
        ctx: &mut MobileContext<'_, '_, '_>,
        reference: &UnitRef,
        delta: f32,
    ) -> io::Result<f32> {
        let Some(target) = self.payload_target.take() else {
            return Ok(15.0);
        };
        let unit = ctx.units.resolve_ref(ctx.world, reference, None);
        if !unit.is_payload_carrier() {
            return Ok(15.0);
        }
        self.target_pos = match &target {
            PayloadTarget::Position(pos) => *pos,
            PayloadTarget::Building(build) => {
                let build = ctx.world.resolve_building_ref(ctx.units, build, None);
                if !ctx.world.building_is_valid(build) {
                    return Ok(15.0);
                }
                Vec2::new(build.x, build.y)
            }
            PayloadTarget::Unit(other) => {
                let other = ctx.units.resolve_ref(ctx.world, other, None);
                if !other.is_valid() {
                    return Ok(15.0);
                }
                Vec2::new(other.x, other.y)
            }
        };
        if !unit.within(self.target_pos.x, self.target_pos.y, 3.0 * delta) {
            self.payload_target = Some(target);
            return Ok(0.0);
        }
        match &target {
            PayloadTarget::Position(_) if unit.has_payload() => {
                self.try_drop_payload(ctx, reference)?
            }
            PayloadTarget::Building(build) => {
                let team = ctx.world.resolve_building_ref(ctx.units, build, None).team;
                let unit_team = unit.team;
                if unit.has_payload()
                    && team == ctx.frame.players.resolve_handle(ctx.player).team
                    && accepts_payload(ctx, reference, build)?
                {
                    self.try_drop_payload(ctx, reference)?;
                } else if team == unit_team {
                    request_payload(ctx, target)?;
                }
            }
            PayloadTarget::Unit(other) => {
                let other = ctx.units.resolve_ref(ctx.world, other, None);
                if ctx.units.can_pickup_unit_payload(
                    ctx.world,
                    unit,
                    ctx.units.unit_type(unit.type_id),
                    other,
                ) {
                    request_payload(ctx, target)?;
                }
            }
            PayloadTarget::Position(_) => {}
        }
        Ok(0.0)
    }

    fn try_drop_payload(
        &self,
        ctx: &mut MobileContext<'_, '_, '_>,
        reference: &UnitRef,
    ) -> io::Result<()> {
        let unit = ctx.units.resolve_ref(ctx.world, reference, None);
        let receiver = ctx
            .world
            .build_world(unit.x, unit.y)
            .filter(|build| build.team == unit.team)
            .map(|build| build.object_ref());
        let accepted = if let Some(receiver) = receiver {
            accepts_payload(ctx, reference, &receiver)?
        } else {
            false
        };
        if !accepted {
            let unit = ctx.units.resolve_ref(ctx.world, reference, None);
            let can_drop = match unit.payloads.last().unwrap() {
                Payload::Build(payload) => {
                    let build = &payload.build;
                    let offset = ctx.world.resolve_block(&build.block).offset;
                    let x = World::to_tile(unit.x - offset);
                    let y = World::to_tile(unit.y - offset);
                    ctx.world.tile(x, y).is_some()
                        && Build::valid_place(
                            &ctx.environment().context(ctx.world, ctx.units),
                            &build.block,
                            build.team,
                            x,
                            y,
                            build.rotation,
                            false,
                            true,
                        )
                }
                Payload::Unit(payload) => {
                    let other = &payload.unit;
                    // PayloadComp reads Tmp.v1 from the camera phase; only the
                    // actual drop, not this query, samples a random offset.
                    other.can_pass(
                        World::to_tile(unit.x + self.movement_scratch.x),
                        World::to_tile(unit.y + self.movement_scratch.y),
                        ctx.units.unit_type(other.type_id),
                        ctx.world,
                    ) && ctx.units.count_units_in_square(
                        ctx.world,
                        unit.x,
                        unit.y,
                        other.physic_size(),
                        &[],
                        |nearby| nearby.is_grounded() && nearby.hit_size > 14.0,
                    ) <= 1
                }
            };
            if !can_drop {
                return Ok(());
            }
        }
        let player = ctx.frame.players.resolve_handle(ctx.player);
        let point = Vec2::new(player.x, player.y);
        request_payload(ctx, PayloadTarget::Position(point))
    }
}

fn accepts_payload(
    ctx: &mut MobileContext<'_, '_, '_>,
    reference: &UnitRef,
    build: &BuildingRef,
) -> io::Result<bool> {
    let (mut carrier, occupied) = ctx.units.take_group_unit(reference);
    let index = carrier.payloads.len() - 1;
    // Building.acceptPayload may display a rejection on the actual payload or
    // fire cannotUpgrade, even when the subsequent drop request is suppressed.
    let result = ctx.world.accept_carrier_payload_ref(
        build,
        build,
        &mut carrier,
        index,
        ctx.units,
        ctx.frame,
    );
    ctx.units.restore_updated_unit(carrier, occupied);
    result.map_err(io::Error::other)
}

/// Generated Call order: the server runs the original request body first.
/// Client-originated requests omit the Player field.
fn request_payload(ctx: &mut MobileContext<'_, '_, '_>, request: PayloadTarget) -> io::Result<()> {
    let id = match request {
        PayloadTarget::Unit(_) => RpcId::RequestUnitPayload,
        PayloadTarget::Building(_) => RpcId::RequestBuildPayload,
        PayloadTarget::Position(_) => RpcId::RequestDropPayload,
    };
    if ctx.frame.services.net.invokes_locally(id) {
        let player = ctx.player.id();
        match &request {
            PayloadTarget::Unit(unit) => payload_calls::request_unit_payload(
                ctx.frame,
                ctx.world,
                ctx.units,
                ctx.combat,
                player,
                Some(unit.clone()),
            ),
            PayloadTarget::Building(build) => payload_calls::request_build_payload(
                ctx.frame,
                ctx.world,
                ctx.units,
                ctx.combat,
                player,
                Some(build.clone()),
            ),
            PayloadTarget::Position(point) => payload_calls::request_drop_payload(
                ctx.frame, ctx.world, ctx.units, ctx.combat, player, point.x, point.y,
            ),
        }?;
    }
    if ctx.frame.services.net.transmits(id) {
        let packet = RpcPacket::new(id, |out| {
            if ctx.frame.services.net.server() {
                out.write_i32(ctx.player.id())?;
            }
            match &request {
                PayloadTarget::Unit(unit) => player_serialization::write_unit_reference(
                    out,
                    Some(unit),
                    ctx.world,
                    ctx.units,
                    ctx.frame.services.player_units,
                ),
                PayloadTarget::Building(build) => {
                    out.write_i32(ctx.world.resolve_building_ref(ctx.units, build, None).pos())
                }
                PayloadTarget::Position(point) => {
                    out.write_f32(point.x)?;
                    out.write_f32(point.y)
                }
            }
        })?;
        ctx.frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}

#[cfg(test)]
pub(super) fn with_mobile_context(
    run: impl FnOnce(&mut MobileContext<'_, '_, '_>) -> io::Result<()>,
) -> io::Result<()> {
    use super::{MobileCamera, MobileScene};
    use crate::{
        arc::settings::{SettingValue, Settings},
        content::{Blocks, Bullets, Planets, UnitTypes},
        core::{
            ContentLoader, Logic, State,
            net_server::NetServer,
            runtime_context::{RuntimePlayerUnitResolver, RuntimeServices, UnitFrameContext},
        },
        entities::unit_creation::UnitCreateContext,
        game::{Universe, team::SHARDED},
        graphics::Viewport,
        input::{InputHandler, InputState, KeyBindings},
        net::{Net, administration::Administration},
        service::AchievementContext,
        ui::fragments::block_config_fragment::BlockConfigFragment,
    };

    let mut loader = ContentLoader::new();
    let mut base = loader.create_base_content().unwrap();
    let mut logic = Logic::new(base.world, base.statuses, UnitTypes::NAMES.len());
    Bullets::load(&mut logic.combat);
    let types = UnitTypes::load(&loader.registry, &mut logic.combat, &logic.world.liquids);
    logic.combat.initialize_definitions(|id| {
        let ty = &types.all[id as usize];
        ty.speed * ty.lifetime
    });
    for mut ty in types.all {
        ty.init_gameplay(&mut logic.combat);
        logic.units.unit_types.insert(ty.id, ty.into());
    }
    logic.state.set(State::Playing, |_, _| {});
    logic.state.rules.disable_unit_cap = true;
    logic.world.resize(32, 32);
    for i in 0..32 * 32 {
        logic.world.create_map_tile(i, Blocks::STONE, Blocks::AIR);
    }
    let mut indexer = std::mem::take(&mut logic.world.block_indexer);
    indexer.world_loaded(&logic.world);
    logic.world.block_indexer = indexer;
    let visibility = logic.build_visibility();
    let advanced_launch_pad_unlocked = logic.advanced_launch_pad_unlocked();
    let mut handler = InputHandler::default();
    let mut settings = Settings::new();
    settings.defaults("autotarget", SettingValue::Bool(true));
    let id = logic.players.create();
    let player = logic.players.player_mut(id);
    player.local = true;
    player.team = SHARDED;
    player.x = 80.0;
    player.y = 80.0;
    let handle = player.reference.clone();
    let mut services = RuntimeServices {
        announcements: None,
        announcement_text: None,
        events: Default::default(),
        script_runtime: None,
        script_bundle: None,
        net: &mut Net::default(),
        net_server: &mut NetServer::new(Administration::load(&settings)?, false),
        net_client: None,
        planets: &mut base.planets.all,
        presets: &[],
        universe: &mut Universe::new(&settings, logic.world.items.len()),
        registry: &loader.registry,
        settings: &mut settings,
        service: None,
        achievement: AchievementContext {
            console_shown: false,
            username: "",
        },
        regions: None,
        blocks: None,
        fog_renderer: None,
        minimap: None,
        player_units: &mut RuntimePlayerUnitResolver::new(),
        local_player_id: Some(id),
        command_selection: Some(handler.command_units.clone()),
        headless: true,
        effect_viewport: None,
    };
    let mut frame = UnitFrameContext {
        state: &mut logic.state,
        paths: &mut logic.pathfinder,
        fog: &mut logic.fog,
        players: &mut logic.players,
        effects: &mut logic.effects,
        spawner: &mut logic.spawner,
        unit_physics: &mut logic.physics,
        services: &mut services,
    };
    let unit = logic.units.spawn_ref(
        UnitTypes::ALPHA,
        SHARDED,
        80.0,
        80.0,
        0.0,
        &mut UnitCreateContext {
            world: &mut logic.world,
            frame: &mut frame,
        },
    )?;
    frame.set_player_unit(&mut logic.world, &mut logic.units, &handle, Some(unit))?;
    logic
        .units
        .update_team_index(logic.world.get_quad_bounds(), &[SHARDED]);
    logic.units.update_physics(logic.world.get_quad_bounds());
    run(&mut MobileContext {
        handler: &mut handler,
        player: &handle,
        world: &mut logic.world,
        units: &mut logic.units,
        combat: &mut logic.combat,
        frame: &mut frame,
        input: &InputState::default(),
        bindings: &KeyBindings::new(true),
        visibility: &visibility,
        advanced_launch_pad_unlocked,
        sun_id: Planets::SUN,
        config: &mut BlockConfigFragment::default(),
        unlock_events: &mut Vec::new(),
        scene: MobileScene::default(),
        camera: &mut MobileCamera {
            view: Viewport {
                x: 80.0,
                y: 80.0,
                width: 320.0,
                height: 240.0,
            },
            screen_size: [640.0, 480.0],
            target_scale: 2.0,
            ui_scale: 1.0,
            min_scale: 1.0,
            max_scale: 6.0,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ContentId, TeamId,
        content::{Blocks, UnitTypes},
        entities::{UnitCombatAccess, unit_creation::UnitCreateContext, units::BuildPlan},
        game::team::{CRUX, SHARDED},
        input::{TouchEvent, TouchPhase},
    };

    fn spawn(
        ctx: &mut MobileContext<'_, '_, '_>,
        ty: ContentId,
        team: TeamId,
        x: f32,
    ) -> io::Result<UnitRef> {
        let unit = ctx.units.spawn_ref(
            ty,
            team,
            x,
            80.0,
            0.0,
            &mut UnitCreateContext {
                world: ctx.world,
                frame: ctx.frame,
            },
        )?;
        ctx.units
            .update_team_index(ctx.world.get_quad_bounds(), &[SHARDED, CRUX]);
        ctx.units.update_physics(ctx.world.get_quad_bounds());
        Ok(unit)
    }

    fn control_mega(ctx: &mut MobileContext<'_, '_, '_>) -> io::Result<UnitRef> {
        let carrier = spawn(ctx, UnitTypes::MEGA, SHARDED, 80.0)?;
        ctx.frame
            .set_player_unit(ctx.world, ctx.units, ctx.player, Some(carrier.clone()))?;
        Ok(carrier)
    }

    #[test]
    fn camera_attraction_brakes_nearby_and_solid_tiles_trigger_boost() -> io::Result<()> {
        with_mobile_context(|ctx| {
            let mut mobile = MobileInput::default();
            ctx.camera.view.x = 180.0;
            mobile.update_movement(ctx, Vec2::ZERO, 1.0)?;
            let player = ctx.frame.players.resolve_handle(ctx.player);
            assert!(player.boosting);
            assert!((mobile.movement.len() - 3.0).abs() < 0.001);
            let speed = player.unit(ctx.world, ctx.units).unwrap().vel.len();
            assert!(speed > 0.0);

            ctx.camera.view.x = 92.0;
            mobile.update_movement(ctx, Vec2::ZERO, 1.0)?;
            let player = ctx.frame.players.resolve_handle(ctx.player);
            assert!(!player.boosting);
            assert_eq!(mobile.movement, Vec2::ZERO);
            assert!(player.unit(ctx.world, ctx.units).unwrap().vel.len() < speed);

            ctx.world.set_block_static(
                10,
                10,
                ctx.world.block_ref(Blocks::STONE_WALL),
                ctx.combat,
                &mut UnitCombatAccess::new(ctx.units),
                ctx.frame,
            )?;
            mobile.update_movement(ctx, Vec2::ZERO, 1.0)?;
            assert!(ctx.frame.players.resolve_handle(ctx.player).boosting);
            Ok(())
        })
    }

    #[test]
    fn acquisition_aims_at_cursor_before_predicting_and_taps_cancel_mining() -> io::Result<()> {
        with_mobile_context(|ctx| {
            let mut mobile = MobileInput::default();
            let enemy = spawn(ctx, UnitTypes::DAGGER, CRUX, 120.0)?;
            ctx.units.group_unit_mut(&enemy).delta_y = 1.0;
            let cursor = Vec2::new(80.0, 160.0);
            mobile.update_movement(ctx, cursor, 1.0)?;
            assert_eq!(mobile.target, Some(MobileTarget::Unit(enemy.clone())));
            let player = ctx.frame.players.resolve_handle(ctx.player);
            let unit = player.unit(ctx.world, ctx.units).unwrap();
            assert!(!player.shooting && !unit.is_shooting && !unit.is_rotate);
            assert_eq!(Vec2::new(unit.aim_x, unit.aim_y), cursor);

            mobile.update_movement(ctx, cursor, 1.0)?;
            let player = ctx.frame.players.resolve_handle(ctx.player);
            let unit = player.unit(ctx.world, ctx.units).unwrap();
            assert!(player.shooting && unit.mounts.iter().all(|mount| mount.shoot && mount.rotate));
            assert_eq!(player.mouse_x, 120.0);
            assert!((player.mouse_y - (80.0 + 40.0 / 5.25f32.sqrt())).abs() < 0.001);

            let mine = ctx.world.raw_tile(12, 10).pos();
            player.unit_mut(ctx.world, ctx.units).unwrap().mine_tile = Some(mine);
            mobile.check_targets(ctx, Vec2::new(40.0, 40.0));
            let player = ctx.frame.players.resolve_handle(ctx.player);
            assert_eq!(
                player.unit(ctx.world, ctx.units).unwrap().mine_tile,
                Some(mine)
            );
            mobile.check_targets(ctx, Vec2::new(120.0, 80.0));
            let player = ctx.frame.players.resolve_handle(ctx.player);
            assert!(
                player
                    .unit(ctx.world, ctx.units)
                    .unwrap()
                    .mine_tile
                    .is_none()
            );
            ctx.units.group_unit_mut(&enemy).dead = true;
            mobile.update_movement(ctx, cursor, 1.0)?;
            assert!(mobile.target.is_none());
            assert!(!ctx.frame.players.resolve_handle(ctx.player).shooting);
            Ok(())
        })
    }

    #[test]
    fn manual_building_selection_is_distinct_from_mobile_auto_targeting() -> io::Result<()> {
        with_mobile_context(|ctx| {
            let mut mobile = MobileInput::default();
            ctx.world.set_block(
                14,
                10,
                Blocks::COPPER_WALL,
                CRUX,
                0,
                ctx.combat,
                &mut UnitCombatAccess::new(ctx.units),
                ctx.frame,
            )?;
            let wall = MobileTarget::Building(ctx.world.build(14, 10).unwrap().object_ref());
            // Alpha ignores buildings when acquiring, but a direct tap can select one.
            mobile.update(0, 1.0, ctx)?;
            assert!(mobile.target.is_none());
            let down = TouchEvent {
                phase: TouchPhase::Down,
                pointer: 0,
                position: [384.0, 240.0],
                time_ns: 1,
            };
            mobile.touch(down, ctx)?;
            mobile.touch(
                TouchEvent {
                    phase: TouchPhase::Up,
                    time_ns: 80_000_001,
                    ..down
                },
                ctx,
            )?;
            mobile.update(83_333_335, 1.0, ctx)?;
            assert_eq!(mobile.target.as_ref(), Some(&wall));
            assert!(ctx.frame.players.resolve_handle(ctx.player).shooting);
            Ok(())
        })
    }

    #[test]
    fn manual_shooting_tracks_the_finger_but_a_boosted_mech_cannot_fire() -> io::Result<()> {
        with_mobile_context(|ctx| {
            let mut mobile = MobileInput::default();
            let ally = spawn(ctx, UnitTypes::NOVA, SHARDED, 80.0)?;
            ctx.frame
                .set_player_unit(ctx.world, ctx.units, ctx.player, Some(ally.clone()))?;
            mobile.begin_payload_or_shooting(ctx, Vec2::new(120.0, 80.0))?;
            let cursor = Vec2::new(160.0, 112.0);
            mobile.update_movement(ctx, cursor, 1.0)?;
            assert!(ctx.units.group_unit(&ally).is_shooting);
            ctx.units.group_unit_mut(&ally).elevation = 1.0;
            mobile.update_movement(ctx, cursor, 1.0)?;
            let player = ctx.frame.players.resolve_handle(ctx.player);
            assert_eq!(Vec2::new(player.mouse_x, player.mouse_y), cursor);
            let unit = ctx.units.group_unit(&ally);
            assert!(!player.shooting && !unit.is_shooting && !unit.is_rotate);
            Ok(())
        })
    }

    #[test]
    fn build_pause_changes_preferred_facing_and_only_active_work_stops_shooting() -> io::Result<()>
    {
        with_mobile_context(|ctx| {
            let mut mobile = MobileInput::default();
            let player = ctx.frame.players.resolve_handle(ctx.player);
            let reference = player.unit.clone().unwrap();
            let plan = BuildPlan::new(10, 17, 0, ctx.world.block(Blocks::COPPER_WALL));
            ctx.units
                .group_unit_mut(&reference)
                .plans
                .push_back(plan.into());
            ctx.handler.is_building = false;
            mobile.update(0, 1.0, ctx)?;
            assert_eq!(ctx.units.group_unit(&reference).rotation, 0.0);
            mobile.manual_shooting = true;
            ctx.handler.is_building = true;
            mobile.update(16_666_667, 1.0, ctx)?;
            assert!(ctx.units.group_unit(&reference).rotation > 0.0);
            assert!(!ctx.frame.players.resolve_handle(ctx.player).shooting);
            ctx.handler.is_building = false;
            mobile.update(33_333_334, 1.0, ctx)?;
            assert!(ctx.frame.players.resolve_handle(ctx.player).shooting);
            ctx.world.set_overlay(12, 10, Blocks::ORE_COPPER);
            let mine = ctx.world.raw_tile(12, 10).pos();
            assert!(ctx.handler.try_begin_mine(
                Some(mine),
                ctx.frame.players.resolve_handle(ctx.player),
                ctx.world,
                ctx.units,
                false,
                false,
            ));
            mobile.update(50_000_001, 1.0, ctx)?;
            assert!(!ctx.frame.players.resolve_handle(ctx.player).shooting);
            mobile.update(66_666_668, 1.0, ctx)?;
            let unit = ctx.units.group_unit(&reference);
            assert_eq!(unit.mine_tile, Some(mine));
            assert!(
                unit.mounts
                    .iter()
                    .all(|mount| !mount.shoot && !mount.rotate)
            );
            Ok(())
        })
    }

    #[test]
    fn healing_retains_a_damaged_friendly_building_until_repaired() -> io::Result<()> {
        with_mobile_context(|ctx| {
            let mut mobile = MobileInput::default();
            control_mega(ctx)?;
            let id = ctx
                .world
                .set_block(
                    14,
                    10,
                    Blocks::COPPER_WALL,
                    SHARDED,
                    0,
                    ctx.combat,
                    &mut UnitCombatAccess::new(ctx.units),
                    ctx.frame,
                )?
                .unwrap();
            let building = ctx.world.buildings.get_mut(&id).unwrap();
            building.health -= 40.0;
            ctx.world.block_indexer.notify_health_changed(building);
            let target = MobileTarget::Building(building.object_ref());
            mobile.update_movement(ctx, Vec2::ZERO, 1.0)?;
            assert_eq!(mobile.target.as_ref(), Some(&target));
            mobile.update_movement(ctx, Vec2::ZERO, 1.0)?;
            assert!(ctx.frame.players.resolve_handle(ctx.player).shooting);
            ctx.world.buildings.get_mut(&id).unwrap().heal(40.0);
            mobile.update_movement(ctx, Vec2::ZERO, 1.0)?;
            assert!(mobile.target.is_none());
            assert!(!ctx.frame.players.resolve_handle(ctx.player).shooting);
            Ok(())
        })
    }

    #[test]
    fn payload_pursuit_tracks_the_same_unit_through_pickup_and_drop_calls() -> io::Result<()> {
        with_mobile_context(|ctx| {
            let mut mobile = MobileInput::default();
            let carrier = control_mega(ctx)?;
            let ally = spawn(ctx, UnitTypes::DAGGER, SHARDED, 96.0)?;
            let old_id = ally.id();
            mobile.begin_payload_or_shooting(ctx, Vec2::new(96.0, 80.0))?;
            ctx.units.group_unit_mut(&ally).x = 90.0;
            mobile.update_movement(ctx, Vec2::ZERO, 1.0)?;
            assert_eq!(mobile.target_pos.x, 90.0);
            assert!(mobile.movement.x > 0.0 && !mobile.manual_shooting);
            ctx.units.group_unit_mut(&ally).x = 81.0;
            mobile.update_movement(ctx, Vec2::ZERO, 1.0)?;
            assert!(mobile.payload_target.is_none());
            assert!(ctx.units.unit_ref(old_id).is_none());
            assert!(matches!(ctx.units.group_unit(&carrier).payloads.last(),
                Some(Payload::Unit(payload)) if payload.unit.reference == ally));
            mobile.begin_payload_or_shooting(ctx, Vec2::new(80.0, 80.0))?;
            mobile.update_movement(ctx, Vec2::ZERO, 1.0)?;
            assert!(!ctx.units.group_unit(&carrier).has_payload());
            assert_ne!(ally.id(), old_id);
            assert_eq!(ctx.units.unit_ref(ally.id()), Some(ally));
            Ok(())
        })
    }

    #[test]
    fn dragging_the_firing_finger_does_not_pan_or_cancel_an_existing_pickup() -> io::Result<()> {
        with_mobile_context(|ctx| {
            let mut mobile = MobileInput::default();
            control_mega(ctx)?;
            let ally = spawn(ctx, UnitTypes::DAGGER, SHARDED, 120.0)?;
            let pickup = TouchEvent {
                phase: TouchPhase::Down,
                pointer: 0,
                position: [400.0, 240.0],
                time_ns: 0,
            };
            mobile.touch(pickup, ctx)?;
            mobile.update(300_000_000, 1.0, ctx)?;
            assert!(
                matches!(&mobile.payload_target, Some(PayloadTarget::Unit(unit)) if unit == &ally)
            );
            mobile.touch(
                TouchEvent {
                    phase: TouchPhase::Up,
                    time_ns: 350_000_000,
                    ..pickup
                },
                ctx,
            )?;
            let fire = TouchEvent {
                phase: TouchPhase::Down,
                pointer: 0,
                position: [240.0, 320.0],
                time_ns: 400_000_000,
            };
            mobile.touch(fire, ctx)?;
            mobile.update(700_000_000, 1.0, ctx)?;
            assert!(mobile.manual_shooting);
            ctx.units.group_unit_mut(&ally).x = 124.0;
            let drag = TouchEvent {
                phase: TouchPhase::Drag,
                position: [200.0, 360.0],
                time_ns: 716_000_000,
                ..fire
            };
            mobile.touch(drag, ctx)?;
            mobile.update(drag.time_ns, 1.0, ctx)?;
            assert_eq!(ctx.camera.position(), Vec2::new(80.0, 80.0));
            assert_eq!(mobile.target_pos, Vec2::new(124.0, 80.0));
            assert!(mobile.movement.x > 0.0);
            let player = ctx.frame.players.resolve_handle(ctx.player);
            assert!(player.shooting);
            assert_eq!(
                Vec2::new(player.mouse_x, player.mouse_y),
                Vec2::new(20.0, 140.0)
            );
            mobile.touch(
                TouchEvent {
                    phase: TouchPhase::Up,
                    time_ns: 720_000_000,
                    ..drag
                },
                ctx,
            )?;
            mobile.update(733_000_000, 1.0, ctx)?;
            assert!(
                !mobile.manual_shooting && !ctx.frame.players.resolve_handle(ctx.player).shooting
            );
            assert!(
                matches!(mobile.payload_target, Some(PayloadTarget::Unit(unit)) if unit == ally)
            );
            Ok(())
        })
    }

    #[test]
    fn rejected_reconstructor_drop_flashes_the_ban_on_the_carried_unit() -> io::Result<()> {
        with_mobile_context(|ctx| {
            let mut mobile = MobileInput::default();
            let carrier = control_mega(ctx)?;
            let ally = spawn(ctx, UnitTypes::DAGGER, SHARDED, 81.0)?;
            mobile.begin_payload_or_shooting(ctx, Vec2::new(81.0, 80.0))?;
            mobile.update_movement(ctx, Vec2::ZERO, 1.0)?;
            ctx.frame.state.rules.banned_units.insert(UnitTypes::MACE);
            ctx.world.set_block(
                10,
                10,
                Blocks::ADDITIVE_RECONSTRUCTOR,
                SHARDED,
                0,
                ctx.combat,
                &mut UnitCombatAccess::new(ctx.units),
                ctx.frame,
            )?;
            mobile.begin_payload_or_shooting(ctx, Vec2::new(80.0, 80.0))?;
            mobile.update_movement(ctx, Vec2::ZERO, 1.0)?;
            let Some(Payload::Unit(payload)) = ctx.units.group_unit(&carrier).payloads.last()
            else {
                panic!("the reconstructor must reject a banned upgrade");
            };
            assert_eq!(payload.unit.reference, ally);
            assert_eq!(payload.overlay.borrow().region.as_deref(), Some("cancel"));
            assert!(mobile.payload_target.is_none());
            Ok(())
        })
    }

    #[test]
    fn building_pickup_and_drop_move_the_original_wall_to_the_player_position() -> io::Result<()> {
        with_mobile_context(|ctx| {
            let mut mobile = MobileInput::default();
            let carrier = control_mega(ctx)?;
            ctx.world.set_block(
                10,
                10,
                Blocks::COPPER_WALL,
                SHARDED,
                0,
                ctx.combat,
                &mut UnitCombatAccess::new(ctx.units),
                ctx.frame,
            )?;
            let wall = ctx.world.build(10, 10).unwrap().object_ref();
            mobile.begin_payload_or_shooting(ctx, Vec2::new(80.0, 80.0))?;
            mobile.update_movement(ctx, Vec2::ZERO, 1.0)?;
            assert!(ctx.world.build(10, 10).is_none());
            assert!(matches!(ctx.units.group_unit(&carrier).payloads.last(),
                Some(Payload::Build(payload)) if payload.build.reference == wall));
            ctx.units.group_unit_mut(&carrier).x = 96.0;
            ctx.frame.players.resolve_handle_mut(ctx.player).x = 96.0;
            ctx.units.update_physics(ctx.world.get_quad_bounds());
            mobile.begin_payload_or_shooting(ctx, Vec2::new(96.0, 80.0))?;
            mobile.update_movement(ctx, Vec2::ZERO, 1.0)?;
            assert_eq!(ctx.world.build(12, 10).unwrap().reference, wall);
            assert!(!ctx.units.group_unit(&carrier).has_payload());
            Ok(())
        })
    }
}
