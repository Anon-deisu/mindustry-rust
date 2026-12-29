// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/logic/LogicBlock.java
// Source: core/src/mindustry/world/blocks/logic/MessageBlock.java
use super::{
    LogicBlock,
    building_state::logic_state,
    runtime::{LogicDefinition, LogicState},
};
use crate::{
    ai::types::ControllerState,
    arc::graphics::Color,
    core::Logic,
    graphics::{DrawList, Drawf, FontKind, Pal, block_placement::BlockPlacement, draw::align},
    ui::{
        Bundle,
        fonts::ContentIcons,
        format::format_icons,
    },
    world::{Building, BuildingRef, TILE_SIZE},
};

pub struct LogicSelection<'a> {
    pub logic: &'a Logic,
    pub bundle: &'a Bundle,
    pub icons: &'a ContentIcons,
    pub pixelate: bool,
    pub measure: &'a dyn Fn(&str, Option<f32>) -> [f32; 2],
}

impl LogicSelection<'_> {
    pub fn draw_configure(&self, reference: &BuildingRef, draw: &mut DrawList) {
        let world = &self.logic.world;
        let units = &self.logic.units;
        let building = world.resolve_building_ref(units, reference, None);
        let Some(state) = logic_state(&world.processors, world, units, reference) else {
            return;
        };
        let block = world.resolve_block(&building.block);
        let radius = block.size as f32 * TILE_SIZE / 2.0 + 1.0;
        let (x, y, size) = (building.x - radius, building.y - radius, radius * 2.0);
        draw.color = Pal::ACCENT;
        draw.stroke = 1.0;
        draw.rect(x, y, size, 1.0);
        draw.rect(x, y + size, size, -1.0);
        draw.rect(x + size, y, -1.0, size);
        draw.rect(x, y, 1.0, size);
        draw.reset();

        let LogicState::Processor(processor) = state else {
            return;
        };
        let definition = world.processors.definitions[&building.block.object_id()].borrow();
        let LogicDefinition::Processor(definition) = &*definition else {
            unreachable!()
        };
        if !block.privileged {
            Drawf::circles(draw, building.x, building.y, definition.range, Pal::ACCENT);
        }
        let targets = processor.links.iter().filter_map(|link| {
            let target = world.build(link.x, link.y)?;
            definition
                .valid_link(building, world, Some(target), &self.logic.state.rules)
                .then_some((link, target, world.resolve_block(&target.block)))
        });
        for (_, target, block) in targets.clone() {
            Drawf::square(
                draw,
                target.x,
                target.y,
                block.size as f32 * TILE_SIZE / 2.0 + 1.0,
                45.0,
                Pal::PLACE,
                Pal::GRAY,
                1.0,
            );
        }
        // As in drawConfigure, all names are submitted after all outlines.
        for (link, target, block) in targets {
            BlockPlacement {
                world,
                block,
                x: target.tile_x(),
                y: target.tile_y(),
                rotation: 0,
                valid: true,
                pixelate: self.pixelate,
                bundle: self.bundle,
                measure: &|text| (self.measure)(text, None),
            }
            .text(draw, &link.name, true);
        }
    }

    /// The host resolves the optional icon through Fonts.getLargeIcon.
    pub fn draw_select(&self, building: &Building, draw: &mut DrawList) -> Option<String> {
        let world = &self.logic.world;
        let units = &self.logic.units;
        let state = world.processors.states.get(&building.id)?;
        match state {
            LogicState::Message(message) if !self.pixelate => {
                let empty = message.message.is_empty();
                let text = if empty {
                    format!("[lightgray]{}", self.bundle.get("empty").unwrap())
                } else {
                    format_icons(&String::from_utf16_lossy(&message.message), self.icons)
                };
                let [width, height] = (self.measure)(&text, Some(90.0));
                let x = building.x - width / 2.0;
                let y = building.y - TILE_SIZE / 2.0 - 1.0;
                draw.color = Color {
                    a: 0.2,
                    ..Color::BLACK
                };
                draw.rect(x - 1.0, y - height - 1.0, width + 2.0, height + 2.0);
                draw.color = if empty {
                    Color::LIGHT_GRAY
                } else {
                    Color::WHITE
                };
                draw_label(draw, &text, x, y);
            }
            LogicState::Processor(processor) => {
                let block = world.resolve_block(&building.block);
                if !LogicBlock::accessible(block, &self.logic.state.rules) {
                    return None;
                }
                units.unit_group.each(|reference| {
                    if let Some(ControllerState::Logic(ai)) =
                        units.controller_ref(world, &reference)
                    {
                        if ai.controller.as_ref() == Some(&building.reference) {
                            let unit = units.group_unit(&reference);
                            Drawf::square(
                                draw,
                                unit.x,
                                unit.y,
                                unit.hit_size,
                                unit.rotation + 45.0,
                                Pal::ACCENT,
                                Pal::GRAY,
                                1.0,
                            );
                        }
                    }
                });
                if !self.pixelate && block.privileged {
                    if let Some(tag) = processor.tag.as_deref().filter(|tag| !tag.is_empty()) {
                        let label = String::from_utf16_lossy(tag);
                        let [width, _] = (self.measure)(&label, Some(90.0));
                        draw.color = Color {
                            a: 0.5,
                            ..Color::WHITE
                        };
                        draw_label(
                            draw,
                            &label,
                            building.x - width / 2.0,
                            building.y + TILE_SIZE + 1.0,
                        );
                    }
                }
                if processor.icon_tag != 0 {
                    let code = char::from_u32(processor.icon_tag as u32)?;
                    return self.icons.unicode_to_name(code).map(str::to_owned);
                }
            }
            _ => {}
        }
        None
    }
}

fn draw_label(draw: &mut DrawList, text: &str, x: f32, y: f32) {
    let integers = draw.text_integer_positions;
    draw.text_integer_positions = false;
    draw.text_wrapped(
        text,
        [x, y],
        90.0,
        0.25,
        align::LEFT | align::TOP,
        FontKind::Outline,
    );
    draw.text_integer_positions = integers;
    draw.color = Color::WHITE;
}
