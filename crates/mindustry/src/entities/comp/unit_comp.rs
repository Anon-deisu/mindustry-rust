// Source: core/src/mindustry/entities/comp/UnitComp.java
// Source: core/src/mindustry/entities/comp/WeaponsComp.java
// Source: core/src/mindustry/entities/comp/ItemsComp.java
use crate::{
    ContentId, EntityId, TeamId,
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Rand, Vec2},
    },
    entities::{
        comp::{HealthComp, HealthEvent, HitboxComp, PhysicsComp, ShieldComp, ShieldDamage},
        units::{StatusEntryRef, unit_controller::UnitControllerKind, weapon_mount::{WeaponMountRef, WeaponMounts}},
    },
    game::Rules,
    type_::{ItemStack, StatusEffect, UnitType},
    world::blocks::payloads::{Payload, UnitPayload},
};
use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_UNIT_OBJECT: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug)]
pub enum UnitEvent {
    Payload(super::payload_comp::PayloadEvent),
    Created(EntityId),
    Removed(EntityId),
    WeaponSoundStop {
        unit: EntityId,
        mount: usize,
    },
    Killed(EntityId),
    Destroyed(EntityId),
    StatisticsDestroyed {
        unit: EntityId,
        team: TeamId,
        type_id: ContentId,
    },
    Drowned(EntityId),
    Unloaded(EntityId),
    StatusRemoved {
        unit: EntityId,
        effect: ContentId,
    },
    Sound {
        unit: EntityId,
        name: String,
        x: f32,
        y: f32,
        volume: f32,
    },
    Trigger(String),
    Pickup {
        carrier: EntityId,
        unit: EntityId,
    },
    ShieldBreak(EntityId),
    DynamicExplosion {
        unit: EntityId,
        x: f32,
        y: f32,
        flammability: f32,
        explosiveness: f32,
        power: f32,
        radius: f32,
        damage: bool,
    },
}

/// Canonical live unit. Component state is owned once, including payload units.
pub struct Unit {
    pub id: EntityId,
    /// Runtime object identity survives the source's network-ID reassignment.
    pub object_id: u64,
    /// The generated Java class identity survives content-definition patches.
    pub generated_class: Option<u8>,
    pub reference: crate::entities::unit_ref::UnitRef,
    /// The original UnitType object, independent of loader membership ordinals.
    pub type_ref: Option<crate::ctype::ContentRef>,
    pub entity_kind: crate::type_::UnitEntityKind,
    pub team: TeamId,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub base_rotation: f32,
    pub walk_time: f32,
    pub walk_extension: f32,
    pub tread_time: f32,
    pub(crate) tread_effect_time: f32,
    pub(crate) last_tank_slowdown: f32,
    pub(crate) last_tank_deep_floor: Option<crate::ctype::ContentRef>,
    pub(crate) walked: bool,
    pub(crate) is_mech: bool,
    pub vel: Vec2,
    pub elevation: f32,
    pub hit_size: f32,
    pub drag: f32,
    pub delta_x: f32,
    pub delta_y: f32,
    pub health_comp: HealthComp,
    pub shield_comp: ShieldComp,
    pub shield_color: Color,
    pub physics: PhysicsComp,
    pub hitbox: HitboxComp,
    pub local: bool,
    pub(crate) last_updated: i64,
    pub(crate) update_spacing: i64,
    pub(crate) x_last: f32,
    pub(crate) x_target: f32,
    pub(crate) y_last: f32,
    pub(crate) y_target: f32,
    pub(crate) rotation_last: f32,
    pub(crate) rotation_target: f32,
    pub(crate) base_rotation_last: f32,
    pub(crate) base_rotation_target: f32,
    pub hidden_in_fog: bool,
    pub last_fog_pos: i32,
    pub shadow_alpha: f32,
    pub mine_tile: Option<crate::TilePosition>,
    pub mine_timer: f32,
    pub plans: std::collections::VecDeque<crate::entities::units::BuildPlanRef>,
    pub update_building: bool,
    pub build_counter: f32,
    pub last_active_plan: Option<crate::entities::units::BuildPlanRef>,
    pub last_build_size: i32,
    pub build_alpha: f32,
    pub builder_events: Vec<super::builder_comp::BuilderEvent>,
    pub added: bool,
    pub pending_destroy: bool,
    pub spawned_by_core: bool,
    pub docked_type: Option<crate::ctype::ContentRef>,
    pub last_commanded: Option<String>,
    pub flag: f64,
    pub controller: UnitControllerKind,
    pub ammo: f32,
    pub resupply_time: f32,
    pub aim_x: f32,
    pub aim_y: f32,
    pub is_shooting: bool,
    pub is_rotate: bool,
    pub mounts: WeaponMounts,
    pub abilities: Vec<crate::entities::abilities::AbilityRef>,
    pub stack: ItemStack,
    pub item_time: f32,
    pub payloads: Vec<Payload>,
    pub payload_power: Option<crate::world::blocks::power::PowerGraph>,
    pub statuses: Vec<StatusEntryRef>,
    pub applied: HashSet<ContentId>,
    pub speed_multiplier: f32,
    pub damage_multiplier: f32,
    pub health_multiplier: f32,
    pub reload_multiplier: f32,
    pub build_speed_multiplier: f32,
    pub drag_multiplier: f32,
    pub armor_override: f32,
    pub disarmed: bool,
    pub rule_health_multiplier: f32,
    pub drown_time: f32,
    pub last_drown_floor: Option<crate::ctype::ContentRef>,
    pub splash_timer: f32,
    pub heal_time: f32,
    pub was_healed: bool,
    pub was_flying: bool,
    pub was_player: bool,
    pub has_target: bool,
    pub target_dummy_building: Option<crate::world::BuildingRef>,
    pub tether_building: Option<crate::world::BuildingRef>,
    pub time: f32,
    pub lifetime: f32,
    pub parent_segment: Option<EntityId>,
    pub child_segment: Option<EntityId>,
    pub head_segment: Option<crate::entities::UnitRef>,
    pub segment_index: i32,
    pub legs: Option<super::legs_comp::LegsComp>,
    pub crawl: Option<super::crawl_comp::CrawlComp>,
    pub water_move: Option<super::water_move_comp::WaterMoveComp>,
    pub trail: Option<crate::graphics::Trail>,
    pub events: Vec<UnitEvent>,
}
impl Unit {
    pub fn new(id: EntityId, def: &UnitType, team: TeamId) -> Self {
        Self::new_loaded(id, def, team, def.constructor)
    }
    pub fn new_loaded(
        id: EntityId,
        def: &UnitType,
        team: TeamId,
        entity_kind: crate::type_::UnitEntityKind,
    ) -> Self {
        let object_id = NEXT_UNIT_OBJECT.fetch_add(1, Ordering::Relaxed);
        Self {
            id,
            object_id,
            generated_class: None,
            reference: crate::entities::unit_ref::UnitRef::new(object_id, id),
            type_ref: Some(def.unlockable.content.reference()),
            entity_kind,
            team,
            x: 0.0,
            y: 0.0,
            rotation: 0.0,
            base_rotation: 0.0,
            walk_time: 0.0,
            walk_extension: 0.0,
            tread_time: 0.0,
            tread_effect_time: 0.0,
            last_tank_slowdown: 1.0,
            last_tank_deep_floor: None,
            walked: false,
            is_mech: entity_kind == crate::type_::UnitEntityKind::Mech,
            vel: Vec2::new(0.0, 0.0),
            elevation: if def.flying { 1.0 } else { 0.0 },
            hit_size: def.hit_size,
            drag: def.drag,
            delta_x: 0.0,
            delta_y: 0.0,
            health_comp: HealthComp {
                health: def.health,
                max_health: def.health,
                ..HealthComp::default()
            },
            shield_comp: ShieldComp {
                armor: def.armor,
                ..ShieldComp::default()
            },
            shield_color: def
                .shield_color
                .unwrap_or(crate::game::Team::get(team as i32).color),
            physics: PhysicsComp::default(),
            hitbox: HitboxComp {
                hit_size: def.hit_size,
                ..HitboxComp::default()
            },
            local: false,
            last_updated: 0,
            update_spacing: 0,
            x_last: 0.0,
            x_target: 0.0,
            y_last: 0.0,
            y_target: 0.0,
            rotation_last: 0.0,
            rotation_target: 0.0,
            base_rotation_last: 0.0,
            base_rotation_target: 0.0,
            hidden_in_fog: false,
            last_fog_pos: 0,
            shadow_alpha: -1.0,
            mine_tile: None,
            mine_timer: 0.0,
            plans: std::collections::VecDeque::new(),
            update_building: true,
            build_counter: 0.0,
            last_active_plan: None,
            last_build_size: 0,
            build_alpha: 0.0,
            builder_events: Vec::new(),
            added: false,
            pending_destroy: false,
            spawned_by_core: false,
            docked_type: None,
            last_commanded: None,
            flag: 0.0,
            controller: UnitControllerKind::default(),
            ammo: 0.0,
            resupply_time: 0.0,
            aim_x: 0.0,
            aim_y: 0.0,
            is_shooting: false,
            is_rotate: false,
            mounts: def
                .weapons
                .iter()
                .enumerate()
                .map(|(i, w)| WeaponMountRef::new(i, w.clone()))
                .collect(),
            abilities: def.abilities.iter().cloned().map(crate::entities::abilities::AbilityRef::new).collect(),
            stack: ItemStack::default(),
            item_time: 0.0,
            payloads: Vec::new(),
            payload_power: None,
            statuses: Vec::new(),
            applied: HashSet::new(),
            speed_multiplier: 1.0,
            damage_multiplier: 1.0,
            health_multiplier: 1.0,
            reload_multiplier: 1.0,
            build_speed_multiplier: 1.0,
            drag_multiplier: 1.0,
            armor_override: -1.0,
            disarmed: false,
            rule_health_multiplier: 1.0,
            drown_time: 0.0,
            last_drown_floor: None,
            splash_timer: 0.0,
            heal_time: 0.0,
            was_healed: false,
            was_flying: false,
            was_player: false,
            has_target: false,
            target_dummy_building: None,
            tether_building: None,
            time: 0.0,
            lifetime: def.lifetime,
            parent_segment: None,
            child_segment: None,
            head_segment: None,
            segment_index: 0,
            legs: if entity_kind == crate::type_::unit_type::UnitEntityKind::Legs {
                Some(super::legs_comp::LegsComp::default())
            } else {
                None
            },
            crawl: None,
            water_move: None,
            trail: None,
            events: Vec::new(),
        }
    }
    /// EntityMapping's generated constructor, before readSync/setType. This is
    /// not UnitType.create: no weapons, ability copies or controller are created.
    /// Source: EntityProcess.java and the component field initializers.
    pub fn new_generated_blank(
        id: EntityId,
        class_id: u8,
        entity_kind: crate::type_::UnitEntityKind,
        alpha_type: crate::ctype::ContentRef,
        world: &mut crate::core::World,
    ) -> Self {
        let object_id = NEXT_UNIT_OBJECT.fetch_add(1, Ordering::Relaxed);
        let mut unit = Self {
            id,
            object_id,
            generated_class: Some(class_id),
            reference: crate::entities::unit_ref::UnitRef::new(object_id, id),
            type_ref: Some(alpha_type),
            entity_kind,
            team: crate::game::team::DERELICT,
            x: 0.0,
            y: 0.0,
            rotation: 0.0,
            base_rotation: 0.0,
            walk_time: 0.0,
            walk_extension: 0.0,
            tread_time: 0.0,
            tread_effect_time: 0.0,
            last_tank_slowdown: 1.0,
            last_tank_deep_floor: None,
            walked: false,
            is_mech: entity_kind == crate::type_::UnitEntityKind::Mech,
            vel: Vec2::ZERO,
            elevation: 0.0,
            hit_size: 0.0,
            drag: 0.0,
            delta_x: 0.0,
            delta_y: 0.0,
            health_comp: HealthComp {
                health: 0.0,
                max_health: 1.0,
                ..HealthComp::default()
            },
            shield_comp: ShieldComp::default(),
            // Rust's derived rendering cache is filled by afterSync.setType.
            shield_color: Color::new(0.0, 0.0, 0.0, 0.0),
            physics: PhysicsComp::default(),
            hitbox: HitboxComp {
                hit_size: 0.0,
                ..HitboxComp::default()
            },
            local: false,
            last_updated: 0,
            update_spacing: 0,
            x_last: 0.0,
            x_target: 0.0,
            y_last: 0.0,
            y_target: 0.0,
            rotation_last: 0.0,
            rotation_target: 0.0,
            base_rotation_last: 0.0,
            base_rotation_target: 0.0,
            hidden_in_fog: false,
            last_fog_pos: 0,
            shadow_alpha: -1.0,
            mine_tile: None,
            mine_timer: 0.0,
            plans: std::collections::VecDeque::new(),
            update_building: true,
            build_counter: 0.0,
            last_active_plan: None,
            last_build_size: 0,
            build_alpha: 0.0,
            builder_events: Vec::new(),
            added: false,
            pending_destroy: false,
            spawned_by_core: false,
            docked_type: None,
            last_commanded: None,
            flag: 0.0,
            controller: UnitControllerKind::Uninitialized,
            ammo: 0.0,
            resupply_time: 0.0,
            aim_x: 0.0,
            aim_y: 0.0,
            is_shooting: false,
            is_rotate: false,
            mounts: WeaponMounts::default(),
            abilities: Vec::new(),
            stack: ItemStack::new(crate::content::Items::COPPER, 0),
            item_time: 0.0,
            payloads: Vec::new(),
            payload_power: None,
            statuses: Vec::new(),
            applied: HashSet::new(),
            speed_multiplier: 1.0,
            damage_multiplier: 1.0,
            health_multiplier: 1.0,
            reload_multiplier: 1.0,
            build_speed_multiplier: 1.0,
            drag_multiplier: 1.0,
            armor_override: -1.0,
            disarmed: false,
            rule_health_multiplier: 1.0,
            drown_time: 0.0,
            last_drown_floor: None,
            splash_timer: 0.0,
            heal_time: 0.0,
            was_healed: false,
            was_flying: false,
            was_player: false,
            has_target: false,
            target_dummy_building: None,
            tether_building: None,
            time: 0.0,
            lifetime: 0.0,
            parent_segment: None,
            child_segment: None,
            head_segment: None,
            segment_index: 0,
            legs: if entity_kind == crate::type_::UnitEntityKind::Legs {
                Some(super::legs_comp::LegsComp::default())
            } else {
                None
            },
            crawl: None,
            water_move: None,
            trail: None,
            events: Vec::new(),
        };
        unit.initialize_move_components(world);
        unit.resupply_time = world.rng.random_max(10.0);
        unit
    }
    /// Generated subclass field initializers, before controller setup and created().
    pub fn initialize_move_components(&mut self, world: &mut crate::core::World) {
        use crate::type_::UnitEntityKind;
        if matches!(
            self.entity_kind,
            UnitEntityKind::Crawl | UnitEntityKind::WaterCrawl
        ) {
            self.crawl = Some(super::crawl_comp::CrawlComp::new(&mut world.rng));
        }
        if self.entity_kind == UnitEntityKind::WaterMove {
            self.water_move = Some(super::water_move_comp::WaterMoveComp::new(
                world.block(crate::content::Blocks::WATER).map_color,
            ));
        }
    }
    /// Ordinary Unit.type access; nullable reader fields keep their original
    /// value until the source afterRead/afterSync operation dereferences them.
    pub fn type_ref(&self) -> &crate::ctype::ContentRef {
        self.type_ref.as_ref().unwrap()
    }
    /// Serialization/counting projection for non-null ordinary type accesses.
    pub fn type_id(&self) -> ContentId {
        self.type_ref().id()
    }
    pub fn set_type(&mut self, def: &UnitType) {
        self.type_ref = Some(def.unlockable.content.reference());
        self.max_health = def.health;
        self.drag = def.drag;
        self.shield_comp.armor = def.armor;
        self.shield_color = def
            .shield_color
            .unwrap_or(crate::game::Team::get(self.team as i32).color);
        self.hit_size = def.hit_size;
        self.hitbox.hit_size = def.hit_size;
        if self.abilities.len() != def.abilities.len()
            || self.abilities.first().is_some_and(|ability| matches!(
                &**ability, crate::entities::abilities::Ability::EmptyData(_)
            ))
        {
            let next = def.abilities.iter().cloned()
                .map(crate::entities::abilities::AbilityRef::new).collect();
            let previous = std::mem::replace(&mut self.abilities, next);
            for (new, old) in self.abilities.iter().zip(previous) {
                new.data().data.set(old.data().data.get());
            }
        }
        if self.mounts.len() != def.weapons.len() {
            self.mounts = def
                .weapons
                .iter()
                .enumerate()
                .map(|(i, w)| WeaponMountRef::new(i, w.clone()))
                .collect();
        }
    }
    pub fn unit_ref(&self) -> crate::entities::unit_ref::UnitRef {
        self.reference.clone()
    }
    pub fn set_id(&mut self, id: EntityId) {
        self.id = id;
        self.reference.set_id(id);
    }
    /// Generated HitboxComp and UnitComp.afterRead hooks; controller restoration is owned by AiRuntime.
    pub fn after_read(&mut self, def: &UnitType) {
        self.hitbox.update_last_position(self.x, self.y);
        self.delta_x = self.hitbox.delta_x;
        self.delta_y = self.hitbox.delta_y;
        self.set_type(def);
    }
    pub fn is_valid(&self) -> bool {
        self.added && !self.dead
    }
    pub fn is_grounded(&self) -> bool {
        self.elevation < 0.001
    }
    pub fn is_flying(&self) -> bool {
        self.elevation >= 0.09
    }
    pub fn check_target(&self, air: bool, ground: bool) -> bool {
        self.is_grounded() && ground || self.is_flying() && air
    }
    pub fn is_player(&self) -> bool {
        matches!(self.controller, UnitControllerKind::Player(_))
    }
    pub fn is_remote(&self) -> bool {
        self.is_player() && !self.local
    }
    pub fn is_ai(&self) -> bool {
        !matches!(
            self.controller,
            UnitControllerKind::Uninitialized
                | UnitControllerKind::Player(_)
                | UnitControllerKind::Factory(crate::type_::ControllerFactory::None)
        )
    }
    pub fn projectile_shooter(&self) -> Option<crate::entities::unit_ref::UnitRef> {
        self.controller.projectile_shooter(self.unit_ref())
    }
    pub fn is_enemy(&self, def: &UnitType) -> bool {
        def.is_enemy
    }
    pub fn hittable(&self, def: &UnitType) -> bool {
        def.hittable(self.has_payload())
    }
    pub fn targetable(&self, def: &UnitType, _targeter: TeamId) -> bool {
        def.targetable(self.has_payload())
    }
    pub fn mass(&self) -> f32 {
        PhysicsComp::mass(self.hit_size)
    }
    pub fn collision_layer(&self, def: &UnitType) -> i32 {
        if self.parent_segment.is_some() {
            return -1;
        }
        if def.allow_leg_step && def.leg_physics_layer {
            1
        } else if self.is_grounded() {
            0
        } else {
            2
        }
    }
    pub fn can_land(
        &self,
        def: &UnitType,
        world: &crate::core::World,
        units: &crate::entities::UnitWorld,
    ) -> bool {
        if self.entity_kind == crate::type_::UnitEntityKind::TargetDummy {
            return self.target_dummy_can_land();
        }
        let size = self.physic_size();
        !self.on_solid(def, world)
            && !units
                .units_in_rect_with(
                    world,
                    None,
                    crate::arc::math::Rect::new(
                        self.x - size / 2.0,
                        self.y - size / 2.0,
                        size,
                        size,
                    ),
                    Some(self),
                )
                .into_iter()
                .any(|reference| {
                    reference != self.reference
                        && units
                            .resolve_ref(world, &reference, Some(self))
                            .is_grounded()
                })
    }
    pub fn update_boosting(
        &mut self,
        boost: bool,
        event: bool,
        def: &UnitType,
        world: &crate::core::World,
        units: &crate::entities::UnitWorld,
        delta: f32,
    ) {
        if !def.can_boost || self.dead {
            return;
        }
        let should_boost = boost
            || self.on_solid(def, world)
            || (self.is_flying() && !self.can_land(def, world, units));
        self.update_boosting_state(should_boost, event, def, delta);
    }
    pub(crate) fn update_boosting_state(
        &mut self,
        should_boost: bool,
        event: bool,
        def: &UnitType,
        delta: f32,
    ) {
        self.elevation = Mathf::approach_delta(
            self.elevation,
            if should_boost { 1.0 } else { 0.0 },
            if should_boost {
                def.rise_speed
            } else {
                def.descent_speed
            },
            delta,
        );
        if event {
            self.events
                .push(UnitEvent::Trigger("unitCommandBoost".into()));
        }
    }
    pub fn physic_size(&self) -> f32 {
        self.hit_size * 0.7
    }
    pub fn bounds(&self) -> f32 {
        self.hit_size * 2.0
    }
    /// UnitComp.clipSize; building and mining beams extend the same draw
    /// entity's culling bounds rather than creating another group member.
    pub fn clip_size(
        &self,
        definition: &UnitType,
        world: &crate::core::World,
        rules: &Rules,
        editor: bool,
    ) -> f32 {
        if self.is_building() {
            if rules.infinite_resources {
                f32::MAX
            } else {
                Mathf::max(
                    definition.clip_size,
                    definition.region.as_ref().unwrap().width,
                ) + definition.build_range
                    + crate::world::TILE_SIZE * 4.0
            }
        } else if self.mining(definition, world, rules, editor) {
            definition.clip_size + definition.mine_range
        } else {
            definition.clip_size
        }
    }
    pub fn tile_x(&self) -> i32 {
        crate::core::World::to_tile(self.x)
    }
    pub fn tile_y(&self) -> i32 {
        crate::core::World::to_tile(self.y)
    }
    pub fn moving(&self) -> bool {
        !self.vel.is_zero_margin(0.01)
    }
    pub fn can_shoot(&self) -> bool {
        !self.disarmed
    }
    pub fn within(&self, x: f32, y: f32, radius: f32) -> bool {
        Mathf::dst2(self.x, self.y, x, y) < radius * radius
    }
    pub fn impulse(&mut self, impulse: Vec2) {
        PhysicsComp::impulse(&mut self.vel, self.hit_size, impulse.x, impulse.y);
    }
    pub fn move_at(&mut self, vector: Vec2, acceleration: f32, delta: f32) {
        if (self.is_mech && vector.len2() != 0.0)
            || (self.entity_kind == crate::type_::UnitEntityKind::Tank
                && !vector.is_zero_margin(0.001))
        {
            self.walked = true;
        }
        let mut change = Vec2::new(vector.x - self.vel.x, vector.y - self.vel.y);
        change.limit(acceleration * vector.len() * delta);
        self.vel.x += change.x;
        self.vel.y += change.y;
    }
    pub fn move_pref(&mut self, vector: Vec2, def: &UnitType, delta: f32) {
        if def.omni_movement {
            self.move_at(vector, def.accel, delta);
        } else if self.is_mech {
            self.mech_rotate_move(vector, def, delta);
        } else {
            let movement = Vec2::new(
                Angles::trnsx(self.rotation, vector.len()),
                Angles::trnsy(self.rotation, vector.len()),
            );
            self.move_at(movement, def.accel, delta);
            if vector.len2() != 0.0 {
                self.rotation = Angles::move_toward(
                    self.rotation,
                    vector.angle(),
                    def.rotate_speed * delta * self.speed_multiplier,
                );
            }
        }
    }
    pub fn look_at(&mut self, angle: f32, def: &UnitType, delta: f32) {
        self.rotation = Angles::move_toward(
            self.rotation,
            angle,
            def.rotate_speed * delta * self.speed_multiplier,
        );
    }
    pub fn floor_speed_multiplier(&self, def: &UnitType, world: &crate::core::World) -> f32 {
        if self.entity_kind == crate::type_::UnitEntityKind::WaterCrawl {
            let air = world.block_ref(crate::content::Blocks::AIR);
            let floor = if self.is_flying() {
                &air
            } else {
                world
                    .tile_world(self.x, self.y)
                    .filter(|tile| tile.block == air)
                    .map_or(&air, |tile| &tile.floor)
            };
            return (if world.floor(floor).unwrap().shallow {
                1.0
            } else {
                1.3
            }) * self.speed_multiplier;
        }
        if let Some(water) = &self.water_move {
            return water.floor_speed_multiplier(self, world);
        }
        if let Some(crawl) = &self.crawl {
            return crawl.floor_speed_multiplier(self, def, world);
        }
        let air = world.block_ref(crate::content::Blocks::AIR);
        let floor_ref = if self.is_flying() || def.hovering {
            &air
        } else {
            world
                .tile_world(self.x, self.y)
                .filter(|tile| tile.block == air)
                .map_or(&air, |tile| &tile.floor)
        };
        let floor = world.floor(floor_ref).unwrap();
        let multiplier = floor.speed_multiplier.powf(def.floor_multiplier) * self.speed_multiplier;
        if self.entity_kind == crate::type_::UnitEntityKind::Tank {
            multiplier * self.last_tank_slowdown
        } else {
            multiplier
        }
    }
    pub fn speed(&self, def: &UnitType, floor_speed: f32) -> f32 {
        let strafe = if self.is_grounded() || !self.is_player() {
            1.0
        } else {
            Mathf::lerp(
                1.0,
                def.strafe_penalty,
                Angles::angle_dist(self.vel.angle(), self.rotation) / 180.0,
            )
        };
        def.speed
            * strafe
            * Mathf::lerp(
                1.0,
                if def.can_boost {
                    def.boost_multiplier
                } else {
                    1.0
                },
                self.elevation,
            )
            * floor_speed
    }
    pub fn control_weapons(&mut self, rotate: bool, shoot: bool, def: &UnitType) {
        for reference in &self.mounts {
            let weapon = reference.borrow().weapon.clone();
            if weapon.borrow().controllable {
                let mut mount = reference.borrow_mut();
                mount.rotate = rotate;
                mount.shoot = shoot;
            }
        }
        self.is_rotate = rotate;
        self.is_shooting = shoot;
    }
    pub fn aim(&mut self, x: f32, y: f32, def: &UnitType, clear_target: bool) {
        let mut vector = Vec2::new(x - self.x, y - self.y);
        if vector.len() < def.aim_dst {
            vector.set_length(def.aim_dst);
        }
        self.aim_x = vector.x + self.x;
        self.aim_y = vector.y + self.y;
        for reference in &self.mounts {
            let weapon = reference.borrow().weapon.clone();
            if weapon.borrow().controllable {
                let mut mount = reference.borrow_mut();
                if clear_target {
                    mount.target = None;
                }
                mount.aim_x = self.aim_x;
                mount.aim_y = self.aim_y;
            }
        }
    }
    pub fn wobble(&mut self, time: f32, delta: f32) {
        let phase = time + (self.id % 10) as f32 * 12.0;
        self.x += Mathf::sin(phase / 25.0) * 0.05 * delta * self.elevation;
        self.y += Mathf::cos(phase / 25.0) * 0.05 * delta * self.elevation;
    }
    pub fn pref_rotation(&self, def: &UnitType, world: &crate::core::World) -> f32 {
        if def.rotate_to_building {
            if let Some(plan) = self.build_plan() {
                return Angles::angle(plan.draw_x(world) - self.x, plan.draw_y(world) - self.y);
            }
        }
        if let Some(tile) = self.mine_tile {
            return Angles::angle(
                ((tile >> 16) as i16) as f32 * 8.0 - self.x,
                (tile as i16) as f32 * 8.0 - self.y,
            );
        }
        if self.moving() && def.omni_movement {
            return self.vel.angle();
        }
        self.rotation
    }
    pub fn can_pass(&self, tx: i32, ty: i32, def: &UnitType, world: &crate::core::World) -> bool {
        !super::vel_comp::solid_for(self, def, world, tx, ty)
    }
    pub fn on_solid(&self, _def: &UnitType, world: &crate::core::World) -> bool {
        if self.entity_kind == crate::type_::UnitEntityKind::WaterCrawl {
            return world.tile(self.tile_x(), self.tile_y()).is_none_or(|tile| {
                world.solid(tile.x as i32, tile.y as i32) || !world.floor(&tile.floor).unwrap().is_liquid
            });
        }
        if let Some(water) = &self.water_move {
            water.on_solid(self, world)
        } else {
            world
                .tile_world(self.x, self.y)
                .is_none_or(|tile| world.solid(tile.x as i32, tile.y as i32))
        }
    }
    pub fn set_weapon_rotation(&mut self, rotation: f32) {
        for mount in &self.mounts {
            mount.borrow_mut().rotation = rotation;
        }
    }
    pub fn has_item(&self) -> bool {
        self.stack.amount > 0
    }
    pub fn clear_item(&mut self) {
        self.stack.amount = 0;
    }
    pub fn accepts_item(&self, item: ContentId, def: &UnitType) -> bool {
        !self.has_item() || self.stack.item == item && self.stack.amount + 1 <= def.item_capacity
    }
    pub fn add_item(&mut self, item: ContentId, amount: i32, def: &UnitType) {
        self.stack.amount = if self.stack.item == item {
            self.stack.amount + amount
        } else {
            amount
        };
        self.stack.item = item;
        self.stack.amount = self.stack.amount.clamp(0, def.item_capacity);
    }
    pub fn max_accepted(&self, item: ContentId, def: &UnitType) -> i32 {
        if self.stack.item != item && self.stack.amount > 0 {
            0
        } else {
            def.item_capacity - self.stack.amount
        }
    }
    pub fn has_payload(&self) -> bool {
        !self.payloads.is_empty()
    }
    pub fn payload_used(&self, blocks: &crate::world::BlockStore) -> f32 {
        self.payloads.iter().map(|p| p.size(blocks).powi(2)).sum()
    }
    pub fn pickup_unit(&mut self, mut unit: Unit) {
        unit.added = false;
        let id = unit.id;
        self.payloads.push(Payload::Unit(UnitPayload::new(unit)));
        self.events.push(UnitEvent::Pickup {
            carrier: self.id,
            unit: id,
        });
    }
    pub fn damage(&mut self, amount: f32, def: &UnitType, rules: &Rules) -> ShieldDamage {
        let result = self.shield_comp.damage(
            &mut self.health_comp,
            amount,
            self.armor_override,
            self.health_multiplier,
            rules.unit_health(self.team),
            def.killable,
        );
        self.process_damage(result, def);
        result
    }
    pub fn damage_pierce(
        &mut self,
        amount: f32,
        with_effect: bool,
        def: &UnitType,
        rules: &Rules,
    ) -> ShieldDamage {
        let result = self.shield_comp.damage_pierce(
            &mut self.health_comp,
            amount,
            self.health_multiplier,
            rules.unit_health(self.team),
            def.killable,
            with_effect,
        );
        self.process_damage(result, def);
        result
    }
    pub fn damage_armor_mult(
        &mut self,
        amount: f32,
        mult: f32,
        with_effect: bool,
        def: &UnitType,
        rules: &Rules,
    ) -> ShieldDamage {
        let result = self.shield_comp.damage_armor_mult(
            &mut self.health_comp,
            amount,
            mult,
            self.armor_override,
            self.health_multiplier,
            rules.unit_health(self.team),
            def.killable,
            with_effect,
        );
        self.process_damage(result, def);
        result
    }
    pub(crate) fn process_damage(&mut self, result: ShieldDamage, def: &UnitType) {
        if result.health_event == HealthEvent::Killed {
            self.killed(def);
        }
        if result.shield_broken {
            self.events.push(UnitEvent::ShieldBreak(self.id));
        }
    }
    pub fn kill_frame(
        &mut self,
        def: &UnitType,
        random: &mut Rand,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
    ) {
        if !self.dead && def.killable {
            let _ = self.health_comp.kill();
            self.killed_frame(def, random, services);
        }
    }
    pub fn kill(&mut self, def: &UnitType) {
        if !self.dead && def.killable {
            let _ = self.health_comp.kill();
            self.killed(def);
        }
    }
    fn mark_killed(&mut self, def: &UnitType) {
        self.was_player = self.local;
        self.health = Mathf::min(self.health, 0.0);
        self.dead = true;
        self.events.push(UnitEvent::Killed(self.id));
        if !def.flying || !def.create_wreck {
            self.pending_destroy = true;
        }
    }
    pub fn killed(&mut self, def: &UnitType) {
        self.mark_killed(def);
        if def.flying && def.create_wreck {
            self.events.push(UnitEvent::Sound {
                unit: self.id,
                name: def.wreck_sound.clone(),
                x: self.x,
                y: self.y,
                volume: def.wreck_sound_volume,
            });
        }
    }
    pub fn killed_frame(
        &mut self,
        def: &UnitType,
        random: &mut Rand,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
    ) {
        self.mark_killed(def);
        if def.flying && def.create_wreck {
            services.sound_at(random, &def.wreck_sound, self.x, self.y, 1.0, def.wreck_sound_volume);
        }
    }
    pub fn heal(&mut self, amount: f32) {
        self.health_comp.heal(amount);
        if self.health < self.max_health && amount > 0.0 {
            self.was_healed = true;
        }
    }
    pub fn unloaded(&mut self, def: &UnitType, random: &mut Rand) {
        if let Some(legs) = &mut self.legs {
            legs.reset(self.x, self.y, self.rotation, def, 1.0, random);
        }
        self.events.push(UnitEvent::Unloaded(self.id));
    }
    pub fn status_color(&self, statuses: &[StatusEffect]) -> Color {
        if self.statuses.is_empty() {
            return Color::WHITE;
        }
        let (mut r, mut g, mut b, mut total) = (1.0, 1.0, 1.0, 0.0);
        for reference in &self.statuses {
            let entry = reference.borrow();
            let intensity = if entry.time < 10.0 {
                entry.time / 10.0
            } else {
                1.0
            };
            let color = statuses[entry.effect as usize].color;
            r += color.r * intensity;
            g += color.g * intensity;
            b += color.b * intensity;
            total += intensity;
        }
        let count = self.statuses.len() as f32 + total;
        Color::new(r / count, g / count, b / count, 1.0)
    }
}
impl std::ops::Deref for Unit {
    type Target = HealthComp;
    fn deref(&self) -> &HealthComp {
        &self.health_comp
    }
}
impl std::ops::DerefMut for Unit {
    fn deref_mut(&mut self) -> &mut HealthComp {
        &mut self.health_comp
    }
}
