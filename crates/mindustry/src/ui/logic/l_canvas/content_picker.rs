// Source: core/src/mindustry/logic/LStatement.java
// Source: core/src/mindustry/logic/LStatements.java
use super::{FieldPicker, Hit, LCanvas, Selection, statement_editor};
use crate::{
    content::StatusEffects,
    core::{Logic, logic::advanced_launch_pad_unlocked_for},
    ctype::UnlockableContent,
    graphics::draw::{DrawList, FontKind, TextureRegion, align},
    logic::LAccess,
    type_::StatusEffect,
    ui::{
        Bundle, Styles,
        element::{Bounds, WHITE},
        fonts::{icon_code, icon_font},
        icon_draw,
    },
};

pub(super) struct PickerTabs {
    icons: [&'static str; 4],
    selected: usize,
}

pub(super) struct Choice {
    pub value: String,
    pub label: ChoiceLabel,
}

pub(super) enum ChoiceLabel {
    Token,
    Layer(String),
    Text(String),
    Weather,
    Access(LAccess),
    Content(TextureRegion),
    Status(String, TextureRegion),
}

impl Choice {
    pub fn token(value: &str) -> Self {
        Self {
            value: value.into(),
            label: ChoiceLabel::Token,
        }
    }

    fn content(content: &UnlockableContent) -> Self {
        Self {
            value: format!("@{}", content.name),
            label: ChoiceLabel::Content(content.ui_icon.clone().unwrap()),
        }
    }

    fn access(access: LAccess) -> Self {
        Self {
            value: format!("@{}", access.name()),
            label: ChoiceLabel::Access(access),
        }
    }

    fn status(status: &StatusEffect) -> Self {
        Self {
            value: format!("@status-{}", status.name),
            label: ChoiceLabel::Status(
                status.localized_name.clone(),
                status.ui_icon.clone().unwrap(),
            ),
        }
    }
}

impl LCanvas {
    /// The scene supplies the actual content tables when a pencil is pressed.
    /// A tab change keeps the selection on its own statement, not on the canvas.
    pub fn refresh_pickers(&mut self, logic: &Logic) {
        let rules = &logic.state.rules;
        self.logic_unit_build = rules.logic_unit_build;
        self.logic_unit_deconstruct = rules.logic_unit_deconstruct;
        self.permanent_statuses.get_or_insert_with(|| {
            logic
                .units
                .status_effects
                .iter()
                .filter(|status| status.permanent)
                .map(|status| format!("@status-{}", status.name))
                .collect()
        });
        let Some((id, field, picker)) = self.pending_picker.take() else {
            return;
        };
        let selected = self.statement(id).picker_tab;
        let tabs = match picker {
            FieldPicker::Sensor => Some(PickerTabs {
                icons: ["box", "liquid", "units", "tree"],
                selected,
            }),
            FieldPicker::Property => Some(PickerTabs {
                icons: ["box", "liquid", "effect", "tree"],
                selected,
            }),
            _ => None,
        };
        let unlocked = |content: &UnlockableContent| {
            content.unlocked_now_rules(
                logic.state.is_campaign(),
                logic.network_client,
                &rules.researched,
            )
        };
        let icons = (6, 40.0, 40.0);
        let list = (1, 240.0, 40.0);
        let (values, grid) = match (picker, selected) {
            (FieldPicker::Ore, _) | (FieldPicker::Sensor | FieldPicker::Property, 0) => {
                let values = logic
                    .world
                    .items
                    .iter()
                    .filter(|item| {
                        (picker == FieldPicker::Ore || !item.hidden)
                            && (picker == FieldPicker::Property || unlocked(item))
                    })
                    .map(|item| Choice::content(item))
                    .collect();
                (values, icons)
            }
            (FieldPicker::Sensor | FieldPicker::Property, 1) => {
                let values = logic
                    .world
                    .liquids
                    .iter()
                    .filter(|liquid| !liquid.hidden && unlocked(liquid))
                    .map(|liquid| Choice::content(liquid))
                    .collect();
                (values, icons)
            }
            (FieldPicker::Unit, _) | (FieldPicker::Sensor, 2) => {
                let mut values: Vec<_> = logic
                    .units
                    .unit_types
                    .values()
                    .filter(|unit| {
                        !unit.is_hidden()
                            && unlocked(unit)
                            && (picker != FieldPicker::Unit || unit.logic_controllable)
                    })
                    .map(|unit| Choice::content(unit))
                    .collect();
                if picker == FieldPicker::Sensor {
                    let visibility = logic.build_visibility();
                    let advanced = advanced_launch_pad_unlocked_for(
                        &logic.world,
                        &logic.state,
                        logic.network_client,
                    );
                    values.extend(
                        logic
                            .world
                            .blocks
                            .iter()
                            .filter(|block| {
                                unlocked(block)
                                    && !block.is_hidden(rules, Some(&visibility), advanced)
                            })
                            .map(|block| Choice::content(block)),
                    );
                }
                (values, icons)
            }
            (FieldPicker::Property, 2) | (FieldPicker::Status, _) => {
                let values = logic
                    .units
                    .status_effects
                    .iter()
                    .filter(|status| {
                        status.id != StatusEffects::NONE
                            && (picker == FieldPicker::Status || status.show && unlocked(status))
                    })
                    .map(Choice::status)
                    .collect();
                (values, list)
            }
            (FieldPicker::Sensor, 3) => (
                LAccess::senseable(self.privileged)
                    .map(Choice::access)
                    .collect(),
                list,
            ),
            (FieldPicker::Property, 3) => (
                LAccess::SETTABLE
                    .iter()
                    .copied()
                    .map(Choice::access)
                    .collect(),
                list,
            ),
            (FieldPicker::Weather, _) => {
                let values = logic
                    .weather
                    .definitions
                    .iter()
                    .map(|weather| Choice {
                        value: format!("@{}", weather.name),
                        label: ChoiceLabel::Weather,
                    })
                    .collect();
                (values, (2, 120.0, 40.0))
            }
            _ => unreachable!(),
        };
        self.show_select(id, field, values, grid);
        self.selection.as_mut().unwrap().tabs = tabs;
    }

    pub(super) fn draw_choices(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        selection: &Selection,
        pane: Bounds,
    ) {
        let statement = &self.statement(selection.statement).statement;
        let current = &statement.fields[selection.field];
        let hover = self.hit();
        let state = |hit, checked| {
            if self.pressed == Some(hit) {
                "down"
            } else if checked {
                "checked"
            } else if hover == Some(hit) {
                "over"
            } else {
                "up"
            }
        };
        let scale = self.scale;
        if let Some(tabs) = &selection.tabs {
            for (index, name) in tabs.icons.iter().enumerate() {
                let b = selection.tab_bounds(pane, index, scale);
                let style = state(Hit::PickerTab(index), tabs.selected == index);
                styles
                    .get("squareTogglei")
                    .drawable(style)
                    .unwrap()
                    .draw(list, b, scale, 1.0);
                list.color = WHITE;
                icon_draw::centered_font(
                    list,
                    icon_code(name).unwrap(),
                    icon_font(name),
                    [b.x + b.width / 2.0, b.y + b.height / 2.0],
                );
            }
        }
        for (index, choice) in selection.values.iter().enumerate() {
            let b = selection.choice_bounds(pane, index, scale);
            let checked = matches!(choice.label, ChoiceLabel::Token) && current == &choice.value;
            let style = state(Hit::Choice(index), checked);
            let (button, font) = match choice.label {
                ChoiceLabel::Token | ChoiceLabel::Layer(_) => ("logicTogglet", FontKind::Outline),
                ChoiceLabel::Content(_) => ("flati", FontKind::Default),
                _ => ("flatt", FontKind::Default),
            };
            styles
                .get(button)
                .drawable(style)
                .unwrap()
                .draw(list, b, scale, 1.0);
            list.color = WHITE;
            let mut x = b.x + b.width / 2.0;
            let y = b.y + b.height / 2.0;
            let mut alignment = align::CENTER;
            let label = match &choice.label {
                ChoiceLabel::Token => statement_editor::choice_label(
                    statement,
                    selection.field,
                    &choice.value,
                    bundle,
                    self.localized,
                ),
                ChoiceLabel::Layer(label) | ChoiceLabel::Text(label) => label.clone(),
                ChoiceLabel::Weather => {
                    let name = &choice.value[1..];
                    if self.localized {
                        bundle
                            .get(&format!("name.token.{name}"))
                            .unwrap_or(name)
                            .into()
                    } else {
                        name.into()
                    }
                }
                ChoiceLabel::Access(access) => {
                    let name = access.name();
                    if self.localized {
                        bundle
                            .get(&format!("laccess.label.{}", name.to_lowercase()))
                            .unwrap_or(name)
                            .into()
                    } else {
                        name.into()
                    }
                }
                ChoiceLabel::Content(region) => {
                    draw_icon(list, region, x, y, scale);
                    continue;
                }
                ChoiceLabel::Status(label, region) => {
                    let icon_x = b.x + 17.0 * scale;
                    if region.name == "error" {
                        icon_draw::centered(list, icon_code("effect").unwrap(), [icon_x, y]);
                    } else {
                        draw_icon(list, region, icon_x, y, scale);
                    }
                    x = b.x + 35.0 * scale;
                    alignment = align::LEFT;
                    label.clone()
                }
            };
            list.text(label, [x, y], scale, 0.0, alignment, font);
        }
    }
}

fn draw_icon(list: &mut DrawList, icon: &TextureRegion, x: f32, y: f32, scale: f32) {
    let fit = 24.0 * scale / icon.width.max(icon.height);
    list.sprite(&icon.name, x, y, icon.width * fit, icon.height * fit, 0.0);
}
