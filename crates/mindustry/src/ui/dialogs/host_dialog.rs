// Source: core/src/mindustry/ui/dialogs/HostDialog.java
use super::network_widgets::{DialogFields, DialogFrame, DialogTooltips};
use crate::{
    arc::{
        graphics::Color,
        scene::ui::tooltip::TooltipTarget,
        settings::{SettingValue, Settings},
        util::strings::parse_int,
    },
    graphics::draw::{DrawList, FontKind, align},
    ui::{
        Bundle, Styles, UiAction, UiInput,
        element::{Bounds, TextMetrics},
        menu_builder::MenuAssetSource,
    },
};
use std::{io, rc::Rc};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostCommand {
    Name(String),
    ChooseColor,
    Port(i32),
    FriendsOnly(bool),
    Host { port: u16 },
}

pub struct HostDialog {
    pub shown: bool,
    pub steam: bool,
    pub mobile: bool,
    pub name: String,
    pub color: Color,
    pub port: String,
    pub friends_only: bool,
    pub hosting: bool,
    pub error: Option<String>,
    frame: DialogFrame,
    fields: DialogFields<2>,
    tooltips: DialogTooltips,
    info: Option<&'static str>,
}
impl Default for HostDialog {
    fn default() -> Self {
        let mut fields = DialogFields::new([40, 5]);
        fields.fields[1].set_validator(Some(Rc::new(|text| {
            String::from_utf16(text)
                .is_ok_and(|text| (1..=65535).contains(&parse_int(&text, 0)))
        })));
        Self {
            shown: false,
            steam: false,
            mobile: false,
            name: String::new(),
            color: Color::WHITE,
            port: "6567".into(),
            friends_only: true,
            hosting: false,
            error: None,
            frame: DialogFrame::default(),
            fields,
            tooltips: DialogTooltips::default(),
            info: None,
        }
    }
}
impl HostDialog {
    pub fn load(&mut self, settings: &Settings) {
        self.name = settings.get_string_or("name", "").into();
        self.color = Color::rgba8888(settings.get_int_or("color-0", -1) as u32);
        self.port = settings.get_int_or("port", 6567).to_string();
        self.friends_only = !settings.get_bool_or("steampublichost2", false);
    }
    pub fn show(&mut self) {
        self.shown = true;
        for field in &mut self.fields.fields {
            field.set_focused(false);
        }
        self.error = None;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
    }
    pub fn valid_port(&self) -> Option<u16> {
        u16::try_from(parse_int(&self.port, i32::MIN))
            .ok()
            .filter(|port| *port > 0)
    }
    pub fn hosted(&mut self) {
        self.hosting = false;
        self.shown = false;
    }
    pub fn hosting_failed(&mut self, error: String) {
        self.hosting = false;
        self.error = Some(error);
    }
    pub fn set_color(&mut self, color: Color) {
        self.color = color;
    }
    pub fn show_info_once(&mut self, settings: &mut Settings) {
        if !self.steam && !settings.get_bool_or("hostinfo", false) {
            settings.put("hostinfo", SettingValue::Bool(true));
            self.info = Some("@host.info");
        }
    }
    fn rect(&self, id: usize) -> Bounds {
        let f = &self.frame;
        let p = f.center(436.0, if self.steam { 281.0 } else { 226.0 });
        let s = f.scale;
        let width = (300.0 * s).min(p.width - 136.0 * s);
        let left = (f.width - width) / 2.0;
        match id {
            0 => f.footer(0, 1),
            1 => Bounds::new(
                left + 74.0 * s,
                p.y + p.height - 66.0 * s,
                width - 136.0 * s,
                54.0 * s,
            ),
            2 => Bounds::new(
                left + width - 54.0 * s,
                p.y + p.height - 66.0 * s,
                54.0 * s,
                54.0 * s,
            ),
            3 => Bounds::new(
                left + 74.0 * s,
                p.y + 82.0 * s,
                width - 82.0 * s,
                54.0 * s,
            ),
            4 => Bounds::new(left - 3.0 * s, p.y, width, 70.0 * s),
            5 => Bounds::new(left + width + 3.0 * s, p.y, 65.0 * s, 70.0 * s),
            6 => Bounds::new(
                left - 3.0 * s,
                p.y + 163.0 * s,
                width + 71.0 * s,
                40.0 * s,
            ),
            _ => unreachable!(),
        }
    }
    fn hit(&self) -> Option<usize> {
        if self.info.is_some() {
            return self.frame.hits([(0, self.rect(0), true)]);
        }
        self.frame.hits((0..=6).map(|id| {
            (
                id,
                self.rect(id),
                !self.hosting
                    && match id {
                        4 => self.valid_port().is_some(),
                        5 => !self.steam,
                        6 => self.steam,
                        _ => true,
                    },
            )
        }))
    }
    fn host(&mut self) -> Vec<HostCommand> {
        if self.name.trim().is_empty() {
            self.info = Some("@noname");
            return Vec::new();
        }
        self.hosting = true;
        self.error = None;
        vec![HostCommand::Host {
            port: self.valid_port().unwrap(),
        }]
    }
    fn active_fields(&self) -> &'static [usize] {
        if self.shown && !self.hosting && self.info.is_none() {
            &[0, 1]
        } else {
            &[]
        }
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        self.fields.focus_id(self.active_fields())
    }
    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        self.fields.cancel_native_repeat(field_id);
    }
    pub fn tooltip_targets(&mut self, bundle: &Bundle) -> Vec<TooltipTarget> {
        if !self.steam || self.info.is_some() || self.hosting {
            return Vec::new();
        }
        let b = self.rect(6);
        vec![self.tooltips.target(6, b, bundle.resolve("@steam.friendsonly.tooltip"))]
    }
    fn prepare_fields(&mut self, metrics: &impl TextMetrics) {
        let name = self.rect(1);
        let port = self.rect(3);
        self.fields.prepare(0, &self.name, name, self.frame.scale, self.mobile, metrics);
        self.fields.prepare(1, &self.port, port, self.frame.scale, self.mobile, metrics);
    }
    pub fn input_with_metrics(
        &mut self,
        event: UiInput,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) -> io::Result<Vec<UiAction>> {
        self.prepare_fields(metrics);
        let target = match self.hit() {
            Some(1) => Some(0),
            Some(3) => Some(1),
            _ => None,
        };
        let active = self.active_fields();
        let response = self.fields.input(active, target, self.frame.pointer, &event, metrics)?;
        let mut actions = response.actions;
        if let Some((index, value)) = response.changed {
            let command = if index == 0 {
                self.name = value;
                HostCommand::Name(self.name.clone())
            } else {
                self.port = value;
                HostCommand::Port(parse_int(&self.port, 6567))
            };
            actions.push(UiAction::HostCommand(command));
        }
        actions.extend(self.input(event, bundle).into_iter().map(UiAction::HostCommand));
        Ok(actions)
    }
    pub fn input(&mut self, event: UiInput, _bundle: &Bundle) -> Vec<HostCommand> {
        match event {
            UiInput::PointerMoved { x, y } => self.frame.pointer = [x, y],
            UiInput::KeyEscape if !self.hosting => {
                if self.info.take().is_none() {
                    self.shown = false;
                }
            }
            UiInput::PointerDown => self.frame.pressed = self.hit(),
            UiInput::PointerUp => {
                let pressed = self.frame.pressed.take();
                if let Some(id) = self.hit().filter(|id| Some(*id) == pressed) {
                    match id {
                        0 if self.info.is_some() => self.info = None,
                        0 => self.shown = false,
                        1 | 3 => {}
                        2 => return vec![HostCommand::ChooseColor],
                        4 => return self.host(),
                        5 => self.info = Some("@host.info"),
                        6 => {
                            self.friends_only = !self.friends_only;
                            return vec![HostCommand::FriendsOnly(self.friends_only)];
                        }
                        _ => unreachable!(),
                    }
                }
            }
            UiInput::KeyEnter if self.info.is_some() => self.info = None,
            UiInput::KeyEnter if !self.hosting && self.valid_port().is_some() => {
                return self.host();
            }
            _ => {}
        }
        Vec::new()
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        self.frame.background(list, bundle, styles, "@hostserver");
        if let Some(info) = self.info {
            self.frame
                .message(list, bundle.resolve(info), self.frame.center(400.0, 240.0));
            self.frame
                .button(list, bundle, styles, 0, self.rect(0), "@ok", true);
            list.reset();
            return;
        }
        for (id, text) in [(1, "@name"), (3, "@server.port")] {
            let b = self.rect(id);
            list.color = Color::WHITE;
            list.text(
                bundle.resolve(text),
                [b.x - 10.0 * self.frame.scale, b.y + b.height / 2.0],
                self.frame.scale,
                0.0,
                align::RIGHT,
                FontKind::Default,
            );
        }
        self.prepare_fields(metrics);
        self.fields.draw(0, list, styles, metrics, assets);
        self.fields.draw(1, list, styles, metrics, assets);
        self.frame
            .player_color(list, styles, 2, self.rect(2), self.color);
        self.frame.button(
            list,
            bundle,
            styles,
            4,
            self.rect(4),
            if self.hosting { "@hosting" } else { "@host" },
            !self.hosting && self.valid_port().is_some(),
        );
        if self.steam {
            self.frame.checkbox(
                list,
                bundle,
                styles,
                self.rect(6),
                "@steam.friendsonly",
                self.friends_only,
                !self.hosting,
            );
        } else {
            self.frame
                .button(list, bundle, styles, 5, self.rect(5), "?", !self.hosting);
        }
        self.frame.button(
            list,
            bundle,
            styles,
            0,
            self.rect(0),
            "@back",
            !self.hosting,
        );
        if let Some(error) = &self.error {
            let b = self.rect(4);
            self.frame.label(
                list,
                bundle,
                error,
                Bounds::new(
                    b.x,
                    b.y - 60.0 * self.frame.scale,
                    b.width,
                    50.0 * self.frame.scale,
                ),
            );
        }
        list.reset();
    }
}
