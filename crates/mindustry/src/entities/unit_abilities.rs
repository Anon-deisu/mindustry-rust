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
    fn unit_type(&self) -> crate::ctype::ContentRef {
        self.type_ref().clone()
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
        for ability in &self.abilities {
            match &**ability {
                Ability::ForceField(force) => self.shield_comp.shield = force.max * rule_health,
                Ability::ShieldArc(arc) => arc.base.data.set(arc.max * rule_health),
                _ => {}
            }
        }
    }
}
fn target(unit: &Unit, definition: &crate::type_::UnitType) -> AbilityTarget {
    AbilityTarget {
        reference: unit.unit_ref(),
        id: unit.id,
        unit_type: unit.type_ref().clone(),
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
    fn tile(&self, x: i32, y: i32) -> Option<TilePosition> {
        self.world.tile(x, y).map(|t| t.pos())
    }
    fn puddle(&self, tile: TilePosition) -> Option<(crate::ctype::ContentRef, f32)> {
        Puddles::get(self.world, tile)
            .and_then(|puddle| puddle.liquid.clone().map(|liquid| (liquid, puddle.amount)))
    }
    fn remove_puddle_liquid(&mut self, tile: TilePosition, amount: f32) {
        Puddles::remove_amount(self.world, tile, amount);
    }
    fn deposit(
        &mut self,
        owner: &mut Unit,
        tile: TilePosition,
        liquid: &crate::ctype::ContentRef,
        amount: f32,
    ) -> std::io::Result<()> {
        let context = PuddleContext {
            delta: self.delta,
            environment_heat: self.environment_heat,
            env: self.frame.state.rules.borrow().env,
            network_client: self.network_client,
            headless: self.headless,
            fire_enabled: self.frame.state.rules.borrow().fire,
            wave_team: self.frame.state.rules.borrow().wave_team,
        };
        Puddles::deposit_ref(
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
                        .then(|| target(unit, self.units.resolve_unit_type(unit.type_ref())))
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
        self.frame.services.sound_at(
            &mut self.world.rng, name, x, y, pitch, volume,
        );
    }
    fn set_unit_shield(&mut self, reference: &super::unit_ref::UnitRef, shield: f32, alpha: f32) {
        let unit = self.units.resolve_ref_mut(self.world, reference, None);
        unit.shield_comp.shield = shield;
        unit.shield_comp.shield_alpha = alpha;
    }
    fn unit_health_multiplier(&self, team: TeamId) -> f32 {
        self.frame.state.rules.borrow().unit_health(team)
    }
    fn unit_shield_color(&self, owner: &impl AbilityUnit) -> Color {
        self.units
            .resolve_unit_type(&owner.unit_type())
            .shield_color
            .unwrap_or(crate::game::Team::get(owner.team().into()).color)
    }
    fn bullets_in_rect(&self, x: f32, y: f32, width: f32, height: f32) -> Vec<ShieldBullet> {
        self.combat
            .intersect_bullets(Rect::new(x, y, width, height))
            .into_iter()
            .map(|id| {
                let b = self.combat.bullet_ref(id);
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
    fn absorb_bullet(&mut self, owner: &mut Unit, id: EntityId) -> std::io::Result<()> {
        self.combat.absorb_with_owner(
            id,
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
            None => parent.as_ref().map(|reference| AbilityHealthRef::Unit(reference.clone())),
            Some(_) => None,
        };
        let parent_id = match parent_object {
            Some(AbilityHealthRef::Unit(reference)) => Some(reference.id()),
            Some(AbilityHealthRef::Building(reference)) => Some(reference.current_id()),
            None => None,
        };
        let data: Option<EffectData> = match data {
            Some(ShieldEffectData::Block(block)) => Some(std::rc::Rc::new(BlockEffectData { block })),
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
            |_| parent_data.as_ref().and_then(|data| {
                crate::entities::effect::strong_position_parent(
                    data, self.world, self.units, Some(owner),
                )
            }),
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
    // Java's enhanced-for retains the original array and every Ability object
    // even if a synchronous callback replaces unit.abilities.
    let abilities = unit.abilities.clone();
    let mut result = Ok(());
    for ability in &abilities {
        let (headless, network_client, environment_heat) =
            (units.headless, units.network_client, units.environment_heat);
        result = ability.update(
            unit,
            &mut UnitAbilityContext {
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
        if result.is_err() {
            break;
        }
    }
    result
}
pub(crate) fn death_abilities(
    unit: &mut Unit,
    units: &mut crate::entities::UnitWorld,
    world: &mut World,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
) -> std::io::Result<()> {
    // Java's enhanced-for retains the original array and every Ability object
    // even if a synchronous callback replaces unit.abilities.
    let abilities = unit.abilities.clone();
    let mut result = Ok(());
    for ability in &abilities {
        let (headless, network_client, environment_heat, delta) = (
            units.headless,
            units.network_client,
            units.environment_heat,
            units.last_delta,
        );
        result = ability.death(
            unit,
            &mut UnitAbilityContext {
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
        if result.is_err() {
            break;
        }
    }
    result
}
impl crate::entities::abilities::move_effect_ability::MoveEffectUnit for Unit {
    fn velocity(&self) -> (f32, f32) {
        (self.vel.x, self.vel.y)
    }
    fn in_fog_to_player(&self) -> bool {
        self.hidden_in_fog
    }
}
impl crate::entities::abilities::move_effect_ability::MoveEffectWorld
    for UnitAbilityContext<'_, '_, '_>
{
    fn headless(&self) -> bool {
        self.headless
    }
    fn team_color(&self, team: TeamId) -> Color {
        crate::game::Team::get(team as i32).color
    }
}
impl crate::entities::abilities::spawn_death_ability::SpawnDeathWorld
    for UnitAbilityContext<'_, '_, '_>
{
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
    fn spawn_unit(
        &mut self,
        unit_type: &crate::ctype::ContentRef,
        team: TeamId,
        x: f32,
        y: f32,
    ) -> std::io::Result<super::UnitRef> {
        self.units.spawn_ref_type(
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
    fn set_unit_rotation(&mut self, reference: &super::UnitRef, rotation: f32) {
        self.units.resolve_ref_mut(self.world, reference, None).rotation = rotation;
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
        effect: &crate::type_::StatusEffectRef,
        duration: f32,
    ) -> std::io::Result<()> {
        let wave_team = self.frame.state.rules.borrow().wave_team;
        self.units.apply_status_ref(
            self.world,
            self.combat,
            target,
            effect,
            duration,
            wave_team,
            Some(owner),
            self.frame,
        )
    }
    fn status_position(&self, owner: &Unit, target: &super::unit_ref::UnitRef) -> (f32, f32) {
        let unit = self.units.resolve_ref(self.world, target, Some(owner));
        (unit.x, unit.y)
    }
}
