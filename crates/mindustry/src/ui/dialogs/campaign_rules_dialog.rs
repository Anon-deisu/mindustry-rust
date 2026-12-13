// Source: core/src/mindustry/ui/dialogs/CampaignRulesDialog.java
use crate::{
    ContentId,
    arc::scene::ui::tooltip::{Tooltip, TooltipTarget},
    game::Difficulty,
    graphics::draw::{DrawList, FontKind, align},
    type_::Planet,
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, WHITE},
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
pub struct CampaignRulesDialog {
    pub shown: bool,
    pub planet: Option<ContentId>,
    viewport: [f32; 2],
    scale: f32,
    pointer: [f32; 2],
    pressed: Option<Hit>,
    scroll: f32,
    difficulty_tips: Vec<Tooltip>,
    rule_tips: Vec<(usize, Tooltip)>,
}
impl Default for CampaignRulesDialog {
    fn default() -> Self {
        Self {
            shown: false,
            planet: None,
            viewport: [0.0; 2],
            scale: 1.0,
            pointer: [0.0; 2],
            pressed: None,
            scroll: 0.0,
            difficulty_tips: Vec::new(),
            rule_tips: Vec::new(),
        }
    }
}
impl CampaignRulesDialog {
    pub fn show(&mut self, planet: ContentId) {
        self.planet = Some(planet);
        self.shown = true;
        self.rebuild();
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.viewport = [width, height];
        self.scale = scale;
        if self.shown {
            self.rebuild();
        }
    }
    fn rebuild(&mut self) {
        self.scroll = 0.0;
        self.pressed = None;
        self.detach_tips();
    }
    fn detach_tips(&mut self) {
        for tip in self.difficulty_tips.drain(..) {
            tip.set_attached(false);
        }
        for (_, tip) in self.rule_tips.drain(..) {
            tip.set_attached(false);
        }
    }
    fn hide(&mut self) -> Option<ContentId> {
        self.shown = false;
        self.detach_tips();
        self.planet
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
    fn columns(&self) -> usize {
        if self.viewport[1] > self.viewport[0] {
            2
        } else {
            5
        }
    }
    fn pane(&self) -> Bounds {
        let width = self.columns() as f32 * 140.0 * self.scale + 20.0 * self.scale;
        Bounds::new(
            (self.viewport[0] - width) / 2.0,
            82.0 * self.scale,
            width,
            self.viewport[1] - 154.0 * self.scale,
        )
    }
    fn difficulty(&self, index: usize) -> Bounds {
        let p = self.pane();
        Bounds::new(
            p.x + 10.0 * self.scale + (index % self.columns()) as f32 * 140.0 * self.scale,
            p.y + p.height
                - 10.0 * self.scale
                - (index / self.columns() + 1) as f32 * 50.0 * self.scale
                + self.scroll,
            140.0 * self.scale,
            50.0 * self.scale,
        )
    }
    fn row(&self, index: usize) -> Bounds {
        let p = self.pane();
        Bounds::new(
            p.x + 5.0 * self.scale,
            p.y + p.height
                - (30.0
                    + Difficulty::ALL.len().div_ceil(self.columns()) as f32 * 50.0
                    + (index + 1) as f32 * 48.0)
                    * self.scale
                + self.scroll,
            p.width - 10.0 * self.scale,
            48.0 * self.scale,
        )
    }
    fn back(&self) -> Bounds {
        Bounds::new(
            self.viewport[0] / 2.0 - 105.0 * self.scale,
            8.0 * self.scale,
            210.0 * self.scale,
            64.0 * self.scale,
        )
    }
    fn hit(&self, planet: &Planet) -> Option<Hit> {
        let [x, y] = self.pointer;
        if self.back().contains(x, y) {
            return Some(Hit::Back);
        }
        if !self.pane().contains(x, y) {
            return None;
        }
        for (i, diff) in Difficulty::ALL.iter().enumerate() {
            if self.difficulty(i).contains(x, y) {
                return Some(Hit::Difficulty(*diff));
            }
        }
        Self::rules(planet)
            .iter()
            .enumerate()
            .find(|(i, _)| self.row(*i).contains(x, y))
            .map(|(_, rule)| Hit::Rule(*rule))
    }
    // Keep the listeners on the current controls as the pane scrolls; only
    // the part of each cell inside the pane can receive pointer events.
    pub fn tooltip_targets(&mut self, planet: &Planet, bundle: &Bundle) -> Vec<TooltipTarget> {
        if self.difficulty_tips.is_empty() {
            for diff in Difficulty::ALL {
                let text = diff.info(|key, arg| match arg {
                    Some(arg) => bundle.format(key, &[arg]),
                    None => bundle.get(key).unwrap().to_owned(),
                });
                self.difficulty_tips.push(Tooltip::new(text));
            }
            for (i, rule) in Self::rules(planet).into_iter().enumerate() {
                if let Some(text) = bundle.get(&format!("{}.info", &rule.key()[1..])) {
                    self.rule_tips.push((i, Tooltip::new(text)));
                }
            }
        }
        let pane = self.pane();
        let difficulties = self.difficulty_tips.iter().enumerate()
            .map(|(i, tip)| (self.difficulty(i), tip));
        let rules = self.rule_tips.iter().map(|(i, tip)| (self.row(*i), tip));
        difficulties.chain(rules).filter_map(|(b, tip)| {
            let bottom = b.y.max(pane.y);
            let top = (b.y + b.height).min(pane.y + pane.height);
            tip.set_attached(top > bottom);
            (top > bottom).then(|| TooltipTarget {
                tooltip: tip.clone(),
                bounds: Bounds::new(b.x, bottom, b.width, top - bottom),
            })
        }).collect()
    }
    /// A returned planet must be saved and applied to the live campaign rules by the owner.
    pub fn input(&mut self, event: UiInput, planet: &mut Planet) -> Option<ContentId> {
        match event {
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::PointerDown => self.pressed = self.hit(planet),
            UiInput::PointerUp => {
                let hit = self.hit(planet);
                if self.pressed.take() == hit {
                    match hit {
                        Some(Hit::Back) => return self.hide(),
                        Some(Hit::Difficulty(diff)) => planet.campaign_rules.difficulty = diff,
                        Some(Hit::Rule(rule)) => rule.toggle(planet),
                        None => {}
                    }
                }
            }
            UiInput::KeyEscape => return self.hide(),
            UiInput::Scroll { amount } => {
                let h = (30.0
                    + Difficulty::ALL.len().div_ceil(self.columns()) as f32 * 50.0
                    + Self::rules(planet).len() as f32 * 48.0)
                    * self.scale;
                self.scroll = (self.scroll + amount * 32.0 * self.scale)
                    .clamp(0.0, (h - self.pane().height).max(0.0));
            }
            _ => {}
        }
        None
    }
    pub fn draw(&self, list: &mut DrawList, planet: &Planet, bundle: &Bundle, styles: &Styles) {
        if !self.shown {
            return;
        }
        styles.drawables["black9"].draw(
            list,
            Bounds::new(0.0, 0.0, self.viewport[0], self.viewport[1]),
            self.scale,
            1.0,
        );
        list.color = WHITE;
        list.text(
            bundle.resolve("@campaign.difficulty"),
            [self.viewport[0] / 2.0, self.viewport[1] - 36.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        let hover = self.hit(planet);
        list.push_clip(self.pane().rect());
        for (i, diff) in Difficulty::ALL.iter().enumerate() {
            let b = self.difficulty(i);
            let over = hover == Some(Hit::Difficulty(*diff));
            styles
                .get("flatTogglet")
                .drawable(if over && self.pressed == hover {
                    "down"
                } else if planet.campaign_rules.difficulty == *diff {
                    "checked"
                } else if over {
                    "over"
                } else {
                    "up"
                })
                .unwrap()
                .draw(list, b, self.scale, 1.0);
            list.color = WHITE;
            list.text(
                bundle.resolve(&format!("@{}", diff.localized_key())),
                [b.x + b.width / 2.0, b.y + b.height / 2.0],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        for (i, rule) in Self::rules(planet).iter().enumerate() {
            let b = self.row(i);
            list.color = WHITE;
            styles
                .get("defaultCheck")
                .drawable(match (rule.checked(planet), hover == Some(Hit::Rule(*rule))) {
                    (true, true) => "checkboxOnOver",
                    (true, false) => "checkboxOn",
                    (false, true) => "checkboxOver",
                    (false, false) => "checkboxOff",
                })
                .unwrap()
                .draw(
                    list,
                    Bounds::new(
                        b.x + 4.0 * self.scale,
                        b.y + b.height / 2.0 - 14.0 * self.scale,
                        28.0 * self.scale,
                        28.0 * self.scale,
                    ),
                    self.scale,
                    1.0,
                );
            list.text(
                bundle.resolve(rule.key()),
                [b.x + 44.0 * self.scale, b.y + b.height / 2.0],
                self.scale,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        list.pop_clip();
        let b = self.back();
        styles
            .get("defaultt")
            .drawable("up")
            .unwrap()
            .draw(list, b, self.scale, 1.0);
        list.color = WHITE;
        list.text(
            bundle.resolve("@back"),
            [b.x + b.width / 2.0, b.y + b.height / 2.0],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
    }
}
