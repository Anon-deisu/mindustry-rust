// Source: core/src/mindustry/entities/comp/UnitComp.java:display
// Source: core/src/mindustry/type/UnitType.java:display
// Source: core/src/mindustry/entities/abilities/ForceFieldAbility.java:displayBars
// Source: core/src/mindustry/entities/abilities/ShieldArcAbility.java:displayBars
//! The unit branch of PlacementFragment's hovered Displayable. Entity values
//! come from the retained UnitRef; the view owns its original UI actors and bindings.
use crate::{
    TeamId,
    arc::{graphics::Color, settings::Settings},
    core::Logic,
    ctype::ContentRef,
    entities::{Unit, UnitRef, abilities::{Ability, AbilityRef}, units::unit_controller::UnitControllerKind},
    graphics::{Pal, draw::{DrawList, FontKind, TextureRegion, align}},
    type_::{UnitEntityKind, UnitType},
    ui::{
        Bundle,
        bar::Bar,
        element::{Bounds, TextMetrics, WHITE, rgba},
        fonts::{ContentIcons, icon_code},
    },
};

enum BarKind {
    Health,
    ForceField(AbilityRef),
    ShieldArc(AbilityRef),
    Payload,
}

impl BarKind {
    fn fraction(&self, logic: &Logic, unit: &Unit, display_type: &UnitType) -> f32 {
        match self {
            Self::Health => unit.health_fraction(),
            Self::ForceField(reference) => {
                let Ability::ForceField(ability) = &**reference else {
                    unreachable!("a ForceField display bar retains its ability kind")
                };
                unit.shield_comp.shield / (ability.max * logic.state.rules.borrow().unit_health(unit.team))
            }
            Self::ShieldArc(reference) => {
                let Ability::ShieldArc(ability) = &**reference else {
                    unreachable!("a ShieldArc display bar retains its ability kind")
                };
                ability.base.data.get() / (ability.max * logic.state.rules.borrow().unit_health(unit.team))
            }
            Self::Payload => {
                unit.payload_used(&logic.world, &logic.units)
                    / display_type.payload_capacity
            }
        }
    }

    fn bar(&self, logic: &Logic, unit: &Unit, display_type: &UnitType, bundle: &Bundle) -> Bar {
        let (label, color) = match self {
            Self::Health => ("stat.health", Pal::HEALTH),
            Self::ForceField(_) | Self::ShieldArc(_) => ("stat.shieldhealth", Pal::ACCENT),
            Self::Payload => ("stat.payloadcapacity", Pal::ITEMS),
        };
        let mut bar = Bar::new(bundle.get(label).unwrap(), color, self.fraction(logic, unit, display_type));
        if matches!(self, Self::Health) {
            bar.blink_color(Color::WHITE);
        }
        bar
    }
}

fn kinds(logic: &Logic, unit: &Unit) -> Vec<BarKind> {
    let mut result = vec![BarKind::Health];
    for ability in &unit.abilities {
        match &**ability {
            Ability::ForceField(_) => result.push(BarKind::ForceField(ability.clone())),
            Ability::ShieldArc(_) => result.push(BarKind::ShieldArc(ability.clone())),
            _ => {}
        }
    }
    if logic.units.resolve_unit_type(unit.type_ref()).payload_capacity > 0.0
        && matches!(unit.entity_kind, UnitEntityKind::Payload | UnitEntityKind::BuildingTetherPayload)
    {
        result.push(BarKind::Payload);
    }
    result
}

fn header(logic: &Logic, unit: &Unit) -> String {
    let definition = logic.units.resolve_unit_type(unit.type_ref());
    if let UnitControllerKind::Player(player) = &unit.controller {
        format!("{}\n[lightgray]{}", logic.players.resolve_handle(player).colored_name(), definition.localized_name)
    } else {
        definition.localized_name.clone()
    }
}

enum RowText {
    Fixed(String),
    Flag,
}

struct TextRow {
    text: RowText,
    width: f32,
    color: Color,
}

impl TextRow {
    fn text(&self, unit: &Unit) -> std::borrow::Cow<'_, str> {
        match &self.text {
            RowText::Fixed(text) => std::borrow::Cow::Borrowed(text),
            RowText::Flag => std::borrow::Cow::Owned(format!("{} {}", icon_code("settings").unwrap(), unit.flag as i64)),
        }
    }
}

fn controller_rows(
    logic: &Logic,
    unit: &Unit,
    network_active: bool,
    settings: &Settings,
    icons: &ContentIcons,
    bundle: &Bundle,
) -> Vec<TextRow> {
    let mut result = Vec::new();
    if let UnitControllerKind::Logic(controller) = &unit.controller {
        let processor = logic.world.resolve_block(&logic.world.block_ref(crate::content::Blocks::MICRO_PROCESSOR));
        result.push(TextRow {
            text: RowText::Fixed(format!("{} {}", icons.unicode_str(&processor.name), bundle.get("units.processorcontrol").unwrap())),
            width: 292.0,
            color: WHITE,
        });
        if let Some(controller) = controller {
            if settings.get_bool("mouseposition") || settings.get_bool("position") {
                let building = logic.world.resolve_building_ref(&logic.units, controller, None);
                result.push(TextRow {
                    text: RowText::Fixed(format!("[lightgray]({}, {})", building.tile_x(), building.tile_y())),
                    width: 292.0,
                    color: WHITE,
                });
            }
        }
        result.push(TextRow {
            text: RowText::Flag,
            width: 292.0,
            color: rgba(0xbfbfbfff),
        });
        if network_active {
            if let Some(controller) = controller {
                let building = logic.world.resolve_building_ref(&logic.units, controller, None);
                if let Some(last) = &building.last_accessed {
                    result.push(TextRow {
                        text: RowText::Fixed(bundle.format("lastaccessed", &[last])),
                        width: 260.0,
                        color: WHITE,
                    });
                }
            }
        }
    } else if network_active {
        if let Some(last) = &unit.last_commanded {
            result.push(TextRow {
                text: RowText::Fixed(bundle.format("lastcommanded", &[last])),
                width: 260.0,
                color: WHITE,
            });
        }
    }
    result
}

#[derive(Default)]
pub struct UnitHoverView {
    target: Option<(UnitRef, TeamId)>,
    display_type: Option<ContentRef>,
    title: String,
    icon: Option<TextureRegion>,
    rows: Vec<TextRow>,
    bars: Vec<(BarKind, Bar)>,
    payload: super::hud_unit_info::PayloadContentInfo,
}

impl UnitHoverView {
    pub fn clear(&mut self) {
        self.target = None;
        self.display_type = None;
        self.title.clear();
        self.icon = None;
        self.rows.clear();
        self.bars.clear();
        self.payload = super::hud_unit_info::PayloadContentInfo::default();
    }

    pub fn prepare(
        &mut self,
        logic: &Logic,
        reference: &UnitRef,
        player_team: TeamId,
        network_active: bool,
        settings: &Settings,
        icons: &ContentIcons,
        bundle: &Bundle,
    ) {
        let unit = logic.units.resolve_ref(&logic.world, reference, None);
        if !self.target.as_ref().is_some_and(|(target, team)| target == reference && *team == player_team) {
            let kinds = kinds(logic, unit);
            let display_type = logic.units.resolve_unit_type(unit.type_ref());
            self.target = Some((reference.clone(), player_team));
            self.display_type = Some(unit.type_ref().clone());
            self.title = header(logic, unit);
            self.icon = Some(display_type.ui_icon.as_ref().unwrap().clone());
            self.rows = controller_rows(logic, unit, network_active, settings, icons, bundle);
            self.bars = kinds.into_iter().map(|kind| {
                let bar = kind.bar(logic, unit, display_type, bundle);
                (kind, bar)
            }).collect();
            self.payload = super::hud_unit_info::PayloadContentInfo::default();
        }
        if self.bars.iter().any(|(kind, _)| matches!(kind, BarKind::Payload)) {
            self.payload.update(logic, unit);
        }
    }

    pub fn height(
        &self,
        logic: &Logic,
        reference: &UnitRef,
        _network_active: bool,
        _settings: &Settings,
        _icons: &ContentIcons,
        scale: f32,
        _bundle: &Bundle,
        metrics: &dyn TextMetrics,
    ) -> f32 {
        let unit = logic.units.resolve_ref(&logic.world, reference, None);
        let header = (32.0 * scale).max(metrics.wrapped_height(&self.title, FontKind::Default, scale, 190.0 * scale));
        let text: f32 = self.rows
            .iter()
            .map(|row| metrics.wrapped_height(&row.text(unit), FontKind::Default, scale, row.width * scale))
            .sum();
        // UnitType.display gives payload contentInfo an explicit zero-height
        // cell; its image row does not enlarge this table's preferred height.
        10.0 * scale + header + self.bars.len() as f32 * 28.0 * scale + text
    }

    pub fn draw(
        &mut self,
        list: &mut DrawList,
        logic: &Logic,
        reference: &UnitRef,
        _network_active: bool,
        _settings: &Settings,
        _icons: &ContentIcons,
        bounds: Bounds,
        scale: f32,
        _bundle: &Bundle,
        metrics: &dyn TextMetrics,
        delta: f32,
        bar_top_width: f32,
    ) {
        let unit = logic.units.resolve_ref(&logic.world, reference, None);
        let display_type = logic.units.resolve_unit_type(self.display_type.as_ref().unwrap());
        let region = self.icon.as_ref().unwrap();
        let title_height = metrics.wrapped_height(&self.title, FontKind::Default, scale, 190.0 * scale);
        let header_height = (32.0 * scale).max(title_height);
        let x = bounds.x + 5.0 * scale;
        let mut y = bounds.y + bounds.height - 5.0 * scale;
        list.color = WHITE;
        list.nine_patch("button-edge-2", bounds.rect(), scale);
        let fit = (32.0 * scale / region.width).min(32.0 * scale / region.height);
        list.sprite(&region.name, x + 16.0 * scale, y - header_height / 2.0, region.width * fit, region.height * fit, 0.0);
        list.text_wrapped(&self.title, [x + 37.0 * scale, y - (header_height - title_height) / 2.0], 190.0 * scale, scale, align::LEFT | align::TOP, FontKind::Default);
        y -= header_height;
        for (kind, bar) in &mut self.bars {
            y -= 24.0 * scale;
            bar.draw(list, Bounds::new(x + 4.0 * scale, y, bounds.width - 18.0 * scale, 20.0 * scale),
                kind.fraction(logic, unit, display_type), delta, 1.0, scale, bar_top_width);
            y -= 4.0 * scale;
        }
        if self.bars.iter().any(|(kind, _)| matches!(kind, BarKind::Payload)) {
            self.payload.layout([x, y], 16.0, 270.0, scale);
            self.payload.draw(list);
        }
        for row in &self.rows {
            let text = row.text(unit);
            list.color = row.color;
            list.text_wrapped(text.as_ref(), [x, y], row.width * scale, scale, align::LEFT | align::TOP, FontKind::Default);
            y -= metrics.wrapped_height(&text, FontKind::Default, scale, row.width * scale);
        }
        list.reset();
    }
}
