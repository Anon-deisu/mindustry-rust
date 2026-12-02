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
use std::collections::BTreeMap;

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
    units: &'a mut BTreeMap<EntityId, Unit>,
    combat: &'a mut CombatWorld,
    rules: &'a Rules,
    owner: AbilityTarget,
    owner_team: TeamId,
    events: &'a mut Vec<AbilityEvent>,
    delta: f32,
    headless: bool,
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
            environment_heat: self
                .rules
                .attributes
                .get(crate::world::meta::Attribute::HEAT),
            env: self.rules.env,
            network_client: false,
            headless: self.headless,
            fire_enabled: self.rules.fire,
            wave_team: self.rules.wave_team,
        };
        Puddles::deposit(self.world, tile, tile, liquid, amount, true, false, context);
    }
    fn effect(&mut self, name: &str, x: f32, y: f32, rotation: f32, parent: Option<EntityId>) {
        self.colored_effect(name, x, y, rotation, Color::WHITE, parent, None);
    }
    fn nearby_allied(&self, team: TeamId, x: f32, y: f32, range: f32) -> Vec<AbilityTarget> {
        let mut targets: Vec<_> = self
            .units
            .values()
            .filter(|u| u.team == team && u.added && u.within(x, y, range))
            .map(target)
            .collect();
        if self.owner_team == team && Mathf::dst2(self.owner.x, self.owner.y, x, y) < range * range
        {
            targets.push(self.owner);
        }
        targets
    }
    fn heal_unit(&mut self, id: EntityId, amount: f32) {
        self.units.get_mut(&id).unwrap().heal(amount);
    }
    fn sound(&mut self, name: &str, x: f32, y: f32, pitch: f32, volume: f32) {
        self.events.push(AbilityEvent::Sound {
            name: name.into(),
            x,
            y,
            pitch,
            volume,
        });
    }
    fn set_unit_shield(&mut self, id: EntityId, shield: f32, alpha: f32) {
        let unit = self.units.get_mut(&id).unwrap();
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
        self.combat.absorb(id, self.world);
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
        self.events.push(AbilityEvent::Effect {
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
    units: &mut BTreeMap<EntityId, Unit>,
    world: &mut World,
    combat: &mut CombatWorld,
    rules: &Rules,
    delta: f32,
    headless: bool,
    events: &mut Vec<AbilityEvent>,
) {
    let mut abilities = std::mem::take(&mut unit.abilities);
    for ability in &mut abilities {
        let owner = target(unit);
        let owner_team = unit.team;
        ability.update(
            unit,
            &mut UnitAbilityContext {
                world,
                units,
                combat,
                rules,
                owner,
                owner_team,
                events,
                delta,
                headless,
            },
            delta,
        );
    }
    unit.abilities = abilities;
}
pub(crate) fn death_abilities(
    unit: &mut Unit,
    units: &mut BTreeMap<EntityId, Unit>,
    world: &mut World,
    combat: &mut CombatWorld,
    rules: &Rules,
    headless: bool,
    events: &mut Vec<AbilityEvent>,
) {
    let mut abilities = std::mem::take(&mut unit.abilities);
    for ability in &mut abilities {
        let owner = target(unit);
        let owner_team = unit.team;
        ability.death(
            unit,
            &mut UnitAbilityContext {
                world,
                units,
                combat,
                rules,
                owner,
                owner_team,
                events,
                delta: 0.0,
                headless,
            },
        );
    }
    unit.abilities = abilities;
}
