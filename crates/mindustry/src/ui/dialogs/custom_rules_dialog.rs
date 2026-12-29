// Source: core/src/mindustry/ui/dialogs/CustomRulesDialog.java
//! Direct Rules scalar/team editing with the source conditions and unit conversions.
//! Scalar/team rules and content-backed loadout/ban dialogs borrow the canonical game catalog.
pub(super) mod fields;
use fields::RuleFields;
use super::{
    banned_content_dialog::{BannedCatalog, BannedCatalogMut, BannedContentDialog},
    color_picker::ColorPicker,
    loadout_dialog::{LoadoutAction, LoadoutDialog},
    network_widgets::ContentTooltips,
    weather_dialog::WeatherDialog,
};
use crate::ui::{
    Bundle, Styles, UiAction, UiInput,
    element::{Bounds, TextMetrics, WHITE, rgba},
    menu_builder::MenuAssetSource,
    fonts::{Cursor, icon_code, icon_font},
};
use crate::{
    TeamId,
    arc::{
        scene::ui::{text_field::TextFieldStyle, tooltip::TooltipTarget},
        util::strings::{parse_float, parse_int},
    },
    game::{Rules, Team},
    graphics::draw::{DrawList, FontKind, align},
};
use std::io;

#[derive(Clone, Copy)]
enum RuleValue {
    Boolean(bool),
    Number(f32),
    Integer(i32),
}
#[derive(Clone, Copy)]
enum RuleKind {
    Check,
    Number { integer: bool, min: f32, max: f32 },
}
pub struct RuleField {
    category: &'static str,
    label: &'static str,
    team: Option<TeamId>,
    kind: RuleKind,
    get: Box<dyn Fn(&Rules) -> RuleValue>,
    set: Box<dyn Fn(&mut Rules, RuleValue)>,
    enabled: Box<dyn Fn(&Rules, bool) -> bool>,
}
impl RuleField {
    fn integer(
        category: &'static str,
        label: &'static str,
        team: Option<TeamId>,
        min: i32,
        max: i32,
        get: impl Fn(&Rules) -> i32 + 'static,
        set: impl Fn(&mut Rules, i32) + 'static,
        enabled: impl Fn(&Rules, bool) -> bool + 'static,
    ) -> Self {
        Self {
            category,
            label,
            team,
            kind: RuleKind::Number {
                integer: true,
                min: min as f32,
                max: max as f32,
            },
            get: Box::new(move |rules| RuleValue::Integer(get(rules))),
            set: Box::new(move |rules, value| {
                let RuleValue::Integer(value) = value else {
                    unreachable!()
                };
                set(rules, value);
            }),
            enabled: Box::new(enabled),
        }
    }

    fn check(
        category: &'static str,
        label: &'static str,
        team: Option<TeamId>,
        get: impl Fn(&Rules) -> bool + 'static,
        set: impl Fn(&mut Rules, bool) + 'static,
        enabled: impl Fn(&Rules, bool) -> bool + 'static,
    ) -> Self {
        Self {
            category,
            label,
            team,
            kind: RuleKind::Check,
            get: Box::new(move |rules| RuleValue::Boolean(get(rules))),
            set: Box::new(move |rules, value| {
                let RuleValue::Boolean(value) = value else {
                    unreachable!()
                };
                set(rules, value);
            }),
            enabled: Box::new(enabled),
        }
    }
    fn number(
        category: &'static str,
        label: &'static str,
        team: Option<TeamId>,
        integer: bool,
        min: f32,
        max: f32,
        get: impl Fn(&Rules) -> f32 + 'static,
        set: impl Fn(&mut Rules, f32) + 'static,
        enabled: impl Fn(&Rules, bool) -> bool + 'static,
    ) -> Self {
        Self {
            category,
            label,
            team,
            kind: RuleKind::Number { integer, min, max },
            get: Box::new(move |rules| RuleValue::Number(get(rules))),
            set: Box::new(move |rules, value| {
                let RuleValue::Number(value) = value else {
                    unreachable!()
                };
                set(rules, value);
            }),
            enabled: Box::new(enabled),
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Hit {
    Search,
    Field(usize),
    Info(usize, &'static str),
    Team(TeamId),
    DefaultTeam(TeamId),
    WaveTeam(TeamId),
    Back,
    Edit,
    Reset,
    Copy,
    Paste,
    Music(bool),
    Child(RulesChild),
    Planet(crate::ContentId),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RulesClipboardCommand {
    Read,
    Copy,
    Paste,
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum RulesChild {
    Loadout,
    BannedBlocks,
    BannedUnits,
    Weather,
    AmbientLight,
}
impl RulesChild {
    fn width(self) -> f32 {
        match self {
            Self::AmbientLight | Self::Weather => 250.0,
            _ => 300.0,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Loadout => "@configure",
            Self::BannedBlocks => "@bannedblocks",
            Self::BannedUnits => "@bannedunits",
            Self::Weather => "@rules.weather",
            Self::AmbientLight => "@rules.ambientlight",
        }
    }
    fn category(self) -> &'static str {
        match self {
            Self::Loadout | Self::BannedBlocks => "resourcesbuilding",
            Self::BannedUnits => "unit",
            Self::Weather => "environment",
            Self::AmbientLight => "light",
        }
    }
}
enum Row {
    Heading(&'static str),
    Field(usize),
    Team(TeamId),
    ChooseTeam(bool),
    Child(RulesChild),
    Music(bool),
    Planets,
}

enum RuleInfo<'a> {
    Tooltip(usize, &'a str),
    Button(Hit, Bounds),
}

#[derive(Default)]
pub struct RulesContentResponse {
    pub message: Option<String>,
    pub actions: Vec<UiAction>,
}

pub struct CustomRulesDialog {
    pub shown: bool,
    pub show_rule_edit_rule: bool,
    pub rule_search: String,
    pub in_game: bool,
    pub changed: bool,
    fields: Vec<RuleField>,
    team_shown: [bool; 6],
    editors: RuleFields<Hit>,
    pressed: Option<Hit>,
    width: f32,
    height: f32,
    scale: f32,
    scroll: f32,
    pointer: [f32; 2],
    mobile: bool,
    tooltips: ContentTooltips,
    edit_shown: bool,
    clipboard_available: bool,
    clipboard_command: Option<RulesClipboardCommand>,
    planets: Option<Vec<(crate::ContentId, String)>>,
    planet_choice: Option<crate::ContentId>,
    child_request: Option<RulesChild>,
    pub loadout: LoadoutDialog,
    pub banned_blocks: BannedContentDialog,
    pub banned_units: BannedContentDialog,
    pub weather: WeatherDialog,
    pub color_picker: ColorPicker,
}
impl CustomRulesDialog {
    pub(crate) fn edit_dialog_shown(&self) -> bool {
        self.edit_shown
    }

    pub fn new(show_rule_edit_rule: bool) -> Self {
        Self {
            shown: false,
            show_rule_edit_rule,
            rule_search: String::new(),
            in_game: false,
            changed: false,
            fields: Self::source_fields(show_rule_edit_rule),
            team_shown: [false; 6],
            editors: RuleFields::new(),
            pressed: None,
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            scroll: 0.0,
            pointer: [0.0, 0.0],
            mobile: false,
            tooltips: ContentTooltips::default(),
            edit_shown: false,
            clipboard_available: false,
            clipboard_command: None,
            planets: None,
            planet_choice: None,
            child_request: None,
            loadout: LoadoutDialog::default(),
            banned_blocks: BannedContentDialog::default(),
            banned_units: BannedContentDialog::default(),
            weather: WeatherDialog::default(),
            color_picker: ColorPicker::default(),
        }
    }
    pub fn show(&mut self, rules: &Rules) {
        self.shown = true;
        self.scroll = 0.0;
        self.pressed = None;
        self.edit_shown = false;
        self.child_request = None;
        self.planet_choice = None;
        self.editors = RuleFields::new();
        self.editors.add_search(Hit::Search, self.rule_search.clone());
        self.rebuild_fields(rules);
    }
    fn rebuild_fields(&mut self, rules: &Rules) {
        self.team_shown = [false; 6];
        self.tooltips = ContentTooltips::default();
        self.editors.begin_layout();
        for (dark, music) in [(false, &rules.ambient_music), (true, &rules.dark_music)] {
            self.editors.add_validated(
                Hit::Music(dark),
                Self::music_text(music.as_deref()),
                |text| Self::parse_music(text).is_some(),
            );
        }
        for (index, field) in self.fields.iter().enumerate() {
            let RuleKind::Number { integer, min, max } = field.kind else { continue };
            let initial = match (field.get)(rules) {
                RuleValue::Number(value) => crate::arc::util::floating_decimal::float_to_java_string(value),
                RuleValue::Integer(value) => value.to_string(),
                RuleValue::Boolean(_) => unreachable!(),
            };
            self.editors.add_validated(Hit::Field(index), initial, move |text| {
                if integer {
                    (min as i32..=max as i32).contains(&parse_int(text, i32::MIN))
                } else {
                    let value = parse_float(text, f32::NEG_INFINITY);
                    value >= 0.0 && (min..=max).contains(&value)
                }
            });
        }
    }

    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !self.shown || self.edit_shown {
            return None;
        }
        if self.weather.shown {
            return self.weather.focused_text_field_id();
        }
        if self.has_content_child() {
            return None;
        }
        self.editors.focused_id()
    }

    pub fn cancel_native_repeat(&mut self, id: u64) {
        self.editors.cancel_native_repeat(id);
        self.weather.cancel_native_repeat(id);
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
        self.loadout.resize(width, height, scale);
        self.banned_blocks.resize(width, height, scale);
        self.banned_units.resize(width, height, scale);
        self.weather.resize(width, height, scale);
        self.color_picker.resize(width, height, scale);
    }
    fn pane(&self) -> Bounds {
        Bounds::new(
            self.width / 2.0 - 350.0 * self.scale,
            82.0 * self.scale,
            700.0 * self.scale,
            self.height - 202.0 * self.scale,
        )
    }
    fn search_bounds(&self) -> Bounds {
        Bounds::new(
            60.0 * self.scale,
            self.height - 112.0 * self.scale,
            self.width - 120.0 * self.scale,
            40.0 * self.scale,
        )
    }
    fn rows(&self, bundle: &Bundle) -> Vec<Row> {
        let mut result = Vec::new();
        let mut last_category = "";
        let mut last_team = None;
        for (index, field) in self.fields.iter().enumerate() {
            if !bundle
                .resolve(field.label)
                .to_lowercase()
                .contains(&self.rule_search)
            {
                continue;
            }
            if field.category != last_category {
                result.push(Row::Heading(field.category));
                last_category = field.category;
                last_team = None;
            }
            if let Some(team) = field.team {
                if last_team != Some(team) {
                    result.push(Row::Team(team));
                    last_team = Some(team);
                }
                if !self.team_shown[team as usize] {
                    continue;
                }
            }
            result.push(Row::Field(index));
        }
        if self.rule_search.is_empty()
            || bundle
                .resolve("@rules.playerteam")
                .to_lowercase()
                .contains(&self.rule_search)
        {
            result.push(Row::ChooseTeam(false));
        }
        if self.rule_search.is_empty()
            || bundle
                .resolve("@rules.enemyteam")
                .to_lowercase()
                .contains(&self.rule_search)
        {
            result.push(Row::ChooseTeam(true));
        }
        for child in [
            RulesChild::Loadout,
            RulesChild::BannedBlocks,
            RulesChild::BannedUnits,
            RulesChild::Weather,
            RulesChild::AmbientLight,
        ] {
            if !bundle
                .resolve(child.label())
                .to_lowercase()
                .contains(&self.rule_search)
            {
                continue;
            }
            let category = child.category();
            let last = result.iter().rposition(|row| match row {
                Row::Field(index) => self.fields[*index].category == category,
                Row::Heading(name) => *name == category,
                Row::Child(other) => other.category() == category,
                _ => false,
            });
            if let Some(index) = last {
                result.insert(index + 1, Row::Child(child));
            } else {
                result.push(Row::Heading(category));
                result.push(Row::Child(child));
            }
        }
        for dark in [false, true] {
            if !bundle
                .resolve(Self::music_label(dark))
                .to_lowercase()
                .contains(&self.rule_search)
            {
                continue;
            }
            let last = result.iter().rposition(|row| match row {
                Row::Field(index) => self.fields[*index].category == "music",
                Row::Heading(category) => *category == "music",
                Row::Music(_) => true,
                _ => false,
            });
            if let Some(index) = last {
                result.insert(index + 1, Row::Music(dark));
            } else {
                result.push(Row::Heading("music"));
                result.push(Row::Music(dark));
            }
        }
        if self.planets.is_some()
            && bundle
                .resolve("@rules.title.planet")
                .to_lowercase()
                .contains(&self.rule_search)
        {
            let index = result
                .iter()
                .position(|row| matches!(row, Row::Heading("teams")))
                .unwrap_or(result.len());
            result.insert(index, Row::Heading("planet"));
            result.insert(index + 1, Row::Planets);
        }
        result
    }
    fn row_height(&self, row: &Row) -> f32 {
        (match row {
            Row::Heading(_) => 70.0,
            Row::Field(index) => {
                if matches!(self.fields[*index].kind, RuleKind::Check) {
                    42.0
                } else {
                    50.0
                }
            }
            Row::Team(_) => 57.0,
            Row::ChooseTeam(_) => 65.0,
            Row::Child(_) => 54.0,
            Row::Music(_) => 50.0,
            Row::Planets => {
                (self.planets.as_ref().unwrap().len() + 1).div_ceil(3) as f32 * 50.0 + 20.0
            }
        }) * self.scale
    }
    fn row_bounds(&self, bundle: &Bundle) -> Vec<(Row, Bounds)> {
        let pane = self.pane();
        let mut top = pane.y + pane.height + self.scroll;
        self.rows(bundle)
            .into_iter()
            .map(|row| {
                let height = self.row_height(&row);
                top -= height;
                (row, Bounds::new(pane.x, top, pane.width, height))
            })
            .collect()
    }
    pub fn tooltip_targets(&self) -> &[TooltipTarget] {
        if self.edit_shown || self.has_content_child() {
            return &[];
        }
        &self.tooltips.targets
    }
    fn rule_info<'a>(
        &self,
        row: &Row,
        bounds: &mut Bounds,
        bundle: &'a Bundle,
    ) -> Option<RuleInfo<'a>> {
        let (id, label) = match *row {
            Row::Field(index) => (index, self.fields[index].label),
            Row::Music(dark) => (self.fields.len() + usize::from(dark), Self::music_label(dark)),
            _ => return None,
        };
        let key = label.strip_prefix('@')?;
        let text = bundle.get(&format!("{key}.info"))?;
        if self.mobile && self.width >= self.height {
            let side = 32.0 * self.scale;
            bounds.width -= side;
            let button = Bounds::new(
                bounds.x + bounds.width,
                bounds.y + (bounds.height - side) / 2.0,
                side,
                side,
            );
            Some(RuleInfo::Button(Hit::Info(id, label), button))
        } else {
            Some(RuleInfo::Tooltip(id, text))
        }
    }
    fn field_bounds(&self, row: Bounds) -> Bounds {
        Bounds::new(
            row.x + 450.0 * self.scale,
            row.y + 5.0 * self.scale,
            120.0 * self.scale,
            40.0 * self.scale,
        )
    }
    fn layout_fields(&mut self, rows: &[(Row, Bounds)], rules: &Rules) {
        self.editors.begin_layout();
        self.editors.place(Hit::Search, self.search_bounds(), false, self.scale);
        for (row, bounds) in rows {
            match *row {
                Row::Field(index) if matches!(self.fields[index].kind, RuleKind::Number { .. }) => {
                    let disabled = !(self.fields[index].enabled)(rules, self.in_game);
                    self.editors.place(Hit::Field(index), self.field_bounds(*bounds), disabled, self.scale);
                }
                Row::Music(dark) => {
                    self.editors.place(Hit::Music(dark), self.music_bounds(*bounds), rules.disable_music, self.scale);
                }
                _ => {}
            }
        }
    }
    pub fn set_planets(&mut self, planets: &crate::content::Planets) {
        self.planets = Some(
            planets
                .all
                .iter()
                .filter(|planet| planet.accessible && planet.visible && planet.is_landable())
                .map(|planet| (planet.id, planet.localized_name.clone()))
                .collect(),
        );
    }
    pub fn take_planet_choice(&mut self) -> Option<crate::ContentId> {
        self.planet_choice.take()
    }
    fn planet_button(&self, row: Bounds, index: usize) -> Bounds {
        Bounds::new(
            row.x + 10.0 * self.scale + (index % 3) as f32 * 140.0 * self.scale,
            row.y + row.height - 10.0 * self.scale - (index / 3 + 1) as f32 * 50.0 * self.scale,
            140.0 * self.scale,
            50.0 * self.scale,
        )
    }
    pub fn apply_planet(
        &mut self,
        rules: &mut Rules,
        planet: &crate::type_::Planet,
        registry: &crate::content::ContentRegistry,
    ) -> Result<(), String> {
        if planet.id == crate::content::Planets::SUN {
            use crate::world::meta::env;
            rules.attributes.clear();
            rules.env =
                env::TERRESTRIAL | env::SPORES | env::GROUND_OIL | env::GROUND_WATER | env::OXYGEN;
            rules.planet = planet.id;
        } else {
            planet.apply_custom_rules_with_registry(rules, registry)?;
        }
        self.changed = true;
        Ok(())
    }
    fn back(&self) -> Bounds {
        Bounds::new(
            self.width / 2.0 - 215.0 * self.scale,
            8.0 * self.scale,
            210.0 * self.scale,
            64.0 * self.scale,
        )
    }
    fn edit(&self) -> Bounds {
        Bounds::new(
            self.width / 2.0 + 5.0 * self.scale,
            8.0 * self.scale,
            210.0 * self.scale,
            64.0 * self.scale,
        )
    }
    fn reset(&self) -> Bounds {
        self.edit_option(2)
    }
    fn edit_option(&self, index: usize) -> Bounds {
        Bounds::new(
            self.width / 2.0 - 140.0 * self.scale,
            self.height / 2.0 + (68.0 - index as f32 * 68.0) * self.scale,
            280.0 * self.scale,
            64.0 * self.scale,
        )
    }
    pub fn set_clipboard_available(&mut self, text: Option<&str>) {
        self.clipboard_available = text.is_some_and(|text| text.starts_with('{'));
    }
    pub fn take_clipboard_command(&mut self) -> Option<RulesClipboardCommand> {
        self.clipboard_command.take()
    }
    pub fn clipboard_completed(&mut self) {
        self.edit_shown = false;
    }
    fn hit(&self, rules: &Rules, bundle: &Bundle) -> Option<Hit> {
        if self.back().contains(self.pointer[0], self.pointer[1]) {
            return Some(Hit::Back);
        }
        if self.edit_shown {
            if self
                .edit_option(0)
                .contains(self.pointer[0], self.pointer[1])
            {
                return Some(Hit::Copy);
            }
            if self.clipboard_available
                && self
                    .edit_option(1)
                    .contains(self.pointer[0], self.pointer[1])
            {
                return Some(Hit::Paste);
            }
            return self
                .reset()
                .contains(self.pointer[0], self.pointer[1])
                .then_some(Hit::Reset);
        }
        if self.edit().contains(self.pointer[0], self.pointer[1]) {
            return Some(Hit::Edit);
        }
        if self
            .search_bounds()
            .contains(self.pointer[0], self.pointer[1])
        {
            return Some(Hit::Search);
        }
        if !self.pane().contains(self.pointer[0], self.pointer[1]) {
            return None;
        }
        for (row, mut bounds) in self.row_bounds(bundle) {
            if !bounds.contains(self.pointer[0], self.pointer[1]) {
                continue;
            }
            if let Some(RuleInfo::Button(hit, button)) = self.rule_info(&row, &mut bounds, bundle) {
                if button.contains(self.pointer[0], self.pointer[1]) {
                    return Some(hit);
                }
            }
            match row {
                Row::Planets => {
                    let planets = self.planets.as_ref().unwrap();
                    for (index, id) in planets
                        .iter()
                        .map(|(id, _)| *id)
                        .chain(std::iter::once(crate::content::Planets::SUN))
                        .enumerate()
                    {
                        if self
                            .planet_button(bounds, index)
                            .contains(self.pointer[0], self.pointer[1])
                        {
                            return Some(Hit::Planet(id));
                        }
                    }
                }
                Row::Music(dark)
                    if !rules.disable_music
                        && self
                            .music_bounds(bounds)
                            .contains(self.pointer[0], self.pointer[1]) =>
                {
                    return Some(Hit::Music(dark));
                }
                Row::Child(child)
                    if Bounds::new(
                        bounds.x,
                        bounds.y,
                        child.width() * self.scale,
                        50.0 * self.scale,
                    )
                    .contains(self.pointer[0], self.pointer[1]) =>
                {
                    return Some(Hit::Child(child));
                }
                Row::Field(index) if (self.fields[index].enabled)(rules, self.in_game) => {
                    let target = if matches!(self.fields[index].kind, RuleKind::Check) {
                        bounds
                    } else {
                        self.field_bounds(bounds)
                    };
                    if target.contains(self.pointer[0], self.pointer[1]) {
                        return Some(Hit::Field(index));
                    }
                }
                Row::Team(team)
                    if Bounds::new(bounds.x, bounds.y, 260.0 * self.scale, 55.0 * self.scale)
                        .contains(self.pointer[0], self.pointer[1]) =>
                {
                    return Some(Hit::Team(team));
                }
                Row::ChooseTeam(wave) => {
                    for team in Team::base_teams() {
                        if Bounds::new(
                            bounds.x + 250.0 * self.scale + team.id as f32 * 62.0 * self.scale,
                            bounds.y,
                            60.0 * self.scale,
                            60.0 * self.scale,
                        )
                        .contains(self.pointer[0], self.pointer[1])
                        {
                            return Some(if wave {
                                Hit::WaveTeam(team.id)
                            } else {
                                Hit::DefaultTeam(team.id)
                            });
                        }
                    }
                }
                _ => {}
            }
        }
        None
    }
    fn edit_field(&mut self, hit: Hit, text: &str, rules: &mut Rules) {
        match hit {
            Hit::Search => {
                // setupMain rebuilds the rows, not the search actor. Keep the
                // original spacing and selection in the field while filtering.
                self.rule_search = text
                    .trim_matches(|c| c <= ' ')
                    .split(' ')
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_lowercase();
                self.rebuild_fields(rules);
                self.scroll = 0.0;
            }
            Hit::Music(dark) => self.edit_music(dark, text, rules),
            Hit::Field(index) => {
                let field = &self.fields[index];
                let RuleKind::Number { integer, .. } = field.kind else { unreachable!() };
                let value = if integer {
                    RuleValue::Integer(parse_int(text, i32::MIN))
                } else {
                    RuleValue::Number(parse_float(text, f32::NEG_INFINITY))
                };
                (field.set)(rules, value);
                self.changed = true;
            }
            _ => unreachable!(),
        }
    }
    pub fn input(
        &mut self,
        event: UiInput,
        rules: &mut Rules,
        reset_rules: &Rules,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) -> io::Result<Vec<UiAction>> {
        self.input_with_reset(event, rules, || reset_rules.clone(), bundle, metrics)
    }

    pub fn input_with_reset(
        &mut self,
        event: UiInput,
        rules: &mut Rules,
        reset: impl FnOnce() -> Rules,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) -> io::Result<Vec<UiAction>> {
        let mut actions = Vec::new();
        if let UiInput::PointerMoved { x, y } = event {
            self.pointer = [x, y];
        }
        if matches!(event, UiInput::PointerDown) {
            self.pressed = self.hit(rules, bundle);
        }
        if !self.edit_shown {
            if self.editors.needs_layout(&event) {
                self.layout_fields(&self.row_bounds(bundle), rules);
            }
            if let Some((hit, text)) = self.editors.input(
                &event, self.pointer, self.pressed, metrics, &mut actions,
            )? {
                self.edit_field(hit, &text, rules);
            }
        }
        match event {
            UiInput::KeyEscape => {
                if self.edit_shown {
                    self.edit_shown = false;
                } else {
                    self.shown = false;
                }
            }
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed == self.hit(rules, bundle) {
                    match pressed {
                        Some(Hit::Back) => {
                            if self.edit_shown {
                                self.edit_shown = false;
                            } else {
                                self.shown = false;
                            }
                        }
                        Some(Hit::Edit) => {
                            self.edit_shown = true;
                            self.clipboard_available = false;
                            self.clipboard_command = Some(RulesClipboardCommand::Read);
                        }
                        Some(Hit::Copy) => {
                            self.clipboard_command = Some(RulesClipboardCommand::Copy)
                        }
                        Some(Hit::Paste) => {
                            self.clipboard_command = Some(RulesClipboardCommand::Paste)
                        }
                        Some(Hit::Child(child)) => self.child_request = Some(child),
                        Some(Hit::Info(_, label)) => {
                            actions.push(UiAction::ShowInfo(format!("{label}.info")))
                        }
                        Some(Hit::Planet(id)) => self.planet_choice = Some(id),
                        Some(Hit::Reset) => {
                            *rules = reset();
                            self.changed = true;
                            self.show(rules);
                            self.edit_shown = true;
                        }
                        Some(Hit::Team(team)) => {
                            self.team_shown[team as usize] = !self.team_shown[team as usize]
                        }
                        Some(Hit::DefaultTeam(team)) => {
                            rules.default_team = team;
                            self.changed = true;
                        }
                        Some(Hit::WaveTeam(team)) => {
                            rules.wave_team = team;
                            self.changed = true;
                        }
                        Some(Hit::Field(index))
                            if matches!(self.fields[index].kind, RuleKind::Check) =>
                        {
                            let RuleValue::Boolean(value) = (self.fields[index].get)(rules) else {
                                unreachable!()
                            };
                            (self.fields[index].set)(rules, RuleValue::Boolean(!value));
                            self.changed = true;
                        }
                        _ => {}
                    }
                }
            }
            UiInput::Scroll { amount } => {
                let height = self
                    .rows(bundle)
                    .iter()
                    .map(|row| self.row_height(row))
                    .sum::<f32>();
                self.scroll = (self.scroll + amount * 40.0 * self.scale)
                    .clamp(0.0, (height - self.pane().height).max(0.0));
            }
            _ => {}
        }
        Ok(actions)
    }
    pub fn has_content_child(&self) -> bool {
        self.loadout.shown
            || self.banned_blocks.shown
            || self.banned_units.shown
            || self.weather.shown
            || self.color_picker.shown
    }
    fn music_label(dark: bool) -> &'static str {
        if dark {
            "@rules.darkmusic"
        } else {
            "@rules.ambientmusic"
        }
    }
    fn music_text(music: Option<&[crate::audio::MusicContainer]>) -> String {
        music.map_or_else(String::new, |music| {
            music
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        })
    }
    fn parse_music(text: &str) -> Option<Vec<crate::audio::MusicContainer>> {
        crate::io::json_reader::parse_string_array(&format!("[{text}]"))
            .ok()
            .map(|names| {
                names
                    .into_iter()
                    .map(crate::audio::MusicContainer::from_nullable)
                    .collect()
            })
    }
    fn edit_music(&mut self, dark: bool, text: &str, rules: &mut Rules) {
        let music = if text.trim_matches(|c| c <= ' ').is_empty() {
            None
        } else {
            Self::parse_music(text)
        };
        if dark {
            rules.dark_music = music;
        } else {
            rules.ambient_music = music;
        }
        self.changed = true;
    }
    fn music_bounds(&self, row: Bounds) -> Bounds {
        Bounds::new(
            row.x + 220.0 * self.scale,
            row.y + 5.0 * self.scale,
            300.0 * self.scale,
            40.0 * self.scale,
        )
    }
    pub fn open_content_child(&mut self, rules: &mut Rules, logic: &crate::core::Logic) {
        self.open_content_child_parts(rules, &logic.world.items);
    }

    pub fn open_content_child_parts(&mut self, rules: &mut Rules, items: &[crate::type_::Item]) {
        match self.child_request.take() {
            Some(RulesChild::Loadout) => self.loadout.show(999999, &rules.loadout, items, |_| true),
            Some(RulesChild::BannedBlocks) => self.banned_blocks.show(),
            Some(RulesChild::BannedUnits) => self.banned_units.show(),
            Some(RulesChild::Weather) => {
                let before = rules.weather.len();
                self.weather.show(&mut rules.weather);
                self.changed |= before != rules.weather.len();
            }
            Some(RulesChild::AmbientLight) => self.color_picker.show(rules.ambient_light, true),
            None => {}
        }
    }
    pub fn hide_loadout(&mut self, rules: &mut Rules) {
        self.loadout.hide(&mut rules.loadout);
        self.changed = true;
    }
    pub fn input_content(
        &mut self,
        event: UiInput,
        rules: &mut Rules,
        logic: &mut crate::core::Logic,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) -> std::io::Result<RulesContentResponse> {
        self.input_content_parts(
            event,
            rules,
            &mut logic.world,
            &logic.units,
            &logic.weather.definitions,
            bundle,
            metrics,
        )
    }

    pub fn input_content_parts(
        &mut self,
        event: UiInput,
        rules: &mut Rules,
        world: &mut crate::core::World,
        units: &crate::entities::UnitWorld,
        weather: &[crate::type_::Weather],
        _bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) -> std::io::Result<RulesContentResponse> {
        let mut response = RulesContentResponse::default();
        if self.loadout.shown {
            match self.loadout.input(event, None) {
                Some(LoadoutAction::Reset) => {
                    rules.loadout.clear();
                    rules.loadout.push(crate::type_::ItemStack::new(
                        crate::content::Items::COPPER,
                        100,
                    ));
                    self.loadout.reseed(&rules.loadout, &world.items, |_| true);
                    self.changed = true;
                }
                Some(LoadoutAction::Command(command)) => response.actions.push(
                    UiAction::MenuCommand(crate::ui::menus::MenuCommand::Loadout(command)),
                ),
                Some(LoadoutAction::Hide) => self.hide_loadout(rules),
                Some(LoadoutAction::Updated) => self.changed = true,
                None => {}
            }
        } else if self.banned_blocks.shown {
            self.changed |= self.banned_blocks.input(
                event,
                BannedCatalogMut::Blocks(&world.blocks, &mut rules.banned_blocks),
                metrics,
                &mut response.actions,
            )?;
        } else if self.banned_units.shown {
            self.changed |= self.banned_units.input(
                event,
                BannedCatalogMut::Units(&units.unit_types, &mut rules.banned_units),
                metrics,
                &mut response.actions,
            )?;
        } else if self.weather.shown {
            self.changed |= self.weather.input(
                event,
                &mut rules.weather,
                weather,
                &mut world.rng,
                metrics,
                &mut response.actions,
            )?;
        } else if self.color_picker.shown {
            if let Some(color) = self.color_picker.input(event) {
                rules.ambient_light = color;
                self.changed = true;
            }
        }
        Ok(response)
    }
    pub fn draw_content(
        &mut self,
        list: &mut DrawList,
        rules: &Rules,
        logic: &crate::core::Logic,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        mobile: bool,
    ) {
        if self.weather.shown {
            self.weather.draw(
                list,
                &rules.weather,
                &logic.weather.definitions,
                bundle,
                styles,
                metrics,
                assets,
                mobile,
            );
        }
        if self.color_picker.shown {
            self.color_picker.draw(list, bundle, styles);
        }
        if self.loadout.shown {
            self.loadout.mobile = mobile;
            self.loadout.draw(list, &logic.world.items, bundle, styles, metrics, assets);
        }
        if self.banned_blocks.shown {
            self.banned_blocks.draw(
                list,
                BannedCatalog::Blocks(&logic.world.blocks, &rules.banned_blocks),
                bundle,
                styles,
                metrics,
                assets,
                mobile,
            );
        }
        if self.banned_units.shown {
            self.banned_units.draw(
                list,
                BannedCatalog::Units(&logic.units.unit_types, &rules.banned_units),
                bundle,
                styles,
                metrics,
                assets,
                mobile,
            );
        }
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        rules: &Rules,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        mobile: bool,
    ) {
        styles
            .get("defaultDialog")
            .drawable("stageBackground")
            .unwrap()
            .draw(
                list,
                Bounds::new(0.0, 0.0, self.width, self.height),
                self.scale,
                1.0,
            );
        list.color = crate::graphics::Pal::ACCENT;
        list.text(
            bundle.resolve("@mode.custom"),
            [self.width / 2.0, self.height - 30.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.rect(
            20.0 * self.scale,
            self.height - 54.0 * self.scale,
            self.width - 40.0 * self.scale,
            3.0 * self.scale,
        );
        let rows = self.row_bounds(bundle);
        self.layout_fields(&rows, rules);
        let style = TextFieldStyle::from_style(styles.get("defaultField"), assets, self.scale);
        let search = self.search_bounds();
        self.editors.draw(Hit::Search, list, &style, metrics, mobile, Some(bundle.resolve("@players.search")));
        list.color = WHITE;
        crate::ui::icon_draw::centered(
            list,
            icon_code("zoom").unwrap(),
            [search.x - 25.0 * self.scale, search.y + 20.0 * self.scale],
        );
        self.mobile = mobile;
        self.tooltips.targets.clear();
        let pane = self.pane();
        list.push_clip(pane.rect());
        for (row, mut bounds) in rows {
            match self.rule_info(&row, &mut bounds, bundle) {
                Some(RuleInfo::Tooltip(id, text)) => {
                    self.tooltips.add(pane, id, bounds, text, false);
                }
                Some(RuleInfo::Button(hit, button)) => {
                    let state = if self.pressed == Some(hit) {
                        "down"
                    } else if button.contains(self.pointer[0], self.pointer[1]) {
                        "over"
                    } else {
                        "up"
                    };
                    styles.get("defaulti").drawable(state).unwrap().draw(
                        list,
                        button,
                        self.scale,
                        1.0,
                    );
                    list.cursor_hit(button.rect(), Cursor::Hand);
                    list.color = WHITE;
                    crate::ui::icon_draw::centered_font(
                        list,
                        icon_code("infoSmall").unwrap(),
                        icon_font("infoSmall"),
                        [button.x + button.width / 2.0, button.y + button.height / 2.0],
                    );
                }
                None => {}
            }
            match row {
                Row::Planets => {
                    list.color = WHITE;
                    list.nine_patch("button", bounds.rect(), self.scale);
                    for (index, (id, name)) in self
                        .planets
                        .as_ref()
                        .unwrap()
                        .iter()
                        .map(|(id, name)| (*id, name.as_str()))
                        .chain(std::iter::once((
                            crate::content::Planets::SUN,
                            bundle.resolve("@rules.anyenv"),
                        )))
                        .enumerate()
                    {
                        let b = self.planet_button(bounds, index);
                        styles
                            .get("flatTogglet")
                            .drawable(if rules.planet == id { "checked" } else { "up" })
                            .unwrap()
                            .draw(list, b, self.scale, 1.0);
                        list.color = WHITE;
                        list.text(
                            name,
                            [b.x + b.width / 2.0, b.y + b.height / 2.0],
                            self.scale,
                            0.0,
                            align::CENTER,
                            FontKind::Default,
                        );
                    }
                }
                Row::Music(dark) => {
                    self.editors.draw(Hit::Music(dark), list, &style, metrics, mobile, None);
                    list.color = if rules.disable_music {
                        crate::arc::graphics::Color::GRAY
                    } else {
                        WHITE
                    };
                    list.text(
                        bundle.resolve(Self::music_label(dark)),
                        [bounds.x + 5.0 * self.scale, bounds.y + bounds.height / 2.0],
                        self.scale,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                }
                Row::Child(child) => {
                    let button = Bounds::new(
                        bounds.x,
                        bounds.y,
                        child.width() * self.scale,
                        50.0 * self.scale,
                    );
                    styles
                        .get("defaultt")
                        .drawable("up")
                        .unwrap()
                        .draw(list, button, self.scale, 1.0);
                    list.color = WHITE;
                    if child == RulesChild::AmbientLight {
                        list.nine_patch(
                            "pane",
                            Bounds::new(button.x, button.y, 50.0 * self.scale, 50.0 * self.scale)
                                .rect(),
                            self.scale,
                        );
                        list.sprite(
                            "alpha-bg",
                            button.x + 25.0 * self.scale,
                            button.y + 25.0 * self.scale,
                            42.0 * self.scale,
                            42.0 * self.scale,
                            0.0,
                        );
                        list.color = rules.ambient_light;
                        list.rect(
                            button.x + 4.0 * self.scale,
                            button.y + 4.0 * self.scale,
                            42.0 * self.scale,
                            42.0 * self.scale,
                        );
                        list.color = WHITE;
                    }
                    list.text(
                        bundle.resolve(child.label()),
                        [
                            button.x
                                + if child == RulesChild::AmbientLight {
                                    60.0 * self.scale
                                } else {
                                    button.width / 2.0
                                },
                            button.y + 25.0 * self.scale,
                        ],
                        self.scale,
                        0.0,
                        if child == RulesChild::AmbientLight {
                            align::LEFT
                        } else {
                            align::CENTER
                        },
                        FontKind::Default,
                    );
                }
                Row::Heading(category) => {
                    list.color = crate::graphics::Pal::ACCENT;
                    list.text(
                        bundle.get(&format!("rules.title.{category}")).unwrap(),
                        [bounds.x + 5.0 * self.scale, bounds.y + 45.0 * self.scale],
                        self.scale,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                    list.rect(
                        bounds.x + 5.0 * self.scale,
                        bounds.y + 20.0 * self.scale,
                        bounds.width - 100.0 * self.scale,
                        3.0 * self.scale,
                    );
                }
                Row::Field(index) => {
                    let field = &self.fields[index];
                    let enabled = (field.enabled)(rules, self.in_game);
                    list.color = if enabled {
                        WHITE
                    } else {
                        crate::arc::graphics::Color::GRAY
                    };
                    match (field.kind, (field.get)(rules)) {
                        (RuleKind::Check, RuleValue::Boolean(value)) => {
                            let state = if !enabled {
                                if value {
                                    "checkboxOnDisabled"
                                } else {
                                    "checkboxOffDisabled"
                                }
                            } else if bounds.contains(self.pointer[0], self.pointer[1]) {
                                if value {
                                    "checkboxOnOver"
                                } else {
                                    "checkboxOver"
                                }
                            } else if value {
                                "checkboxOn"
                            } else {
                                "checkboxOff"
                            };
                            styles.get("defaultCheck").drawable(state).unwrap().draw(
                                list,
                                Bounds::new(
                                    bounds.x + 5.0 * self.scale,
                                    bounds.y + 5.0 * self.scale,
                                    32.0 * self.scale,
                                    32.0 * self.scale,
                                ),
                                self.scale,
                                1.0,
                            );
                            list.color = if enabled {
                                WHITE
                            } else {
                                crate::arc::graphics::Color::GRAY
                            };
                            list.text(
                                bundle.resolve(field.label),
                                [bounds.x + 45.0 * self.scale, bounds.y + bounds.height / 2.0],
                                self.scale,
                                0.0,
                                align::LEFT,
                                FontKind::Default,
                            );
                        }
                        (RuleKind::Number { .. }, _) => {
                            list.text(
                                bundle.resolve(field.label),
                                [bounds.x + 5.0 * self.scale, bounds.y + bounds.height / 2.0],
                                self.scale,
                                0.0,
                                align::LEFT,
                                FontKind::Default,
                            );
                            self.editors.draw(Hit::Field(index), list, &style, metrics, mobile, None);
                        }
                        _ => unreachable!(),
                    }
                }
                Row::Team(team) => {
                    let button =
                        Bounds::new(bounds.x, bounds.y, 260.0 * self.scale, 55.0 * self.scale);
                    let open = self.team_shown[team as usize];
                    styles
                        .get("togglet")
                        .drawable(if open { "checked" } else { "up" })
                        .unwrap()
                        .draw(list, button, self.scale, 1.0);
                    let team = Team::get(team as i32);
                    list.color = WHITE;
                    list.text(
                        team.colored_name(team.localized(bundle)),
                        [button.x + 14.0 * self.scale, button.y + 27.5 * self.scale],
                        self.scale,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                    crate::ui::icon_draw::centered(
                        list,
                        icon_code(if open { "upOpen" } else { "downOpen" }).unwrap(),
                        [button.x + 235.0 * self.scale, button.y + 27.5 * self.scale],
                    );
                }
                Row::ChooseTeam(wave) => {
                    list.color = WHITE;
                    list.text(
                        bundle.resolve(if wave {
                            "@rules.enemyteam"
                        } else {
                            "@rules.playerteam"
                        }),
                        [bounds.x, bounds.y + 30.0 * self.scale],
                        self.scale,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                    for team in Team::base_teams() {
                        let button = Bounds::new(
                            bounds.x + 250.0 * self.scale + team.id as f32 * 62.0 * self.scale,
                            bounds.y,
                            60.0 * self.scale,
                            60.0 * self.scale,
                        );
                        styles
                            .get("squareTogglei")
                            .drawable(
                                if (if wave {
                                    rules.wave_team
                                } else {
                                    rules.default_team
                                }) == team.id
                                {
                                    "checked"
                                } else {
                                    "up"
                                },
                            )
                            .unwrap()
                            .draw(list, button, self.scale, 1.0);
                        list.color = team.color;
                        list.rect(
                            button.x + 11.0 * self.scale,
                            button.y + 11.0 * self.scale,
                            38.0 * self.scale,
                            38.0 * self.scale,
                        );
                    }
                }
            }
        }
        list.pop_clip();
        for (bounds, label) in [(self.back(), "@back"), (self.edit(), "@edit")] {
            styles
                .get("defaultt")
                .drawable("up")
                .unwrap()
                .draw(list, bounds, self.scale, 1.0);
            list.color = WHITE;
            list.text(
                bundle.resolve(label),
                [
                    bounds.x + bounds.width / 2.0,
                    bounds.y + bounds.height / 2.0,
                ],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        if self.edit_shown {
            list.color = rgba(0x000000e6);
            list.rect(0.0, 0.0, self.width, self.height);
            for (index, label) in ["@copy.clipboard", "@load.clipboard", "@settings.reset"]
                .into_iter()
                .enumerate()
            {
                let bounds = self.edit_option(index);
                styles
                    .get("cleart")
                    .drawable("up")
                    .unwrap()
                    .draw(list, bounds, self.scale, 1.0);
                list.color = if index == 1 && !self.clipboard_available {
                    crate::arc::graphics::Color::GRAY
                } else {
                    WHITE
                };
                list.text(
                    bundle.resolve(label),
                    [self.width / 2.0, bounds.y + bounds.height / 2.0],
                    self.scale,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            }
        }
        list.reset();
    }
}

impl CustomRulesDialog {
    fn source_fields(show_rule_edit_rule: bool) -> Vec<RuleField> {
        let mut fields = Vec::new();
        fields.push(RuleField::check(
            "waves",
            "@rules.waves",
            None,
            |rules| rules.waves,
            |rules, value| rules.waves = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "waves",
            "@rules.wavesending",
            None,
            |rules| rules.wave_sending,
            |rules, value| rules.wave_sending = value,
            |rules, _in_game| rules.waves,
        ));
        fields.push(RuleField::check(
            "waves",
            "@rules.wavetimer",
            None,
            |rules| rules.wave_timer,
            |rules, value| rules.wave_timer = value,
            |rules, _in_game| rules.waves,
        ));
        fields.push(RuleField::check(
            "waves",
            "@rules.waitForWaveToEnd",
            None,
            |rules| rules.wait_enemies,
            |rules, value| rules.wait_enemies = value,
            |rules, _in_game| rules.waves && rules.wave_timer,
        ));
        fields.push(RuleField::check(
            "waves",
            "@rules.randomwaveai",
            None,
            |rules| rules.random_wave_ai,
            |rules, value| rules.random_wave_ai = value,
            |rules, _in_game| rules.waves,
        ));
        fields.push(RuleField::check(
            "waves",
            "@rules.wavespawnatcores",
            None,
            |rules| rules.waves_spawn_at_cores,
            |rules, value| rules.waves_spawn_at_cores = value,
            |rules, _in_game| rules.waves,
        ));
        fields.push(RuleField::check(
            "waves",
            "@rules.airUseSpawns",
            None,
            |rules| rules.air_use_spawns,
            |rules, value| rules.air_use_spawns = value,
            |rules, _in_game| rules.waves,
        ));
        fields.push(RuleField::integer(
            "waves",
            "@rules.wavelimit",
            None,
            0,
            2147483647,
            |rules| rules.win_wave,
            |rules, value| rules.win_wave = value,
            |rules, _in_game| rules.waves,
        ));
        fields.push(RuleField::number(
            "waves",
            "@rules.wavespacing",
            None,
            false,
            1.0,
            f32::MAX,
            |rules| (rules.wave_spacing / 60.0) as f32,
            |rules, value| rules.wave_spacing = value * 60.0,
            |rules, _in_game| rules.waves && rules.wave_timer,
        ));
        fields.push(RuleField::number(
            "waves",
            "@rules.initialwavespacing",
            None,
            false,
            0.0,
            f32::MAX,
            |rules| (rules.initial_wave_spacing / 60.0) as f32,
            |rules, value| rules.initial_wave_spacing = value * 60.0,
            |rules, _in_game| rules.waves && rules.wave_timer,
        ));
        fields.push(RuleField::number(
            "waves",
            "@rules.dropzoneradius",
            None,
            false,
            0.0,
            f32::MAX,
            |rules| (rules.drop_zone_radius / 8.0) as f32,
            |rules, value| rules.drop_zone_radius = value * 8.0,
            |rules, _in_game| rules.waves,
        ));
        fields.push(RuleField::check(
            "resourcesbuilding",
            "@rules.alloweditworldprocessors",
            None,
            |rules| rules.allow_edit_world_processors,
            |rules, value| rules.allow_edit_world_processors = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "resourcesbuilding",
            "@rules.infiniteresources",
            None,
            |rules| rules.infinite_resources,
            |rules, value| rules.infinite_resources = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "resourcesbuilding",
            "@rules.corebuildandconfig",
            None,
            |rules| rules.core_build_and_config,
            |rules, value| rules.core_build_and_config = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "resourcesbuilding",
            "@rules.onlydepositcore",
            None,
            |rules| rules.only_deposit_core,
            |rules, value| rules.only_deposit_core = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "resourcesbuilding",
            "@rules.coreunloaders",
            None,
            |rules| rules.allow_core_unloaders,
            |rules, value| rules.allow_core_unloaders = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "resourcesbuilding",
            "@rules.derelictrepair",
            None,
            |rules| rules.derelict_repair,
            |rules, value| rules.derelict_repair = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "resourcesbuilding",
            "@rules.reactorexplosions",
            None,
            |rules| rules.reactor_explosions,
            |rules, value| rules.reactor_explosions = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "resourcesbuilding",
            "@rules.schematic",
            None,
            |rules| rules.schematics_allowed,
            |rules, value| rules.schematics_allowed = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "resourcesbuilding",
            "@rules.coreincinerates",
            None,
            |rules| rules.core_incinerates,
            |rules, value| rules.core_incinerates = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "resourcesbuilding",
            "@rules.cleanupdeadteams",
            None,
            |rules| rules.cleanup_dead_teams,
            |rules, value| rules.cleanup_dead_teams = value,
            |rules, _in_game| rules.pvp,
        ));
        fields.push(RuleField::check(
            "resourcesbuilding",
            "@rules.disableworldprocessors",
            None,
            |rules| rules.disable_world_processors,
            |rules, value| rules.disable_world_processors = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::number(
            "resourcesbuilding",
            "@rules.buildcostmultiplier",
            None,
            false,
            0.0,
            f32::MAX,
            |rules| (rules.build_cost_multiplier) as f32,
            |rules, value| rules.build_cost_multiplier = value,
            |rules, _in_game| !rules.infinite_resources,
        ));
        fields.push(RuleField::number(
            "resourcesbuilding",
            "@rules.buildspeedmultiplier",
            None,
            false,
            0.001,
            50.0,
            |rules| (rules.build_speed_multiplier) as f32,
            |rules, value| rules.build_speed_multiplier = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::number(
            "resourcesbuilding",
            "@rules.deconstructrefundmultiplier",
            None,
            false,
            0.0,
            1.0,
            |rules| (rules.deconstruct_refund_multiplier) as f32,
            |rules, value| rules.deconstruct_refund_multiplier = value,
            |rules, _in_game| !rules.infinite_resources,
        ));
        fields.push(RuleField::number(
            "resourcesbuilding",
            "@rules.blockhealthmultiplier",
            None,
            false,
            0.0,
            f32::MAX,
            |rules| (rules.block_health_multiplier) as f32,
            |rules, value| rules.block_health_multiplier = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::number(
            "resourcesbuilding",
            "@rules.blockdamagemultiplier",
            None,
            false,
            0.0,
            f32::MAX,
            |rules| (rules.block_damage_multiplier) as f32,
            |rules, value| rules.block_damage_multiplier = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "resourcesbuilding",
            "@rules.hidebannedblocks",
            None,
            |rules| rules.hide_banned_blocks,
            |rules, value| rules.hide_banned_blocks = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "resourcesbuilding",
            "@bannedblocks.whitelist",
            None,
            |rules| rules.block_whitelist,
            |rules, value| rules.block_whitelist = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "unit",
            "@rules.unitcapvariable",
            None,
            |rules| rules.unit_cap_variable,
            |rules, value| rules.unit_cap_variable = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "unit",
            "@rules.unitpayloadsexplode",
            None,
            |rules| rules.unit_payloads_explode,
            |rules, value| rules.unit_payloads_explode = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::integer(
            "unit",
            "@rules.unitcap",
            None,
            -999,
            999,
            |rules| rules.unit_cap,
            |rules, value| rules.unit_cap = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::number(
            "unit",
            "@rules.unitfactoryactivation",
            None,
            false,
            0.0,
            f32::MAX,
            |rules| (rules.unit_factory_activation_delay / 60.0) as f32,
            |rules, value| rules.unit_factory_activation_delay = value * 60.0,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::number(
            "unit",
            "@rules.unitdamagemultiplier",
            None,
            false,
            0.0,
            f32::MAX,
            |rules| (rules.unit_damage_multiplier) as f32,
            |rules, value| rules.unit_damage_multiplier = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::number(
            "unit",
            "@rules.unitcrashdamagemultiplier",
            None,
            false,
            0.0,
            f32::MAX,
            |rules| (rules.unit_crash_damage_multiplier) as f32,
            |rules, value| rules.unit_crash_damage_multiplier = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::number(
            "unit",
            "@rules.unitminespeedmultiplier",
            None,
            false,
            0.0,
            f32::MAX,
            |rules| (rules.unit_mine_speed_multiplier) as f32,
            |rules, value| rules.unit_mine_speed_multiplier = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::number(
            "unit",
            "@rules.unitbuildspeedmultiplier",
            None,
            false,
            0.0,
            50.0,
            |rules| (rules.unit_build_speed_multiplier) as f32,
            |rules, value| rules.unit_build_speed_multiplier = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::number(
            "unit",
            "@rules.unitcostmultiplier",
            None,
            false,
            0.0,
            f32::MAX,
            |rules| (rules.unit_cost_multiplier) as f32,
            |rules, value| rules.unit_cost_multiplier = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "unit",
            "@rules.logicunitcontrol",
            None,
            |rules| rules.logic_unit_control,
            |rules, value| rules.logic_unit_control = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "unit",
            "@rules.logicunitbuild",
            None,
            |rules| rules.logic_unit_build,
            |rules, value| rules.logic_unit_build = value,
            |rules, _in_game| rules.logic_unit_control,
        ));
        fields.push(RuleField::check(
            "unit",
            "@rules.logicunitdeconstruct",
            None,
            |rules| rules.logic_unit_deconstruct,
            |rules, value| rules.logic_unit_deconstruct = value,
            |rules, _in_game| rules.logic_unit_control,
        ));
        fields.push(RuleField::check(
            "unit",
            "@bannedunits.whitelist",
            None,
            |rules| rules.unit_whitelist,
            |rules, value| rules.unit_whitelist = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "enemy",
            "@rules.attack",
            None,
            |rules| rules.attack_mode,
            |rules, value| rules.attack_mode = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "enemy",
            "@rules.corecapture",
            None,
            |rules| rules.core_capture,
            |rules, value| rules.core_capture = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "enemy",
            "@rules.placerangecheck",
            None,
            |rules| rules.place_range_check,
            |rules, value| rules.place_range_check = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "enemy",
            "@rules.polygoncoreprotection",
            None,
            |rules| rules.polygon_core_protection,
            |rules, value| rules.polygon_core_protection = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::number(
            "enemy",
            "@rules.enemycorebuildradius",
            None,
            false,
            0.0,
            f32::MAX,
            |rules| ((rules.enemy_core_build_radius / 8.0).min(200.0)) as f32,
            |rules, value| rules.enemy_core_build_radius = value * 8.0,
            |rules, _in_game| !rules.polygon_core_protection,
        ));
        fields.push(RuleField::check(
            "environment",
            "@rules.pauseDisabled",
            None,
            |rules| rules.pause_disabled,
            |rules, value| rules.pause_disabled = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "environment",
            "@rules.explosions",
            None,
            |rules| rules.damage_explosions,
            |rules, value| rules.damage_explosions = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "environment",
            "@rules.fire",
            None,
            |rules| rules.fire,
            |rules, value| rules.fire = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "environment",
            "@rules.fog",
            None,
            |rules| rules.fog,
            |rules, value| rules.fog = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "environment",
            "@rules.lighting",
            None,
            |rules| rules.lighting,
            |rules, value| rules.lighting = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "environment",
            "@rules.limitarea",
            None,
            |rules| rules.limit_map_area,
            |rules, value| rules.limit_map_area = value,
            |_rules, in_game| !in_game,
        ));
        fields.push(RuleField::integer(
            "environment",
            "x",
            None,
            0,
            10000,
            |rules| rules.limit_x,
            |rules, value| rules.limit_x = value,
            |rules, in_game| rules.limit_map_area && !in_game,
        ));
        fields.push(RuleField::integer(
            "environment",
            "y",
            None,
            0,
            10000,
            |rules| rules.limit_y,
            |rules, value| rules.limit_y = value,
            |rules, in_game| rules.limit_map_area && !in_game,
        ));
        fields.push(RuleField::integer(
            "environment",
            "w",
            None,
            0,
            10000,
            |rules| rules.limit_width,
            |rules, value| rules.limit_width = value,
            |rules, in_game| rules.limit_map_area && !in_game,
        ));
        fields.push(RuleField::integer(
            "environment",
            "h",
            None,
            0,
            10000,
            |rules| rules.limit_height,
            |rules, value| rules.limit_height = value,
            |rules, in_game| rules.limit_map_area && !in_game,
        ));
        fields.push(RuleField::number(
            "environment",
            "@rules.solarmultiplier",
            None,
            false,
            0.0,
            f32::MAX,
            |rules| (rules.solar_multiplier) as f32,
            |rules, value| rules.solar_multiplier = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "light",
            "@rules.lighting.unitlight",
            None,
            |rules| rules.unit_light,
            |rules, value| rules.unit_light = value,
            |_rules, _in_game| true,
        ));
        fields.push(RuleField::check(
            "music",
            "@rules.alwaysplaymusic",
            None,
            |rules| rules.always_play_music,
            |rules, value| rules.always_play_music = value,
            |rules, _in_game| !rules.disable_music,
        ));
        fields.push(RuleField::check(
            "music",
            "@rules.nomusic",
            None,
            |rules| rules.disable_music,
            |rules, value| rules.disable_music = value,
            |_rules, _in_game| true,
        ));
        if show_rule_edit_rule {
            fields.push(RuleField::check(
                "teams",
                "@rules.allowedit",
                None,
                |rules| rules.allow_edit_rules,
                |rules, value| rules.allow_edit_rules = value,
                |_rules, _in_game| true,
            ));
        }
        for team in 0..6u8 {
            fields.push(RuleField::number(
                "teams",
                "@rules.blockhealthmultiplier",
                Some(team),
                false,
                0.0,
                f32::MAX,
                move |rules| (rules.teams.get(team).block_health_multiplier) as f32,
                move |rules, value| rules.teams.get_mut(team).block_health_multiplier = value,
                move |_rules, _in_game| true,
            ));
            fields.push(RuleField::number(
                "teams",
                "@rules.blockdamagemultiplier",
                Some(team),
                false,
                0.0,
                f32::MAX,
                move |rules| (rules.teams.get(team).block_damage_multiplier) as f32,
                move |rules, value| rules.teams.get_mut(team).block_damage_multiplier = value,
                move |_rules, _in_game| true,
            ));
            fields.push(RuleField::check(
                "teams",
                "@rules.rtsai",
                Some(team),
                move |rules| rules.teams.get(team).rts_ai,
                move |rules, value| rules.teams.get_mut(team).rts_ai = value,
                move |rules, _in_game| team != rules.default_team,
            ));
            fields.push(RuleField::integer(
                "teams",
                "@rules.rtsminsquadsize",
                Some(team),
                0,
                100,
                move |rules| rules.teams.get(team).rts_min_squad,
                move |rules, value| rules.teams.get_mut(team).rts_min_squad = value,
                move |rules, _in_game| rules.teams.get(team).rts_ai,
            ));
            fields.push(RuleField::integer(
                "teams",
                "@rules.rtsmaxsquadsize",
                Some(team),
                1,
                1000,
                move |rules| rules.teams.get(team).rts_max_squad,
                move |rules, value| rules.teams.get_mut(team).rts_max_squad = value,
                move |rules, _in_game| rules.teams.get(team).rts_ai,
            ));
            fields.push(RuleField::number(
                "teams",
                "@rules.rtsminattackweight",
                Some(team),
                false,
                0.0,
                f32::MAX,
                move |rules| (rules.teams.get(team).rts_min_weight) as f32,
                move |rules, value| rules.teams.get_mut(team).rts_min_weight = value,
                move |rules, _in_game| rules.teams.get(team).rts_ai,
            ));
            fields.push(RuleField::check(
                "teams",
                "@rules.buildai",
                Some(team),
                move |rules| rules.teams.get(team).build_ai,
                move |rules, value| rules.teams.get_mut(team).build_ai = value,
                move |rules, _in_game| {
                    team != rules.default_team
                        && rules.env
                            != (crate::world::meta::env::SCORCHING
                                | crate::world::meta::env::TERRESTRIAL)
                        && !rules.pvp
                },
            ));
            fields.push(RuleField::number(
                "teams",
                "@rules.buildaitier",
                Some(team),
                false,
                0.0,
                1.0,
                move |rules| (rules.teams.get(team).build_ai_tier) as f32,
                move |rules, value| rules.teams.get_mut(team).build_ai_tier = value,
                move |rules, _in_game| {
                    rules.teams.get(team).build_ai
                        && rules.env
                            != (crate::world::meta::env::SCORCHING
                                | crate::world::meta::env::TERRESTRIAL)
                        && !rules.pvp
                },
            ));
            fields.push(RuleField::check(
                "teams",
                "@rules.protectcores",
                Some(team),
                move |rules| rules.teams.get(team).protect_cores,
                move |rules, value| rules.teams.get_mut(team).protect_cores = value,
                move |_rules, _in_game| true,
            ));
            fields.push(RuleField::number(
                "teams",
                "@rules.extracorebuildradius",
                Some(team),
                false,
                0.0,
                f32::MAX,
                move |rules| {
                    ((rules.teams.get(team).extra_core_build_radius / 8.0).min(200.0)) as f32
                },
                move |rules, value| rules.teams.get_mut(team).extra_core_build_radius = value * 8.0,
                move |rules, _in_game| {
                    !rules.polygon_core_protection && rules.teams.get(team).protect_cores
                },
            ));
            fields.push(RuleField::check(
                "teams",
                "@rules.checkplacement",
                Some(team),
                move |rules| rules.teams.get(team).check_placement,
                move |rules, value| rules.teams.get_mut(team).check_placement = value,
                move |_rules, _in_game| true,
            ));
            fields.push(RuleField::check(
                "teams",
                "@rules.infiniteresources",
                Some(team),
                move |rules| rules.teams.get(team).infinite_resources,
                move |rules, value| rules.teams.get_mut(team).infinite_resources = value,
                move |_rules, _in_game| true,
            ));
            fields.push(RuleField::check(
                "teams",
                "@rules.fillitems",
                Some(team),
                move |rules| rules.teams.get(team).fill_items,
                move |rules, value| rules.teams.get_mut(team).fill_items = value,
                move |_rules, _in_game| true,
            ));
            fields.push(RuleField::number(
                "teams",
                "@rules.buildspeedmultiplier",
                Some(team),
                false,
                0.001,
                50.0,
                move |rules| (rules.teams.get(team).build_speed_multiplier) as f32,
                move |rules, value| rules.teams.get_mut(team).build_speed_multiplier = value,
                move |_rules, _in_game| true,
            ));
            fields.push(RuleField::number(
                "teams",
                "@rules.unitfactoryactivation",
                Some(team),
                false,
                0.0,
                f32::MAX,
                move |rules| (rules.teams.get(team).unit_factory_activation_delay / 60.0) as f32,
                move |rules, value| {
                    rules.teams.get_mut(team).unit_factory_activation_delay = value * 60.0
                },
                move |_rules, _in_game| true,
            ));
            fields.push(RuleField::number(
                "teams",
                "@rules.unitdamagemultiplier",
                Some(team),
                false,
                0.0,
                f32::MAX,
                move |rules| (rules.teams.get(team).unit_damage_multiplier) as f32,
                move |rules, value| rules.teams.get_mut(team).unit_damage_multiplier = value,
                move |_rules, _in_game| true,
            ));
            fields.push(RuleField::number(
                "teams",
                "@rules.unitcrashdamagemultiplier",
                Some(team),
                false,
                0.0,
                f32::MAX,
                move |rules| (rules.teams.get(team).unit_crash_damage_multiplier) as f32,
                move |rules, value| rules.teams.get_mut(team).unit_crash_damage_multiplier = value,
                move |_rules, _in_game| true,
            ));
            fields.push(RuleField::number(
                "teams",
                "@rules.unitminespeedmultiplier",
                Some(team),
                false,
                0.0,
                f32::MAX,
                move |rules| (rules.teams.get(team).unit_mine_speed_multiplier) as f32,
                move |rules, value| rules.teams.get_mut(team).unit_mine_speed_multiplier = value,
                move |_rules, _in_game| true,
            ));
            fields.push(RuleField::number(
                "teams",
                "@rules.unitbuildspeedmultiplier",
                Some(team),
                false,
                0.001,
                50.0,
                move |rules| (rules.teams.get(team).unit_build_speed_multiplier) as f32,
                move |rules, value| rules.teams.get_mut(team).unit_build_speed_multiplier = value,
                move |_rules, _in_game| true,
            ));
            fields.push(RuleField::number(
                "teams",
                "@rules.unitcostmultiplier",
                Some(team),
                false,
                0.0,
                f32::MAX,
                move |rules| (rules.teams.get(team).unit_cost_multiplier) as f32,
                move |rules, value| rules.teams.get_mut(team).unit_cost_multiplier = value,
                move |_rules, _in_game| true,
            ));
            fields.push(RuleField::number(
                "teams",
                "@rules.unithealthmultiplier",
                Some(team),
                false,
                0.0,
                f32::MAX,
                move |rules| (rules.teams.get(team).unit_health_multiplier) as f32,
                move |rules, value| rules.teams.get_mut(team).unit_health_multiplier = value,
                move |_rules, _in_game| true,
            ));
        }
        fields
    }
}
