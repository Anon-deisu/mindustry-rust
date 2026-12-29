// Source: core/src/mindustry/ui/dialogs/CampaignRulesDialog.java
use super::network_widgets::{DialogFrame, DialogTooltips};
use crate::{
    ContentId,
    arc::scene::ui::{scroll_pane::ScrollPane, tooltip::TooltipTarget},
    game::Difficulty,
    graphics::draw::{DrawList, FontKind, align},
    type_::Planet,
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE},
        fonts::icon_code,
        icon_draw::centered,
        menu_builder::MenuAssetSource,
    },
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Rule {
    Invasion,
    Fog,
    HideSpawns,
    RandomWaveAi,
    PauseDisabled,
    RtsAi,
    ClearOnLoss,
}
impl Rule {
    fn key(self) -> &'static str {
        match self {
            Self::Invasion => "@rules.invasions",
            Self::Fog => "@rules.fog",
            Self::HideSpawns => "@rules.hidespawns",
            Self::RandomWaveAi => "@rules.randomwaveai",
            Self::PauseDisabled => "@rules.pauseDisabled",
            Self::RtsAi => "@rules.rtsai.campaign",
            Self::ClearOnLoss => "@rules.clearsectoronloss",
        }
    }
    fn info_key(self) -> &'static str {
        match self {
            Self::Invasion => "rules.invasions.info",
            Self::Fog => "rules.fog.info",
            Self::HideSpawns => "rules.hidespawns.info",
            Self::RandomWaveAi => "rules.randomwaveai.info",
            Self::PauseDisabled => "rules.pauseDisabled.info",
            Self::RtsAi => "rules.rtsai.campaign.info",
            Self::ClearOnLoss => "rules.clearsectoronloss.info",
        }
    }
    fn checked(self, planet: &Planet) -> bool {
        let r = &planet.campaign_rules;
        match self {
            Self::Invasion => r.sector_invasion,
            Self::Fog => r.fog,
            Self::HideSpawns => r.hide_spawns,
            Self::RandomWaveAi => r.random_wave_ai,
            Self::PauseDisabled => r.pause_disabled,
            Self::RtsAi => r.rts_ai,
            Self::ClearOnLoss => r.clear_sector_on_lose,
        }
    }
    fn toggle(self, planet: &mut Planet) {
        let r = &mut planet.campaign_rules;
        let v = match self {
            Self::Invasion => &mut r.sector_invasion,
            Self::Fog => &mut r.fog,
            Self::HideSpawns => &mut r.hide_spawns,
            Self::RandomWaveAi => &mut r.random_wave_ai,
            Self::PauseDisabled => &mut r.pause_disabled,
            Self::RtsAi => &mut r.rts_ai,
            Self::ClearOnLoss => &mut r.clear_sector_on_lose,
        };
        *v = !*v;
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Back,
    Difficulty(Difficulty),
    Rule(Rule),
}
#[derive(Default)]
pub struct CampaignRulesDialog {
    pub shown: bool,
    pub planet: Option<ContentId>,
    frame: DialogFrame,
    pressed: Option<Hit>,
    buttons: Vec<(Hit, Bounds)>,
    tooltips: DialogTooltips,
    targets: Vec<TooltipTarget>,
    scroll: ScrollPane,
}
impl CampaignRulesDialog {
    pub fn show(&mut self, planet: ContentId) {
        self.planet = Some(planet);
        self.shown = true;
        self.rebuild();
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        if (width, height, scale) != (self.frame.width, self.frame.height, self.frame.scale) {
            self.frame.resize(width, height, scale);
            self.rebuild();
        }
    }
    fn rebuild(&mut self) {
        self.scroll = ScrollPane::default();
        self.pressed = None;
        self.buttons.clear();
        self.targets.clear();
        self.tooltips = DialogTooltips::default();
    }
    pub(super) fn act(&mut self, delta: f32) {
        if self.shown {
            self.scroll.act(delta);
        }
    }
    pub fn tooltip_targets(&self) -> Vec<TooltipTarget> {
        self.targets.clone()
    }
    fn rules(planet: &Planet) -> Vec<Rule> {
        let mut rules = Vec::new();
        if planet.allow_sector_invasion {
            rules.push(Rule::Invasion);
        }
        rules.extend([
            Rule::Fog,
            Rule::HideSpawns,
            Rule::RandomWaveAi,
            Rule::PauseDisabled,
        ]);
        if planet.show_rts_ai_rule {
            rules.push(Rule::RtsAi);
        }
        if !planet.clear_sector_on_lose {
            rules.push(Rule::ClearOnLoss);
        }
        rules
    }
    fn hit(&self) -> Option<Hit> {
        let [x, y] = self.frame.pointer;
        if close_bounds(&self.frame).contains(x, y) {
            return Some(Hit::Back);
        }
        if !self.scroll.area.contains(x, y) {
            return None;
        }
        self.buttons
            .iter()
            .find(|(_, b)| b.contains(x, y))
            .map(|(hit, _)| *hit)
    }
    /// A returned planet must be saved and applied to the live campaign rules by the owner.
    pub fn input(&mut self, event: UiInput, planet: &mut Planet) -> Option<ContentId> {
        match event {
            UiInput::PointerMoved { x, y } => {
                self.frame.pointer = [x, y];
                if self.scroll.drag(self.frame.pointer) {
                    self.pressed = None;
                }
            }
            UiInput::PointerDown => {
                if !self.scroll.press(self.frame.pointer, true) {
                    self.pressed = self.hit();
                }
            }
            UiInput::PointerUp => {
                if self.scroll.release(self.frame.pointer) {
                    self.pressed = None;
                }
                let hit = self.hit();
                if self.pressed.take() == hit {
                    match hit {
                        Some(Hit::Back) => {
                            self.shown = false;
                            return self.planet;
                        }
                        Some(Hit::Difficulty(diff)) => planet.campaign_rules.difficulty = diff,
                        Some(Hit::Rule(rule)) => rule.toggle(planet),
                        None => {}
                    }
                }
            }
            UiInput::KeyEscape => {
                self.shown = false;
                return self.planet;
            }
            UiInput::Scroll { amount } => self.scroll.wheel(0.0, amount),
            _ => {}
        }
        None
    }
    fn register(&mut self, hit: Hit, bounds: Bounds, info: Option<&str>) {
        self.buttons.push((hit, bounds));
        if let Some(text) = info {
            let area = self.scroll.area;
            let y = bounds.y.max(area.y);
            let top = (bounds.y + bounds.height).min(area.y + area.height);
            let x = bounds.x.max(area.x);
            let right = (bounds.x + bounds.width).min(area.x + area.width);
            if top > y && right > x {
                let clipped = Bounds::new(x, y, right - x, top - y);
                self.targets
                    .push(self.tooltips.target(self.buttons.len(), clipped, text));
            }
        }
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        planet: &Planet,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        atlas: &impl MenuAssetSource,
    ) {
        self.frame
            .background(list, bundle, styles, "@campaign.difficulty");
        let s = self.frame.scale;
        let columns = if self.frame.height > self.frame.width {
            2
        } else {
            5
        };
        let rules = Self::rules(planet);
        let check = atlas.region("check-off");
        let check_width = check.width * s;
        let row_height = (check.height * s).max(metrics.line_height(FontKind::Default, s));
        let group_width = (columns as f32 * 140.0 + 20.0) * s;
        let group_height = (Difficulty::ALL.len().div_ceil(columns) as f32 * 50.0 + 20.0) * s;
        let content_width = rules.iter().fold(group_width, |width, rule| {
            width.max(
                check_width
                    + 4.0 * s
                    + metrics.width(bundle.resolve(rule.key()), FontKind::Default, s),
            )
        });
        let height = group_height + 10.0 * s + (row_height + 10.0 * s) * rules.len() as f32;
        let style = styles.get("defaultPane");
        self.scroll.set_style(style, atlas, s);
        let pref_width = content_width + 10.0 * s;
        let pane_height = self.frame.height - 154.0 * s;
        let width = if height > pane_height {
            pref_width + atlas.region("scroll-knob-vertical-black").width * s
        } else {
            pref_width
        };
        let width = width.min(self.frame.width);
        let pane = Bounds::new(
            (self.frame.width - width) / 2.0,
            82.0 * s,
            width,
            pane_height,
        );
        let widget = self.scroll.layout(pane, [pref_width, height]);
        self.buttons.clear();
        self.targets.clear();
        let x = widget.x + 5.0 * s;
        let group_y = widget.y + widget.height - 5.0 * s - group_height;
        list.push_clip(self.scroll.area.rect());
        list.color = WHITE;
        list.nine_patch("button", [x, group_y, group_width, group_height], s);
        let [px, py] = self.frame.pointer;
        for (index, diff) in Difficulty::ALL.into_iter().enumerate() {
            let b = Bounds::new(
                x + (10.0 + (index % columns) as f32 * 140.0) * s,
                group_y + group_height - (10.0 + (index / columns + 1) as f32 * 50.0) * s,
                140.0 * s,
                50.0 * s,
            );
            let state = if self.pressed == Some(Hit::Difficulty(diff)) && b.contains(px, py) {
                "down"
            } else if planet.campaign_rules.difficulty == diff {
                "checked"
            } else if b.contains(px, py) {
                "over"
            } else {
                "up"
            };
            styles
                .get("flatTogglet")
                .drawable(state)
                .unwrap()
                .draw(list, b, s, 1.0);
            list.color = WHITE;
            list.text(
                bundle.resolve(&format!("@{}", diff.localized_key())),
                [b.x + b.width / 2.0, b.y + b.height / 2.0],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            let info = diff.info(|key, arg| match arg {
                Some(arg) => bundle.format(key, &[arg]),
                None => bundle.resolve(&format!("@{key}")).to_owned(),
            });
            self.register(Hit::Difficulty(diff), b, Some(&info));
        }
        for (index, rule) in rules.into_iter().enumerate() {
            let b = Bounds::new(
                x,
                group_y - (index + 1) as f32 * (row_height + 10.0 * s),
                content_width,
                row_height,
            );
            let image = match (rule.checked(planet), b.contains(px, py)) {
                (true, true) => "checkboxOnOver",
                (true, false) => "checkboxOn",
                (false, true) => "checkboxOver",
                (false, false) => "checkboxOff",
            };
            let cy = b.y + b.height / 2.0;
            styles.get("defaultCheck").drawable(image).unwrap().draw(
                list,
                Bounds::new(
                    x,
                    cy - check.height * s / 2.0,
                    check_width,
                    check.height * s,
                ),
                s,
                1.0,
            );
            list.color = WHITE;
            list.text(
                bundle.resolve(rule.key()),
                [x + check_width + 4.0 * s, cy],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            self.register(Hit::Rule(rule), b, bundle.get(rule.info_key()));
        }
        list.pop_clip();
        self.scroll.draw_bars(list, style, s, WHITE);
        draw_close(
            &self.frame,
            self.pressed == Some(Hit::Back),
            list,
            bundle,
            styles,
            metrics,
        );
    }
}

pub(super) fn close_bounds(frame: &DialogFrame) -> Bounds {
    let s = frame.scale;
    Bounds::new(frame.width / 2.0 - 105.0 * s, 8.0 * s, 210.0 * s, 64.0 * s)
}

pub(super) fn draw_close(
    frame: &DialogFrame,
    pressed: bool,
    list: &mut DrawList,
    bundle: &Bundle,
    styles: &Styles,
    metrics: &impl TextMetrics,
) {
    let b = close_bounds(frame);
    let s = frame.scale;
    let over = b.contains(frame.pointer[0], frame.pointer[1]);
    let state = if pressed && over {
        "down"
    } else if over {
        "over"
    } else {
        "up"
    };
    styles
        .get("defaultt")
        .drawable(state)
        .unwrap()
        .draw(list, b, s, 1.0);
    let label = bundle.resolve("@back");
    let width = metrics.width(label, FontKind::Default, s);
    let cx = b.x + b.width / 2.0;
    let cy = b.y + b.height / 2.0;
    list.color = WHITE;
    centered(
        list,
        icon_code("left").unwrap(),
        [cx - width / 2.0 - 2.0 * s, cy],
    );
    list.text(
        label,
        [cx + 18.0 * s, cy],
        s,
        0.0,
        align::CENTER,
        FontKind::Default,
    );
}
