// Source: reference/Mindustry/core/src/mindustry/world/blocks/logic/MessageBlock.java (buildConfiguration)
use crate::{
    EntityId,
    arc::scene::ui::{
        text_area::TextArea,
        text_field::{TextFieldCommand, TextFieldFilter, TextFieldStyle},
    },
    core::World,
    entities::UnitWorld,
    graphics::draw::{DrawList, FontKind, align},
    ui::{
        Bundle, Styles, UiAction, UiInput,
        element::{Bounds, TextMetrics, WHITE, rgba},
        fragments::block_config_fragment::BuildingConfigCommand,
        menu_builder::MenuAssetSource,
    },
    world::{
        BuildingRef,
        blocks::logic::runtime::{LogicDefinition, LogicState},
    },
};
use std::rc::Rc;

/// MessageBlock's dialog owns one Arc TextArea; configuration is committed by the native tileConfig callback.
pub struct MessageConfigDialog {
    pub shown: bool,
    pub target: Option<EntityId>,
    target_ref: Option<BuildingRef>,
    area: TextArea,
    pointer: [f32; 2],
    pressed_ok: bool,
    viewport: [f32; 2],
    scale: f32,
}
impl Default for MessageConfigDialog {
    fn default() -> Self {
        Self {
            shown: false,
            target: None,
            target_ref: None,
            area: TextArea::default(),
            pointer: [0.0; 2],
            pressed_ok: false,
            viewport: [0.0; 2],
            scale: 1.0,
        }
    }
}
impl MessageConfigDialog {
    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        self.area.cancel_native_repeat(field_id);
    }

    pub fn focused_text_field_id(&self) -> Option<u64> {
        (self.shown && self.area.focused()).then(|| self.area.instance_id())
    }
    fn contents<'a>(reference: &BuildingRef, world: &'a World, units: &'a UnitWorld) -> &'a [u16] {
        let LogicState::Message(state) = super::building_view::logic_state(world, units, reference)
        else {
            unreachable!()
        };
        &state.message
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub fn mobile_input(
        reference: &BuildingRef,
        world: &World,
        units: &UnitWorld,
    ) -> Result<crate::arc::input::TextInput, std::string::FromUtf16Error> {
        let build = world.resolve_building_ref(units, reference, None);
        let definition = world.processors.definitions[&build.block.object_id()].borrow();
        let LogicDefinition::Message(message) = &*definition else {
            unreachable!()
        };
        Ok(crate::arc::input::TextInput {
            text: String::from_utf16(Self::contents(reference, world, units))?,
            multiline: true,
            max_length: message.max_text_length as i32,
            ..Default::default()
        })
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub fn mobile_result(
        reference: &BuildingRef,
        world: &World,
        units: &UnitWorld,
        text: String,
    ) -> Option<Vec<u16>> {
        // The accepted callback compares with the current contents of the
        // original building, including edits by other players during the prompt.
        let text: Vec<_> = text.encode_utf16().collect();
        (text != Self::contents(reference, world, units)).then_some(text)
    }
    pub fn show(
        &mut self,
        reference: BuildingRef,
        world: &World,
        units: &UnitWorld,
        metrics: &impl TextMetrics,
    ) {
        let build = world.resolve_building_ref(units, &reference, None);
        let definition = world.processors.definitions[&build.block.object_id()].clone();
        let mut area = TextArea::default();
        area.scale = self.scale;
        let initial: Vec<_> = Self::contents(&reference, world, units)
            .iter()
            .map(|&character| if character == 13 { 10 } else { character })
            .collect();
        area.set_text_utf16(&initial, metrics);
        let max_text_length = {
            let definition = definition.borrow();
            let LogicDefinition::Message(message) = &*definition else {
                unreachable!()
            };
            message.max_text_length
        };
        area.filter = Some(TextFieldFilter::Custom(Rc::new(move |field, character| {
            if character != 10 {
                return true;
            }
            let definition = definition.borrow();
            let LogicDefinition::Message(message) = &*definition else {
                unreachable!()
            };
            (field
                .text_utf16()
                .iter()
                .filter(|&&character| character == 10)
                .count() as i32)
                < message.max_newlines
        })));
        area.max_length = max_text_length;
        area.set_focused(true);
        area.set_bounds(self.area_bounds(), metrics);
        self.area = area;
        self.target = Some(build.id);
        self.target_ref = Some(reference);
        self.shown = true;
        self.pressed_ok = false;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.viewport = [width, height];
        self.scale = scale;
        self.area.scale = scale;
    }
    pub fn update(&mut self, world: &World, units: &UnitWorld) {
        if self.shown {
            let reference = self.target_ref.as_ref().unwrap();
            let build = world.resolve_building_ref(units, reference, None);
            if world.resolve_tile(build.tile_ref()).build.as_ref() != Some(reference) {
                self.hide();
            }
        }
    }
    pub fn hide(&mut self) {
        self.shown = false;
        self.target = None;
        self.target_ref = None;
        self.area.set_focused(false);
    }
    fn area_bounds(&self) -> Bounds {
        Bounds::new(
            self.viewport[0] / 2.0 - 190.0 * self.scale,
            self.viewport[1] / 2.0 - 50.0 * self.scale,
            380.0 * self.scale,
            160.0 * self.scale,
        )
    }
    fn ok(&self) -> Bounds {
        Bounds::new(
            self.viewport[0] / 2.0 - 65.0 * self.scale,
            self.area_bounds().y - 92.0 * self.scale,
            130.0 * self.scale,
            60.0 * self.scale,
        )
    }
    fn accept(&mut self, world: &World, units: &UnitWorld) -> Vec<UiAction> {
        let reference = self.target_ref.as_ref().unwrap();
        if self.area.text_utf16() == Self::contents(reference, world, units) {
            self.hide();
            return Vec::new();
        }
        vec![UiAction::BuildingConfig(
            BuildingConfigCommand::AcceptMessage {
                building: self.target_ref.as_ref().unwrap().clone(),
                text: self.area.text_utf16().to_vec(),
            },
        )]
    }
    pub fn input(
        &mut self,
        event: UiInput,
        world: &World,
        units: &UnitWorld,
        metrics: &impl TextMetrics,
    ) -> Vec<UiAction> {
        self.update(world, units);
        if !self.shown {
            return Vec::new();
        }
        let bounds = self.area_bounds();
        self.area.set_bounds(bounds, metrics);
        match event {
            UiInput::KeyEscape => {
                self.hide();
                return Vec::new();
            }
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::PointerDown => {
                self.pressed_ok = self.ok().contains(self.pointer[0], self.pointer[1]);
                if self.pressed_ok {
                    self.area.set_focused(false);
                }
            }
            UiInput::PointerUp => {
                let accepted =
                    self.pressed_ok && self.ok().contains(self.pointer[0], self.pointer[1]);
                self.pressed_ok = false;
                if accepted {
                    return self.accept(world, units);
                }
            }
            UiInput::KeyEnter if !self.area.focused() => return self.accept(world, units),
            _ => {}
        }
        let response = self.area.input(&event, metrics);
        let mut actions = Vec::new();
        for command in response.commands {
            match command {
                TextFieldCommand::TraverseFocus { .. } => {
                    // Arc traversal excludes the current field, including the wrap pass.
                    actions.push(UiAction::TextFieldCommand(
                        TextFieldCommand::OnscreenKeyboard(false),
                    ));
                }
                TextFieldCommand::Typed(_) => {}
                command => actions.push(UiAction::TextFieldCommand(command)),
            }
        }
        actions
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        if !self.shown {
            return;
        }
        let area = self.area_bounds();
        let ok = self.ok();
        self.area.style = TextFieldStyle::from_style(styles.get("areaField"), assets, self.scale);
        self.area.set_bounds(area, metrics);
        styles
            .get("defaultDialog")
            .drawable("stageBackground")
            .unwrap()
            .draw(
                list,
                Bounds::new(0.0, 0.0, self.viewport[0], self.viewport[1]),
                self.scale,
                1.0,
            );
        styles
            .get("defaultDialog")
            .drawable("background")
            .unwrap()
            .draw(
                list,
                Bounds::new(
                    area.x - 16.0 * self.scale,
                    ok.y - 16.0 * self.scale,
                    area.width + 32.0 * self.scale,
                    area.y + area.height - ok.y + 72.0 * self.scale,
                ),
                self.scale,
                1.0,
            );
        list.color = crate::graphics::Pal::ACCENT;
        list.text(
            bundle.resolve("@editmessage"),
            [
                self.viewport[0] / 2.0,
                area.y + area.height + 30.0 * self.scale,
            ],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        self.area.draw(list, metrics, 1.0);
        list.color = rgba(0xbfbfbfff);
        list.text(
            format!(
                "{} / {}",
                self.area.text_utf16().len(),
                self.area.max_length
            ),
            [self.viewport[0] / 2.0, area.y - 16.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        let state = if self.pressed_ok {
            "down"
        } else if ok.contains(self.pointer[0], self.pointer[1]) {
            "over"
        } else {
            "up"
        };
        styles
            .get("defaultt")
            .drawable(state)
            .unwrap()
            .draw(list, ok, self.scale, 1.0);
        list.color = WHITE;
        list.text(
            bundle.resolve("@ok"),
            [ok.x + ok.width / 2.0, ok.y + ok.height / 2.0],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
    }
}
