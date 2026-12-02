// Source: core/src/mindustry/entities/comp/UnitComp.java
// Source: core/src/mindustry/entities/abilities/Ability.java
use crate::{
    ContentId, EntityId, TeamId, TilePosition,
    arc::{graphics::Color, math::Mathf},
    core::World,
    entities::{
        CombatWorld,
        abilities::{
            Ability, AbilityTarget, AbilityUnit, AbilityWorld, ShieldBullet, ShieldEffectData,
        },
        comp::unit_comp::Unit,
        puddles::{PuddleContext, Puddles},
    },
    game::Rules,
};

#[derive(Clone, Debug)]
pub enum AbilityEvent {
    Effect {
        name: String,
        x: f32,
        y: f32,
        rotation: f32,
        color: Color,
        parent: Option<EntityId>,
        data: Option<ShieldEffectData>,
    },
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
    fn shield_color(&self) -> Color {
        self.shield_color
    }
}
impl Unit {
    pub fn initialize_abilities(&mut self, rule_health: f32) {
        for ability in &self.abilities {
            if let Ability::ForceField(force) = ability {
                self.shield_comp.shield = force.max * rule_health;
            }
        }
    }
}
fn target(unit: &Unit) -> AbilityTarget {
    AbilityTarget {
        id: unit.id,
        unit_type: unit.type_id,
        x: unit.x,
        y: unit.y,
        health: unit.health,
        max_health: unit.max_health,
        shield: unit.shield_comp.shield,
        shield_color: unit.shield_color,
    }
}
struct UnitAbilityContext<'a> {
    world: &'a mut World,
    units: &'a mut crate::entities::UnitWorld,
    combat: &'a mut CombatWorld,
    rules: &'a Rules,
    owner: AbilityTarget,
    owner_team: TeamId,
    owner_hit_size: f32,
    delta: f32,
    headless: bool,
    network_client: bool,
    environment_heat: f32,
}
impl AbilityWorld for UnitAbilityContext<'_> {
    fn tile(&self, x: i32, y: i32) -> Option<TilePosition> {
        self.world.tile(x, y).map(|t| t.pos())
    }
    fn puddle(&self, tile: TilePosition) -> Option<(ContentId, f32)> {
        Puddles::get(self.world, tile).map(|p| (p.liquid, p.amount))
    }
    fn remove_puddle_liquid(&mut self, tile: TilePosition, amount: f32) {
        Puddles::remove_amount(self.world, tile, amount);
    }
    fn deposit(&mut self, tile: TilePosition, liquid: ContentId, amount: f32) {
        let context = PuddleContext {
            delta: self.delta,
            environment_heat: self.environment_heat,
            env: self.rules.env,
            network_client: self.network_client,
            headless: self.headless,
            fire_enabled: self.rules.fire,
            wave_team: self.rules.wave_team,
        };
        Puddles::deposit(
            self.world,
            self.combat,
            tile,
            tile,
            liquid,
            amount,
            true,
            false,
            context,
        );
    }
    fn effect(&mut self, name: &str, x: f32, y: f32, rotation: f32, parent: Option<EntityId>) {
        self.colored_effect(name, x, y, rotation, Color::WHITE, parent, None);
    }
    fn nearby_allied(&self, team: TeamId, x: f32, y: f32, range: f32) -> Vec<AbilityTarget> {
        let mut targets: Vec<_> = self
            .units
            .units
            .values()
            .filter(|u| u.team == team && u.added && u.within(x, y, range + u.hit_size / 2.0))
            .map(target)
            .collect();
        if self.owner_team == team
            && Mathf::dst2(self.owner.x, self.owner.y, x, y)
                < (range + self.owner_hit_size / 2.0).powi(2)
        {
            targets.push(self.owner);
        }
        targets
    }
    fn heal_unit(&mut self, id: EntityId, amount: f32) {
        self.units.units.get_mut(&id).unwrap().heal(amount);
    }
    fn sound(&mut self, name: &str, x: f32, y: f32, pitch: f32, volume: f32) {
        self.units.ability_events.push(AbilityEvent::Sound {
            name: name.into(),
            x,
            y,
            pitch,
            volume,
        });
    }
    fn set_unit_shield(&mut self, id: EntityId, shield: f32, alpha: f32) {
        let unit = self.units.units.get_mut(&id).unwrap();
        unit.shield_comp.shield = shield;
        unit.shield_comp.shield_alpha = alpha;
    }
    fn unit_health_multiplier(&self, team: TeamId) -> f32 {
        self.rules.unit_health(team)
    }
    fn bullets_in_rect(&self, x: f32, y: f32, width: f32, height: f32) -> Vec<ShieldBullet> {
        self.combat
            .bullets
            .values()
            .filter(|b| b.x >= x && b.x <= x + width && b.y >= y && b.y <= y + height)
            .map(|b| {
                let def = &self.combat.bullet_types[b.type_id as usize];
                ShieldBullet {
                    id: b.id,
                    team: b.team,
                    x: b.x,
                    y: b.y,
                    absorbable: def.absorbable,
                    shield_damage: def.shield_damage(b),
                }
            })
            .collect()
    }
    fn absorb_bullet(&mut self, id: EntityId) {
        self.combat.absorb_with_units(
            id,
            self.world,
            &mut crate::entities::UnitCombatAccess::new(self.units, self.rules),
        );
    }
    fn colored_effect(
        &mut self,
        name: &str,
        x: f32,
        y: f32,
        rotation: f32,
        color: Color,
        parent: Option<EntityId>,
        data: Option<ShieldEffectData>,
    ) {
        self.units.ability_events.push(AbilityEvent::Effect {
            name: name.into(),
            x,
            y,
            rotation,
            color,
            parent,
            data,
        });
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
    rules: &Rules,
    delta: f32,
) {
    let mut abilities = std::mem::take(&mut unit.abilities);
    for ability in &mut abilities {
        let owner = target(unit);
        let owner_team = unit.team;
        let owner_hit_size = unit.hit_size;
        let (headless, network_client, environment_heat) =
            (units.headless, units.network_client, units.environment_heat);
        ability.update(
            unit,
            &mut UnitAbilityContext {
                world,
                units,
                combat,
                rules,
                owner,
                owner_team,
                owner_hit_size,
                delta,
                headless,
                network_client,
                environment_heat,
            },
            delta,
        );
    }
    unit.abilities = abilities;
}
pub(crate) fn death_abilities(
    unit: &mut Unit,
    units: &mut crate::entities::UnitWorld,
    world: &mut World,
    combat: &mut CombatWorld,
    rules: &Rules,
) {
    let mut abilities = std::mem::take(&mut unit.abilities);
    for ability in &mut abilities {
        let owner = target(unit);
        let owner_team = unit.team;
        let owner_hit_size = unit.hit_size;
        let (headless, network_client, environment_heat, delta) = (
            units.headless,
            units.network_client,
            units.environment_heat,
            units.last_delta,
        );
        ability.death(
            unit,
            &mut UnitAbilityContext {
                world,
                units,
                combat,
                rules,
                owner,
                owner_team,
                owner_hit_size,
                delta,
                headless,
                network_client,
                environment_heat,
            },
        );
    }
    unit.abilities = abilities;
}
impl crate::entities::abilities::move_effect_ability::MoveEffectUnit for Unit {
    fn velocity(&self) -> (f32, f32) {
        (self.vel.x, self.vel.y)
    }
    fn in_fog_to_player(&self) -> bool {
        self.hidden_in_fog
    }
}
impl crate::entities::abilities::move_effect_ability::MoveEffectWorld for UnitAbilityContext<'_> {
    fn headless(&self) -> bool {
        self.headless
    }
    fn team_color(&self, team: TeamId) -> Color {
        crate::game::Team::get(team as i32).color
    }
}
impl crate::entities::abilities::spawn_death_ability::SpawnDeathWorld for UnitAbilityContext<'_> {
    fn is_client(&self) -> bool {
        self.network_client
    }
    fn random_int_max(&mut self, max: i32) -> i32 {
        self.world.rng.random_int(0, max)
    }
    fn random_max(&mut self, max: f32) -> f32 {
        self.world.rng.random_max(max)
    }
    fn random_signed(&mut self, amount: f32) -> f32 {
        self.world.rng.range(amount)
    }
    fn spawn_unit(&mut self, unit_type: ContentId, team: TeamId, x: f32, y: f32) -> EntityId {
        self.units.spawn_with_rng(
            unit_type,
            team,
            x,
            y,
            0.0,
            &mut self.world.rng,
            |_, _, _| {},
        )
    }
    fn set_unit_rotation(&mut self, id: EntityId, rotation: f32) {
        self.units.units.get_mut(&id).unwrap().rotation = rotation;
    }
}

impl crate::entities::abilities::status_field_ability::StatusFieldUnit for Unit {
    fn is_shooting(&self) -> bool {
        self.is_shooting
    }
}
impl crate::entities::abilities::status_field_ability::StatusFieldWorld for UnitAbilityContext<'_> {
    type Unit = Unit;
    fn apply_status(
        &mut self,
        owner: &mut Unit,
        target: EntityId,
        effect: ContentId,
        duration: f32,
    ) {
        if owner.id == target {
            owner.apply_status(
                effect,
                duration,
                self.units.unit_type(owner.type_id),
                &self.units.status_effects,
                self.rules.wave_team,
                &mut self.world.rng,
            );
        } else {
            self.units.apply_status(
                target,
                effect,
                duration,
                self.rules.wave_team,
                &mut self.world.rng,
            );
        }
    }
}
