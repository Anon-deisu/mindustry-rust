// Source: core/src/mindustry/entities/comp/PlayerComp.java
use crate::{
    ContentId, EntityId, TeamId,
    arc::graphics::Color,
    core::World,
    entities::{
        UnitWorld,
        units::{
            BuildPlan,
            unit_controller::{UnitControllerKind, assign_kind},
        },
    },
    game::{GameState, Rules, Team, team::SHARDED},
    world::Building,
};

#[derive(Clone, Debug)]
pub enum PlayerEvent {
    UnitChanged {
        player: EntityId,
        unit: Option<EntityId>,
    },
}

/// The player owns a reference to a canonical live unit, never a second unit.
pub struct Player {
    pub id: EntityId,
    pub x: f32,
    pub y: f32,
    pub unit: Option<EntityId>,
    pub team: TeamId,
    pub typing: bool,
    pub shooting: bool,
    pub boosting: bool,
    pub selected_block: Option<ContentId>,
    pub selected_rotation: i32,
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub last_command: Option<ContentId>,
    pub admin: bool,
    pub name: String,
    pub color: Color,
    pub locale: String,
    pub death_timer: f32,
    pub last_text: String,
    pub text_fade_time: f32,
    pub ping_x: f32,
    pub ping_y: f32,
    pub ping_time: f32,
    pub ping_text: Option<String>,
    pub local: bool,
    pub added: bool,
    pub last_preview_plan_group: i32,
    pub last_preview_plan_group_server: i32,
    pub last_preview_plan_timestamp: i64,
    pub receiving_new_plan_group: bool,
    pub preview_plans_current: Vec<BuildPlan>,
    pub preview_plans_assembling: Vec<BuildPlan>,
    pub preview_plans_dirty: bool,
    pub events: Vec<PlayerEvent>,
    just_switch_from: Option<EntityId>,
    just_switch_to: Option<EntityId>,
}
impl Player {
    pub const DEATH_DELAY: f32 = 60.0;
    pub const PING_DURATION: f32 = 20.0 * 60.0;
    pub fn new(id: EntityId) -> Self {
        Self {
            id,
            x: 0.0,
            y: 0.0,
            unit: None,
            team: SHARDED,
            typing: false,
            shooting: false,
            boosting: false,
            selected_block: None,
            selected_rotation: 0,
            mouse_x: 0.0,
            mouse_y: 0.0,
            last_command: None,
            admin: false,
            name: "frog".into(),
            color: Color::new(0.0, 0.0, 0.0, 0.0),
            locale: "en".into(),
            death_timer: 0.0,
            last_text: String::new(),
            text_fade_time: 0.0,
            ping_x: 0.0,
            ping_y: 0.0,
            ping_time: 0.0,
            ping_text: None,
            local: false,
            added: false,
            last_preview_plan_group: -1,
            last_preview_plan_group_server: -1,
            last_preview_plan_timestamp: 0,
            receiving_new_plan_group: false,
            preview_plans_current: Vec::new(),
            preview_plans_assembling: Vec::new(),
            preview_plans_dirty: false,
            events: Vec::new(),
            just_switch_from: None,
            just_switch_to: None,
        }
    }
    pub fn dead(&self, units: &UnitWorld) -> bool {
        self.unit
            .and_then(|id| units.units.get(&id))
            .is_none_or(|unit| !unit.is_valid())
    }
    pub fn is_builder(&self, units: &UnitWorld) -> bool {
        self.unit
            .and_then(|id| units.units.get(&id))
            .is_some_and(|unit| {
                units.unit_type(unit.type_id).build_speed > 0.0 && unit.build_speed_multiplier > 0.0
            })
    }
    pub fn core<'a>(&self, state: &GameState, world: &'a World) -> Option<&'a Building> {
        Team::get(self.team.into()).core(&state.teams, world)
    }
    pub fn closest_core<'a>(&self, state: &GameState, world: &'a World) -> Option<&'a Building> {
        state.teams.closest_core(self.x, self.y, self.team, world)
    }
    pub fn set_team(&mut self, team: TeamId, units: &mut UnitWorld) {
        self.team = team;
        if let Some(unit) = self.unit.and_then(|id| units.units.get_mut(&id)) {
            unit.team = team;
        }
    }
    /// UnitChangeEvent is retained for the input/render/network listeners.
    pub fn set_unit(&mut self, next: Option<EntityId>, units: &mut UnitWorld, rules: &Rules) {
        if self.local
            && next == self.just_switch_from
            && self.just_switch_from.is_some()
            && self.just_switch_to.is_some()
        {
            return;
        }
        if self.unit == next {
            return;
        }
        if let Some(old) = self.unit {
            if let Some(unit) = units.units.get(&old) {
                let kind = assign_kind(units.unit_type(unit.type_id), unit.team, rules);
                units.units.get_mut(&old).unwrap().controller = kind;
            }
        }
        self.unit = next;
        if let Some(id) = next {
            let unit = units
                .units
                .get_mut(&id)
                .expect("The controlled unit belongs to UnitWorld");
            unit.team = self.team;
            unit.controller = UnitControllerKind::Player(self.id);
            unit.local = self.local;
            self.x = unit.x;
            self.y = unit.y;
            if self.local {
                self.selected_block = None;
            }
        }
        self.events.push(PlayerEvent::UnitChanged {
            player: self.id,
            unit: next,
        });
    }
    pub fn reset(&mut self, units: &mut UnitWorld, rules: &Rules) {
        self.team = rules.default_team;
        self.admin = false;
        self.typing = false;
        self.text_fade_time = 0.0;
        self.x = 0.0;
        self.y = 0.0;
        self.last_preview_plan_timestamp = 0;
        self.last_preview_plan_group = -1;
        self.last_preview_plan_group_server = -1;
        self.preview_plans_current.clear();
        self.preview_plans_assembling.clear();
        self.receiving_new_plan_group = false;
        self.preview_plans_dirty = false;
        if !self.dead(units) {
            self.set_unit(None, units, rules);
        }
    }
    pub fn handle_preview_plans(
        &mut self,
        group_id: i32,
        plans: Option<&[BuildPlan]>,
        now_millis: i64,
    ) {
        if group_id > self.last_preview_plan_group {
            self.preview_plans_assembling.clear();
            self.last_preview_plan_group = group_id;
            self.receiving_new_plan_group = true;
            self.last_preview_plan_timestamp = now_millis;
        } else if group_id < self.last_preview_plan_group || !self.receiving_new_plan_group {
            return;
        }
        if let Some(plans) = plans {
            let added = plans.len().min(1000 - self.preview_plans_assembling.len());
            self.preview_plans_assembling
                .extend_from_slice(&plans[..added]);
        }
    }
    pub fn preview_plans(&mut self, now_millis: i64) -> &[BuildPlan] {
        if now_millis - self.last_preview_plan_timestamp >= 100 && self.receiving_new_plan_group {
            self.receiving_new_plan_group = false;
            self.preview_plans_dirty = true;
            self.preview_plans_current.clear();
            self.preview_plans_current
                .append(&mut self.preview_plans_assembling);
        }
        &self.preview_plans_current
    }
    pub fn plain_name(&self) -> String {
        crate::arc::util::strings::strip_colors(&self.name)
    }
    pub fn colored_name(&self) -> String {
        format!("[#{}]{}", self.color.to_string().to_uppercase(), self.name)
    }
}
