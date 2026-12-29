// Source: core/src/mindustry/logic/LCanvas.java (tooltip)
// Source: core/src/mindustry/logic/LStatement.java (param, showSelect)
// Source: core/src/mindustry/logic/LStatements.java (sensor, setprop)
// Source: core/src/mindustry/logic/LogicDialog.java (showAddDialog)
use super::{
    Bounds, Bundle, Cell, ChoiceLabel, FontKind, LCanvas, StatementId, Styles, statement_editor,
};
use crate::arc::scene::ui::tooltip::{Tooltip, TooltipTarget};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Actor {
    Category(&'static str),
    Add(&'static str),
    Parameter(StatementId, usize),
    Choice(StatementId, usize, usize),
}

#[derive(Default)]
pub(crate) struct LogicTooltips {
    current: BTreeMap<Actor, TooltipTarget>,
    previous: BTreeMap<Actor, TooltipTarget>,
}

impl LogicTooltips {
    pub fn begin(&mut self) {
        self.previous = std::mem::take(&mut self.current);
    }

    pub fn targets(&self) -> Vec<TooltipTarget> {
        self.current.values().cloned().collect()
    }

    fn add(&mut self, actor: Actor, text: &str, bounds: Bounds, clip: Bounds, styles: &Styles) {
        let left = bounds.x.max(clip.x);
        let bottom = bounds.y.max(clip.y);
        let right = (bounds.x + bounds.width).min(clip.x + clip.width);
        let top = (bounds.y + bounds.height).min(clip.y + clip.height);
        if left >= right || bottom >= top {
            return;
        }
        let bounds = Bounds::new(left, bottom, right - left, top - bottom);
        let category = matches!(actor, Actor::Category(_));
        let text = if category {
            text.to_owned()
        } else {
            format!("[lightgray]{text}")
        };
        let tooltip = if let Some(previous) = self.previous.remove(&actor)
            && previous.tooltip.text() == text
        {
            previous.tooltip
        } else if category {
            Tooltip::new(text)
        } else {
            Tooltip::label(
                text,
                FontKind::Outline,
                Some(styles.drawables["black8"].clone()),
                4.0,
            )
        };
        self.current
            .insert(actor, TooltipTarget { tooltip, bounds });
    }

    pub fn category(
        &mut self,
        category: &'static str,
        bounds: Bounds,
        clip: Bounds,
        bundle: &Bundle,
        styles: &Styles,
    ) {
        if let Some(text) = bundle.get(&format!("lcategory.{category}.description")) {
            self.add(Actor::Category(category), text, bounds, clip, styles);
        }
    }

    pub fn instruction(
        &mut self,
        op: &'static str,
        bounds: Bounds,
        clip: Bounds,
        bundle: &Bundle,
        styles: &Styles,
    ) {
        let key = statement_editor::type_name(op).to_lowercase();
        if let Some(text) = bundle.get(&format!("lst.{key}")) {
            self.add(Actor::Add(op), text, bounds, clip, styles);
        }
    }

    pub fn canvas(&mut self, canvas: &LCanvas, bundle: &Bundle, styles: &Styles) {
        if let Some(selection) = &canvas.selection {
            let pane = selection.pane(canvas.screen, canvas.scale);
            let source = &canvas.statement(selection.statement).statement;
            let kind = statement_editor::spec(&source.opcode).fields[selection.field].0;
            for (index, choice) in selection.values.iter().enumerate() {
                let (kind, value) = match &choice.label {
                    ChoiceLabel::Access(access) => ("LAccess", access.name()),
                    ChoiceLabel::Token if kind != "String" => (kind, choice.value.as_str()),
                    _ => continue,
                };
                let value = value.to_lowercase();
                let key = format!("{}.{value}", kind.to_lowercase());
                if let Some(text) = bundle
                    .get(&key)
                    .or_else(|| bundle.get(&format!("lenum.{value}")))
                {
                    let bounds = selection.choice_bounds(pane, index, canvas.scale);
                    self.add(
                        Actor::Choice(selection.statement, selection.field, index),
                        text,
                        bounds,
                        pane,
                        styles,
                    );
                }
            }
        } else if !canvas.has_popup() {
            for (id, card) in canvas.cards() {
                let element = canvas.statement(id);
                let name = statement_editor::type_name(&element.statement.opcode);
                for (index, part) in element.layout.parts.iter().enumerate() {
                    let Cell::Parameter(label) = &part.cell else {
                        continue;
                    };
                    let key = format!("{name}.{}", label.trim())
                        .to_lowercase()
                        .replace(' ', "");
                    if let Some(text) = bundle.get(&key) {
                        self.add(
                            Actor::Parameter(id, index),
                            text,
                            part.bounds(card, canvas.scale),
                            canvas.bounds,
                            styles,
                        );
                    }
                }
            }
        }
    }
}
