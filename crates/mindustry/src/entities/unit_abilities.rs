// Source: core/src/mindustry/entities/comp/UnitComp.java
// Source: core/src/mindustry/entities/abilities/Ability.java
use crate::{
    ContentId, EntityId, TeamId, TilePosition,
    arc::{
        graphics::Color,
        math::{Mathf, geom::Rect},
    },
    core::World,
    core::runtime_context::UnitFrameContext,
    entities::{
        CombatWorld,
        abilities::{
            Ability, AbilityHealthRef, AbilityTarget, AbilityUnit, AbilityWorld, ShieldBullet,
            ShieldEffectData,
        },
        comp::unit_comp::Unit,
        effect::{BlockEffectData, EffectData},
        entity_pool::EntityHandle,
        puddles::{PuddleContext, Puddles},
    },
};

#[derive(Clone, Debug)]
pub enum AbilityEvent {
    Sound {
        name: String,
        x: f32,
        y: f32,
        pitch: f32,
        volume: f32,
    },
}
impl AbilityUnit for Unit {
    fn id(&self) -> EntityId {
        self.id
    }
    fn unit_ref(&self) -> super::unit_ref::UnitRef {
        Unit::unit_ref(self)
    }
    fn unit_type(&self) -> ContentId {
        self.type_id
    }
    fn team(&self) -> TeamId {
        self.team
    }
    fn health(&self) -> f32 {
        self.health
    }
    fn max_health(&self) -> f32 {
        self.max_health
    }
    fn heal(&mut self, amount: f32) {
        Unit::heal(self, amount)
    }
    fn is_flying(&self) -> bool {
        Unit::is_flying(self)
    }
    fn hit_size(&self) -> f32 {
        self.hit_size
    }
    fn tile_position(&self) -> (i32, i32) {
        (self.tile_x(), self.tile_y())
    }
    fn position(&self) -> (f32, f32) {
        (self.x, self.y)
    }
    fn rotation(&self) -> f32 {
        self.rotation
    }
    fn shield(&self) -> f32 {
        self.shield_comp.shield
    }
    fn set_shield(&mut self, value: f32) {
        self.shield_comp.shield = value;
    }
    fn set_shield_alpha(&mut self, value: f32) {
        self.shield_comp.shield_alpha = value;
    }
}
impl Unit {
    pub fn initialize_abilities(&mut self, rule_health: f32) {
        for ability in &mut self.abilities {
            match ability {
                Ability::ForceField(force) => self.shield_comp.shield = force.max,
                Ability::ShieldArc(arc) => arc.base.data = arc.max * rule_health,
                _ => {}
            }
        }
    }
}
fn target(unit: &Unit, definition: &crate::type_::UnitType) -> AbilityTarget {
    AbilityTarget {
        reference: unit.unit_ref(),
        id: unit.id,
        unit_type: unit.type_id,
        x: unit.x,
        y: unit.y,
        health: unit.health,
        max_health: unit.max_health,
        shield: unit.shield_comp.shield,
        shield_color: definition
            .shield_color
            .unwrap_or(crate::game::Team::get(unit.team.into()).color),
    }
}
pub(crate) struct UnitAbilityContext<'a, 'frame, 'services> {
    active_index: usize,
    pub(crate) world: &'a mut World,
    pub(crate) units: &'a mut crate::entities::UnitWorld,
    pub(crate) combat: &'a mut CombatWorld,
    pub(crate) frame: &'a mut UnitFrameContext<'frame, 'services>,
    pub(crate) delta: f32,
    pub(crate) headless: bool,
    pub(crate) network_client: bool,
    pub(crate) environment_heat: f32,
}
impl AbilityWorld for UnitAbilityContext<'_, '_, '_> {
    type Unit = Unit;
    fn active_ability<'a>(&self, unit: &'a mut Unit) -> &'a mut Ability {
        &mut unit.abilities[self.active_index]
    }
    fn tile(&self, x: i32, y: i32) -> Option<TilePosition> {
        self.world.tile(x, y).map(|t| t.pos())
    }
    fn puddle(&self, tile: TilePosition) -> Option<(ContentId, f32)> {
        Puddles::get(self.world, tile).map(|p| (p.liquid, p.amount))
    }
    fn remove_puddle_liquid(&mut self, tile: TilePosition, amount: f32) {
        Puddles::remove_amount(self.world, tile, amount);
    }
    fn deposit(
        &mut self,
        owner: &mut Unit,
        tile: TilePosition,
        liquid: ContentId,
        amount: f32,
    ) -> std::io::Result<()> {
        let context = PuddleContext {
            delta: self.delta,
            environment_heat: self.environment_heat,
            env: self.frame.state.rules.env,
            network_client: self.network_client,
            headless: self.headless,
            fire_enabled: self.frame.state.rules.fire,
            wave_team: self.frame.state.rules.wave_team,
        };
        Puddles::deposit(
            self.world,
            self.combat,
            &mut crate::entities::UnitCombatAccess::new(self.units),
            self.frame,
            tile,
            tile,
            liquid,
            amount,
            true,
            false,
            context,
            Some(owner),
        )
    }
    fn effect(
        &mut self,
        owner: &Unit,
        name: &str,
        x: f32,
        y: f32,
        rotation: f32,
        parent: Option<super::UnitRef>,
    ) {
        self.colored_effect(owner, name, x, y, rotation, Color::WHITE, parent, None);
    }
    fn nearby_allied(
        &self,
        owner: &impl AbilityUnit,
        team: TeamId,
        x: f32,
        y: f32,
        range: f32,
    ) -> Vec<AbilityTarget> {
        let owner_reference = owner.unit_ref();
        let (ox, oy) = owner.position();
        let size = owner.hit_size();
        let references = self.units.unit_index.intersect_with(
            Some(team),
            Rect::new(x - range, y - range, range * 2.0, range * 2.0),
            |reference| {
                if reference == &owner_reference {
                    Rect::new(ox - size / 2.0, oy - size / 2.0, size, size)
                } else {
                    let unit = self.units.resolve_ref(self.world, reference, None);
                    unit.hitbox.hitbox(unit.x, unit.y)
                }
            },
        );
        references
            .into_iter()
            .filter_map(|reference| {
                if reference == owner_reference {
                    (Mathf::dst2(ox, oy, x, y) < (range + size / 2.0).powi(2)).then(|| {
                        AbilityTarget {
                            reference,
                            id: owner.id(),
                            unit_type: owner.unit_type(),
                            x: ox,
                            y: oy,
                            health: owner.health(),
                            max_health: owner.max_health(),
                            shield: owner.shield(),
                            shield_color: self.unit_shield_color(owner),
                        }
                    })
                } else {
                    let unit = self.units.resolve_ref(self.world, &reference, None);
                    unit.within(x, y, range + unit.hit_size / 2.0)
                        .then(|| target(unit, self.units.unit_type(unit.type_id)))
                }
            })
            .collect()
    }
    fn heal_unit(&mut self, reference: &super::unit_ref::UnitRef, amount: f32) {
        self.units
            .resolve_ref_mut(self.world, reference, None)
            .heal(amount);
    }
    fn sound(&mut self, name: &str, x: f32, y: f32, pitch: f32, volume: f32) {
        if self.headless {
            return;
        }
        self.units.ability_events.push(AbilityEvent::Sound {
            name: name.into(),
            x,
            y,
            pitch,
            volume,
        });
    }
    fn set_unit_shield(&mut self, reference: &super::unit_ref::UnitRef, shield: f32, alpha: f32) {
        let unit = self.units.resolve_ref_mut(self.world, reference, None);
        unit.shield_comp.shield = shield;
        unit.shield_comp.shield_alpha = alpha;
    }
    fn unit_health_multiplier(&self, team: TeamId) -> f32 {
        self.frame.state.rules.unit_health(team)
    }
    fn unit_shield_color(&self, owner: &impl AbilityUnit) -> Color {
        self.units
            .unit_type(owner.unit_type())
            .shield_color
            .unwrap_or(crate::game::Team::get(owner.team().into()).color)
    }
    fn bullets_in_rect(&self, x: f32, y: f32, width: f32, height: f32) -> Vec<EntityHandle> {
        self.combat
            .intersect_bullet_refs(Rect::new(x, y, width, height))
    }
    fn shield_bullet(&self, handle: &EntityHandle) -> ShieldBullet {
        let bullet = self.combat.captured_bullet_ref(handle);
        let definition = &self.combat.bullet_types[bullet.type_id as usize];
        ShieldBullet {
            team: bullet.team,
            x: bullet.x,
            y: bullet.y,
            delta_x: bullet.delta_x,
            delta_y: bullet.delta_y,
            vel_x: bullet.vel.x,
            vel_y: bullet.vel.y,
            absorbable: definition.absorbable,
            reflectable: definition.reflectable,
            damage: bullet.damage,
            shield_damage: definition.shield_damage(bullet),
            lifetime: bullet.lifetime,
        }
    }
    fn absorb_bullet(&mut self, owner: &mut Unit, handle: &EntityHandle) -> std::io::Result<()> {
        self.combat.absorb_with_owner(
            handle,
            self.world,
            &mut crate::entities::UnitCombatAccess::new(self.units),
            owner,
            self.frame,
        )
    }
    fn colored_effect(
        &mut self,
        owner: &Unit,
        name: &str,
        x: f32,
        y: f32,
        rotation: f32,
        color: Color,
        parent: Option<super::UnitRef>,
        data: Option<ShieldEffectData>,
    ) {
        // Effect.add derives its ChildComp parent from the same Posc object
        // supplied as data. Resolve its transform only when add runs, including
        // the owner currently borrowed out during its ability callback.
        let parent_object = match &data {
            Some(ShieldEffectData::Unit(reference)) => {
                Some(AbilityHealthRef::Unit(reference.clone()))
            }
            Some(ShieldEffectData::Target(reference)) => Some(reference.clone()),
            None => parent
                .as_ref()
                .map(|reference| AbilityHealthRef::Unit(reference.clone())),
            Some(_) => None,
        };
        let parent_id = match parent_object {
            Some(AbilityHealthRef::Unit(reference)) => Some(reference.id()),
            Some(AbilityHealthRef::Building(reference)) => Some(reference.current_id()),
            None => None,
        };
        let data: Option<EffectData> = match data {
            Some(ShieldEffectData::Block(block)) => {
                Some(std::rc::Rc::new(BlockEffectData { block }))
            }
            Some(ShieldEffectData::Integer(value)) => Some(std::rc::Rc::new(value)),
            Some(data) => Some(std::rc::Rc::new(data)),
            None => parent.map(|reference| std::rc::Rc::new(reference) as EffectData),
        };
        let parent_data = data.clone();
        self.frame.emit_effect_data_with_parent(
            &self.world.timers,
            name,
            x,
            y,
            rotation,
            color,
            data,
            parent_id,
            |_| {
                parent_data.as_ref().and_then(|data| {
                    crate::entities::effect::strong_position_parent(
                        data,
                        self.world,
                        self.units,
                        Some(owner),
                    )
                })
            },
        );
    }
    fn random_range(&mut self, min: f32, max: f32) -> f32 {
        self.world.rng.random(min, max)
    }
    fn random_max(&mut self, max: f32) -> f32 {
        self.world.rng.random_max(max)
    }
    fn random_signed(&mut self, amount: f32) -> f32 {
        self.world.rng.range(amount)
    }
    fn chance_delta(&mut self, chance: f64, delta: f32) -> bool {
        Mathf::chance_delta(&mut self.world.rng, chance, delta)
    }
}
pub(crate) fn update_abilities(
    unit: &mut Unit,
    units: &mut crate::entities::UnitWorld,
    world: &mut World,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    delta: f32,
) -> std::io::Result<()> {
    for index in 0..unit.abilities.len() {
        let mut ability = unit.abilities[index].take_slot();
        let (headless, network_client, environment_heat) =
            (units.headless, units.network_client, units.environment_heat);
        let result = ability.update(
            unit,
            &mut UnitAbilityContext {
                active_index: index,
                world,
                units,
                combat,
                frame,
                delta,
                headless,
                network_client,
                environment_heat,
            },
            delta,
        );
        unit.abilities[index] = ability;
        result?;
    }
    Ok(())
}
pub(crate) fn death_abilities(
    unit: &mut Unit,
    units: &mut crate::entities::UnitWorld,
    world: &mut World,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
) -> std::io::Result<()> {
    for index in 0..unit.abilities.len() {
        let mut ability = unit.abilities[index].take_slot();
        let (headless, network_client, environment_heat, delta) = (
            units.headless,
            units.network_client,
            units.environment_heat,
            units.last_delta,
        );
        let result = ability.death(
            unit,
            &mut UnitAbilityContext {
                active_index: index,
                world,
                units,
                combat,
                frame,
                delta,
                headless,
                network_client,
                environment_heat,
            },
        );
        unit.abilities[index] = ability;
        result?;
    }
    Ok(())
}
impl crate::entities::abilities::move_effect_ability::MoveEffectUnit for Unit {
    fn velocity(&self) -> (f32, f32) {
        (self.vel.x, self.vel.y)
    }
}
impl crate::entities::abilities::move_effect_ability::MoveEffectWorld
    for UnitAbilityContext<'_, '_, '_>
{
    fn headless(&self) -> bool {
        self.headless
    }
    fn in_fog_to_player(&self, unit: &Unit) -> bool {
        let player = self.frame.services.local_player_id.unwrap();
        crate::input::command_selection_queries::unit_in_fog(
            unit,
            self.frame.players.player(player).team,
            self.frame.fog,
            &self.frame.state.rules,
            self.frame.state.is_campaign(),
        )
    }
    fn team_color(&self, team: TeamId) -> Color {
        crate::game::Team::get(team as i32).color
    }
}
impl crate::entities::abilities::spawn_death_ability::SpawnDeathWorld
    for UnitAbilityContext<'_, '_, '_>
{
    fn is_client(&self) -> bool {
        self.frame.services.net.client()
    }
    fn random_int_max(&mut self, max: i32) -> i32 {
        // Mathf.random(randAmount) consumes a draw even when randAmount is zero.
        self.world.rng.random_int_max(max)
    }
    fn random_max(&mut self, max: f32) -> f32 {
        self.world.rng.random_max(max)
    }
    fn random_signed(&mut self, amount: f32) -> f32 {
        self.world.rng.range(amount)
    }
    fn spawn_unit(
        &mut self,
        unit_type: ContentId,
        team: TeamId,
        x: f32,
        y: f32,
    ) -> std::io::Result<super::UnitRef> {
        self.units.spawn_ref(
            unit_type,
            team,
            x,
            y,
            0.0,
            &mut crate::entities::unit_creation::UnitCreateContext {
                world: self.world,
                frame: self.frame,
            },
        )
    }
    fn set_unit_rotation(&mut self, unit: &super::UnitRef, rotation: f32) {
        self.units.resolve_ref_mut(self.world, unit, None).rotation = rotation;
    }
}

impl crate::entities::abilities::status_field_ability::StatusFieldUnit for Unit {
    fn is_shooting(&self) -> bool {
        self.is_shooting
    }
}
impl crate::entities::abilities::energy_field_ability::EnergyFieldUnit for Unit {
    fn damage_multiplier(&self) -> f32 {
        self.damage_multiplier
    }
}
impl crate::entities::abilities::armor_plate_ability::ArmorPlateUnit for Unit {
    fn add_health_multiplier(&mut self, multiplier: f32) {
        self.health_multiplier += multiplier;
    }
}
impl crate::entities::abilities::status_field_ability::StatusFieldWorld
    for UnitAbilityContext<'_, '_, '_>
{
    fn apply_status(
        &mut self,
        owner: &mut Unit,
        target: &super::unit_ref::UnitRef,
        effect: ContentId,
        duration: f32,
    ) {
        if &owner.unit_ref() == target {
            owner.apply_status(
                effect,
                duration,
                self.units.unit_type(owner.type_id),
                &self.units.status_effects,
                self.frame.state.rules.wave_team,
                &mut self.world.rng,
                &self.world.timers,
                self.frame,
            );
        } else {
            self.units.apply_status_ref(
                self.world,
                target,
                effect,
                duration,
                self.frame.state.rules.wave_team,
                None,
                self.frame,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc::settings::Settings,
        content::fx::Fx,
        core::{
            Logic,
            net_server::NetServer,
            runtime_context::{RuntimePlayerUnitResolver, RuntimeServices},
        },
        entities::abilities::MoveEffectAbility,
        game::{Universe, team::{CRUX, SHARDED}},
        graphics::Viewport,
        net::{Net, administration::Administration},
        service::AchievementContext,
        type_::UnitType,
        world::{Block, BlockClass, BlockStore},
    };

    #[test]
    fn unit_fog_live_move_effect_keeps_elapsed_time_until_revealed() -> std::io::Result<()> {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut logic = Logic::new(World::new(blocks, 0, 0), Vec::new(), 1);
        Fx::load(&mut logic.effects);
        logic.state.rules.fog = true;
        logic.fog.world_loaded(9, 9);
        let player = logic.players.create();
        logic.players.player_mut(player).team = SHARDED;
        let mut settings = Settings::new();
        let mut services = RuntimeServices {
            announcements: None,
            announcement_text: None,
            events: Default::default(),
            script_runtime: None,
            script_bundle: None,
            net: &mut Net::default(),
            net_server: &mut NetServer::new(Administration::load(&settings)?, false),
            net_client: None,
            planets: &mut [],
            presets: &[],
            universe: &mut Universe::new(&settings, 0),
            registry: &Default::default(),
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
            local_player_id: Some(player),
            command_selection: None,
            headless: false,
            effect_viewport: Some(Viewport {
                x: 32.0,
                y: 32.0,
                width: 72.0,
                height: 72.0,
            }),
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
        let mut unit = Unit::new(1, &UnitType::new(0, "missile"), CRUX);
        unit.x = 32.0;
        unit.y = 32.0;
        unit.vel.x = 1.0;
        let mut ability = MoveEffectAbility::default();
        let mut context = UnitAbilityContext {
            active_index: 0,
            world: &mut logic.world,
            units: &mut logic.units,
            combat: &mut logic.combat,
            frame: &mut frame,
            delta: 1.0,
            headless: false,
            network_client: false,
            environment_heat: 0.0,
        };
        ability.update(&unit, &mut context, 3.0);
        assert!(context.frame.effects.states.is_empty());
        assert_eq!(ability.counter, 3.0);
        unit.hidden_in_fog = true;
        context.frame.fog.ensure_team(SHARDED).read.set_range(40, 41);
        ability.update(&unit, &mut context, 1.0);
        assert_eq!(context.frame.effects.states.len(), 1);
        assert_eq!(ability.counter, 1.0);
        context.frame.fog.ensure_team(SHARDED).read.clear();
        context.frame.players.player_mut(player).team = CRUX;
        ability.update(&unit, &mut context, 2.0);
        assert_eq!(context.frame.effects.states.len(), 2);
        Ok(())
    }
}
