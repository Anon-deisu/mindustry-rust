// Source: core/src/mindustry/ui/dialogs/TraceDialog.java
use super::{network_widgets::DialogFrame, settings_menu_dialog::SettingsScroll};
use crate::{
    entities::comp::player_comp::Player,
    graphics::draw::{DrawList, FontKind, align},
    net::administration::TraceInfo,
    ui::{
        Bundle, Styles, UiAction, UiInput,
        bundle::FormatArgument::{Integer, Text},
        element::{Bounds, WHITE, rgba},
    },
};

pub struct TraceDialog {
    pub shown: bool,
    frame: DialogFrame,
    player_name: String,
    info: Option<TraceInfo>,
    pub(super) list_scroll: [SettingsScroll; 2],
}
impl Default for TraceDialog {
    fn default() -> Self {
        Self {
            shown: false,
            frame: DialogFrame::default(),
            player_name: String::new(),
            info: None,
            list_scroll: Default::default(),
        }
    }
}
impl TraceDialog {
    pub fn show(&mut self, player: &Player, info: &TraceInfo) {
        self.player_name = player.name.clone().unwrap();
        self.info = Some(info.clone());
        self.list_scroll = Default::default();
        self.frame.pressed = None;
        self.shown = true;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        if self.shown {
            for index in 0..2 {
                let pane = self.history(index);
                let content = self.content_height(index);
                self.list_scroll[index].resize(pane, content);
            }
        }
    }
    fn content_height(&self, index: usize) -> f32 {
        let info = self.info.as_ref().unwrap();
        [info.ips.len(), info.names.len()][index] as f32 * 28.0 * self.frame.scale
    }
    fn panel(&self) -> Bounds {
        let s = self.frame.scale;
        let preferred = 332.0 + (self.content_height(0) + self.content_height(1)) / s;
        self.frame.center(580.0, preferred.min(self.frame.height / s - 154.0))
    }
    fn copy_button(&self, index: usize) -> Bounds {
        let p = self.panel();
        let s = self.frame.scale;
        Bounds::new(
            p.x + 14.0 * s,
            p.y + p.height - 15.0 * s - (index + 1) as f32 * 28.0 * s,
            28.0 * s,
            28.0 * s,
        )
    }
    fn history(&self, index: usize) -> Bounds {
        let p = self.panel();
        let s = self.frame.scale;
        // The two ScrollPane cells shrink in proportion to their preferred heights.
        let available = (p.height - 332.0 * s).max(0.0);
        let total = self.content_height(0) + self.content_height(1);
        let first = if total == 0.0 { 0.0 } else { self.content_height(0) / total * available };
        let height = if index == 0 { first } else { available - first };
        Bounds::new(
            p.x + 34.0 * s,
            p.y + 24.0 * s + if index == 0 { available - first + 30.0 * s } else { 0.0 },
            p.width - 48.0 * s,
            height,
        )
    }
    fn buttons(&self) -> Vec<(usize, Bounds, bool)> {
        let mut buttons = vec![(0, self.frame.close_button(), true)];
        buttons.extend((0..4).map(|index| (index + 1, self.copy_button(index), true)));
        buttons
    }
    pub fn input(&mut self, event: UiInput, _bundle: &Bundle) -> Vec<UiAction> {
        match event {
            UiInput::PointerMoved { x, y } => {
                for index in 0..2 {
                    let pane = self.history(index);
                    let content = self.content_height(index);
                    if self.list_scroll[index].drag(
                        self.frame.pointer, [x, y], pane, content, self.frame.scale,
                    ) {
                        self.frame.pressed = None;
                    }
                }
                self.frame.pointer = [x, y];
            }
            UiInput::PointerDown => {
                self.frame.pressed = self.frame.hits(self.buttons());
                for index in 0..2 {
                    let pane = self.history(index);
                    let content = self.content_height(index);
                    if self.list_scroll[index].press(
                        self.frame.pointer, pane, content, self.frame.scale,
                    ) {
                        self.frame.pressed = None;
                    }
                }
            }
            UiInput::PointerUp => {
                for scroll in &mut self.list_scroll {
                    scroll.release();
                }
                let pressed = self.frame.pressed.take();
                if let Some(id) = self
                    .frame
                    .hits(self.buttons())
                    .filter(|id| Some(*id) == pressed)
                {
                    if id == 0 {
                        self.shown = false;
                    } else {
                        let info = self.info.as_ref().unwrap();
                        let value = match id {
                            1 => &self.player_name,
                            2 => &info.ip,
                            3 => &info.locale,
                            4 => &info.uuid,
                            _ => unreachable!(),
                        };
                        // The existing native clipboard action shows @copied after its real write.
                        return vec![UiAction::CopyToClipboard(value.clone())];
                    }
                }
            }
            UiInput::KeyEscape => self.shown = false,
            UiInput::Scroll { amount } => {
                for index in 0..2 {
                    let bounds = self.history(index);
                    if bounds.contains(self.frame.pointer[0], self.frame.pointer[1]) {
                        let content = self.content_height(index);
                        self.list_scroll[index].wheel(amount, bounds, content);
                    }
                }
            }
            _ => {}
        }
        Vec::new()
    }
    pub fn draw(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        self.frame.background(list, bundle, styles, "@trace");
        let info = self.info.as_ref().unwrap();
        let p = self.panel();
        let s = self.frame.scale;
        for (index, (key, value)) in [
            ("trace.playername", self.player_name.as_str()),
            ("trace.ip", info.ip.as_str()),
            ("trace.language", info.locale.as_str()),
            ("trace.id", info.uuid.as_str()),
        ]
        .into_iter()
        .enumerate()
        {
            let b = self.copy_button(index);
            self.frame.icon_button(
                list,
                styles,
                index + 1,
                b,
                "copySmall",
                "emptyi",
                true,
                false,
            );
            list.color = WHITE;
            list.text(
                bundle.format(key, &[value]),
                [b.x + b.width + 4.0 * s, b.y + b.height / 2.0],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        for (index, (key, value)) in [
            ("trace.modclient", Text(if info.modded { "true" } else { "false" })),
            ("trace.mobile", Text(if info.mobile { "true" } else { "false" })),
            ("trace.times.joined", Integer(info.times_joined.into())),
            ("trace.times.kicked", Integer(info.times_kicked.into())),
        ]
        .into_iter()
        .enumerate()
        {
            list.color = WHITE;
            list.text(
                bundle.format_values(key, &[value]),
                [
                    p.x + 14.0 * s,
                    p.y + p.height - (143.0 + 30.0 * index as f32) * s,
                ],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        for (index, values) in [&info.ips, &info.names].into_iter().enumerate() {
            let bounds = self.history(index);
            list.color = WHITE;
            list.text(
                bundle.resolve(if index == 0 {
                    "@trace.ips"
                } else {
                    "@trace.names"
                }),
                [p.x + 14.0 * s, bounds.y + bounds.height + 18.0 * s],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            let scroll = &self.list_scroll[index];
            let content = self.content_height(index);
            let offset = scroll.offset(bounds, content);
            let mut area = bounds;
            area.width = SettingsScroll::content_width(bounds, content, s);
            list.push_clip(area.rect());
            for (row, value) in values.iter().enumerate() {
                list.color = rgba(0xbfbfbfff);
                list.text(
                    value,
                    [
                        bounds.x,
                        bounds.y + bounds.height + offset
                            - (row as f32 + 0.5) * 28.0 * s,
                    ],
                    s,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
            }
            list.pop_clip();
            scroll.draw(list, styles, bounds, content, s);
        }
        self.frame.text_button(
            list,
            bundle,
            styles,
            0,
            self.frame.close_button(),
            "@back",
            Some("left"),
            true,
        );
        list.reset();
    }
}
