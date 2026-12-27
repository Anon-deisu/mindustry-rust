// Source: core/src/mindustry/ui/dialogs/TraceDialog.java
use super::network_widgets::DialogFrame;
use crate::{
    entities::comp::player_comp::Player,
    graphics::draw::{DrawList, FontKind, align},
    net::administration::TraceInfo,
    ui::{
        Bundle, Styles, UiAction, UiInput,
        element::{Bounds, WHITE, rgba},
    },
};

pub struct TraceDialog {
    pub shown: bool,
    frame: DialogFrame,
    player_name: String,
    info: Option<TraceInfo>,
    list_scroll: [f32; 2],
}
impl Default for TraceDialog {
    fn default() -> Self {
        Self {
            shown: false,
            frame: DialogFrame::default(),
            player_name: String::new(),
            info: None,
            list_scroll: [0.0; 2],
        }
    }
}
impl TraceDialog {
    pub fn show(&mut self, player: &Player, info: &TraceInfo) {
        self.player_name = player.name.clone().unwrap();
        self.info = Some(info.clone());
        self.list_scroll = [0.0; 2];
        self.shown = true;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
    }
    fn panel(&self) -> Bounds {
        self.frame.center(580.0, 640.0)
    }
    fn copy_button(&self, index: usize) -> Bounds {
        let p = self.panel();
        let s = self.frame.scale;
        Bounds::new(
            p.x + 14.0 * s,
            p.y + p.height - 14.0 * s - (index + 1) as f32 * 30.0 * s,
            28.0 * s,
            28.0 * s,
        )
    }
    fn history(&self, index: usize) -> Bounds {
        let p = self.panel();
        let s = self.frame.scale;
        let height = (p.height - 300.0 * s) / 2.0;
        Bounds::new(
            p.x + 34.0 * s,
            p.y + 14.0 * s + (1 - index) as f32 * (height + 28.0 * s),
            p.width - 48.0 * s,
            height,
        )
    }
    fn buttons(&self) -> Vec<(usize, Bounds, bool)> {
        let mut buttons = vec![(0, self.frame.footer(0, 1), true)];
        buttons.extend((0..4).map(|index| (index + 1, self.copy_button(index), true)));
        buttons
    }
    pub fn input(&mut self, event: UiInput, _bundle: &Bundle) -> Vec<UiAction> {
        match event {
            UiInput::PointerMoved { x, y } => self.frame.pointer = [x, y],
            UiInput::PointerDown => self.frame.pressed = self.frame.hits(self.buttons()),
            UiInput::PointerUp => {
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
                let info = self.info.as_ref().unwrap();
                for (index, count) in [info.ips.len(), info.names.len()].into_iter().enumerate() {
                    let bounds = self.history(index);
                    if bounds.contains(self.frame.pointer[0], self.frame.pointer[1]) {
                        self.list_scroll[index] =
                            (self.list_scroll[index] + amount * 30.0 * self.frame.scale).clamp(
                                0.0,
                                (count as f32 * 28.0 * self.frame.scale - bounds.height).max(0.0),
                            );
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
            ("trace.modclient", info.modded.to_string()),
            ("trace.mobile", info.mobile.to_string()),
            ("trace.times.joined", info.times_joined.to_string()),
            ("trace.times.kicked", info.times_kicked.to_string()),
        ]
        .into_iter()
        .enumerate()
        {
            list.color = WHITE;
            list.text(
                bundle.format(key, &[&value]),
                [
                    p.x + 14.0 * s,
                    p.y + p.height - (150.0 + 30.0 * index as f32) * s,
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
            list.push_clip(bounds.rect());
            for (row, value) in values.iter().enumerate() {
                list.color = rgba(0xbfbfbfff);
                list.text(
                    value,
                    [
                        bounds.x,
                        bounds.y + bounds.height + self.list_scroll[index]
                            - (row as f32 + 0.5) * 28.0 * s,
                    ],
                    s,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
            }
            list.pop_clip();
        }
        self.frame.button(
            list,
            bundle,
            styles,
            0,
            self.frame.footer(0, 1),
            "@back",
            true,
        );
        list.reset();
    }
}
