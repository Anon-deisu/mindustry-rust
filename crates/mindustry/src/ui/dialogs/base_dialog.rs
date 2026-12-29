// Source: core/src/mindustry/ui/dialogs/BaseDialog.java
use super::network_widgets::DialogFrame;
use crate::{
    graphics::{Pal, draw::{DrawList, align}},
    ui::{
        Bundle, Styles, Ui,
        element::{Bounds, TextMetrics, WHITE, ellipsis},
        fonts::icon_code,
        fragments::menu_fragment::draw_button_label,
        menu_builder::MenuAssetSource,
    },
};

impl Ui {
    /// Arc Scene.act re-hit-tests the stationary mouse when a dialog opens
    /// or closes. Only move the exposed actor's hit point: replaying mouse
    /// motion here would also drag its scroll pane, slider or text selection.
    pub fn sync_entry_pointer(&mut self, point: [f32; 2]) {
        if !self.tooltips.mouse_over_scene() || self.loading.captures_input() || self.error_message.shown() {
            return;
        }
        if self.settings.confirming_scale() {
            self.settings.resume_pointer(point);
        } else if self.file_chooser.is_some() || self.menus.visible() {
            return;
        } else if self.controls.shown {
            self.controls.frame.pointer = point;
        } else if self.game_data.shown {
            self.game_data.frame.pointer = point;
        } else if self.language.shown {
            self.language.frame.pointer = point;
        } else if self.discord.shown {
            self.discord.pointer = point;
        } else if self.player_palette.shown || self.content_info.shown {
            return;
        } else if self.host.shown {
            self.host.frame.pointer = point;
        } else if self.join.shown {
            self.join.frame.pointer = point;
        } else if self.settings_active() {
            self.settings.resume_pointer(point);
        } else if self.mod_content.shown {
            self.mod_content.resume_pointer(point);
        } else if self.database.shown {
            self.database.resume_pointer(point);
        } else if self.about.shown {
            self.about.pointer = point;
        } else if self.pause_active() {
            self.paused_dialog.pointer = point;
        } else if self.menu.visible && !self.has_dialog() {
            self.menu.pointer = point;
        }
    }
}

/// BaseDialog with its optional title table and a single addCloseButton(210).
/// The inner bounds exclude the window drawable's content padding.
#[derive(Default)]
pub(crate) struct BaseDialogLayout {
    pub cont: Bounds,
    pub close: Bounds,
    title: Bounds,
    scale: f32,
}

impl BaseDialogLayout {
    pub fn new(inner: Bounds, title_height: Option<f32>, scale: f32) -> Self {
        let header = title_height.map_or(0.0, |line| line + 11.0 * scale);
        let top = inner.y + inner.height;
        let line = title_height.unwrap_or(0.0);
        Self {
            title: Bounds::new(inner.x, top - line, inner.width, line),
            // Arc Dialog.defaults().pad(3) around cont and buttons;
            // buttons.defaults().pad(3) around its 210x64 child.
            cont: Bounds::new(
                inner.x + 3.0 * scale,
                inner.y + 79.0 * scale,
                inner.width - 6.0 * scale,
                inner.height - header - 82.0 * scale,
            ),
            close: Bounds::new(
                inner.x + (inner.width - 210.0 * scale) / 2.0,
                inner.y + 6.0 * scale,
                210.0 * scale,
                64.0 * scale,
            ),
            scale,
        }
    }

    pub fn draw_title(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        title: &str,
        metrics: &impl TextMetrics,
    ) {
        let t = self.title;
        let s = self.scale;
        let style = styles.get("defaultDialog");
        let font = style.font("titleFont").unwrap();
        list.color = style.color("titleFontColor").unwrap();
        list.text(
            ellipsis(title, t.width, font, metrics, s),
            [t.x + t.width / 2.0, t.y + t.height / 2.0],
            s,
            0.0,
            align::CENTER,
            font,
        );
        list.color = Pal::ACCENT;
        list.rect(t.x + 4.0 * s, t.y - 7.0 * s, t.width - 8.0 * s, 3.0 * s);
    }
}

/// Table.button(text, image, listener) reverses the label/image cells,
/// leaving the label to grow and wrap in the remaining width.
pub(crate) fn draw_dialog_button(
    frame: &DialogFrame,
    list: &mut DrawList,
    styles: &Styles,
    bundle: &Bundle,
    metrics: &impl TextMetrics,
    atlas: &impl MenuAssetSource,
    id: usize,
    button: Bounds,
    label: &str,
    icon: Option<&str>,
) {
    list.cursor_hit(button.rect(), crate::ui::fonts::Cursor::Hand);
    let over = button.contains(frame.pointer[0], frame.pointer[1]);
    let state = if over && frame.pressed == Some(id) {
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
        .draw(list, button, frame.scale, 1.0);
    list.color = WHITE;
    draw_button_label(
        list,
        button,
        icon.and_then(icon_code),
        bundle.resolve(label),
        false,
        true,
        frame.scale,
        metrics,
        atlas,
    );
}

/// UI.loadSync installs sequence(alpha(0), fadeIn(.1)) and fadeOut(.1).
/// A dialog releases keyboard focus on hide, before it leaves the scene.
#[derive(Default)]
pub(crate) enum DialogFade {
    #[default]
    Hidden,
    Queued,
    Showing(f32),
    Shown,
    Hiding { from: f32, elapsed: f32 },
}

impl DialogFade {
    pub fn visible(&self) -> bool {
        !matches!(self, Self::Hidden)
    }

    pub fn active(&self) -> bool {
        matches!(self, Self::Queued | Self::Showing(_) | Self::Shown)
    }

    pub fn hide(&mut self) {
        *self = Self::Hiding { from: self.alpha(), elapsed: 0.0 };
    }

    pub fn act(&mut self, delta: f32) {
        match self {
            Self::Queued => *self = Self::Showing(0.0),
            Self::Showing(elapsed) => {
                *elapsed += delta;
                if *elapsed >= 0.1 {
                    *self = Self::Shown;
                }
            }
            Self::Hiding { elapsed, .. } => {
                *elapsed += delta;
                if *elapsed >= 0.1 {
                    *self = Self::Hidden;
                }
            }
            _ => {}
        }
    }

    fn alpha(&self) -> f32 {
        match *self {
            Self::Hidden | Self::Queued => 0.0,
            Self::Showing(elapsed) => elapsed / 0.1,
            Self::Shown => 1.0,
            Self::Hiding { from, elapsed } => from * (1.0 - elapsed / 0.1),
        }
    }

    pub fn apply(&self, list: &mut DrawList, start: usize) {
        let alpha = self.alpha();
        for command in &mut list.commands[start..] {
            command.color.a *= alpha;
        }
    }
}

/// Native dialogs are separate state machines, not a shared scene graph.
/// Each entry tracks one BaseDialog or the depth of one nested dialog stack.
/// Arc's ordinary Dialog, text inputs and confirmation boxes have no uiBack.
#[derive(Default)]
pub struct BaseDialogSounds {
    levels: Vec<usize>,
}

impl BaseDialogSounds {
    pub fn closed(&mut self, ui: &Ui) -> bool {
        let editor = &ui.editor;
        let planet = &ui.planet_dialog;
        let visible = [
            ui.menus.be_dialog_shown(),
            ui.about.shown,
            ui.about.credits_shown,
            ui.admins.shown,
            ui.bans.shown,
            ui.building_color.shown,
            ui.campaign_complete.shown,
            ui.canvas.shown,
            ui.content_info.shown,
            ui.custom.play.shown,
            ui.custom.play.help_shown(),
            ui.database.shown,
            ui.difficulty_guide.shown,
            ui.editor_maps.map_info_shown(),
            ui.effects.shown,
            ui.file_chooser.is_some(),
            ui.full_text.shown,
            ui.host.shown,
            ui.join.shown,
            ui.join.address_dialog_shown(),
            ui.language.shown,
            ui.load_dialog.shown,
            ui.logic_dialog.shown,
            ui.mod_content.shown,
            ui.mods.shown,
            ui.mods.child_dialog_shown(),
            ui.paused_dialog.shown,
            ui.research_dialog.shown,
            ui.research_dialog.select_tree,
            ui.restart.shown,
            ui.save_dialog.shown,
            ui.schematics.tags.shown(),
            ui.settings.shown,
            ui.traces.shown,
            ui.wave_info.shown,
            ui.wave_info.child_dialog_shown(),
            planet.shown,
            planet.campaign_choice,
            planet.campaign_rules.shown,
            planet.select_dialog.shown,
            planet.loadouts.shown,
            planet.loadouts.loadout.shown,
            planet.stats_sector.is_some(),
            editor.assets.shown,
            editor.color_picker.shown,
            editor.generate.shown,
            editor.info.shown,
            editor.info_generate.shown,
            editor.locales.shown,
            editor.map_load.shown,
            editor.objectives.shown,
            editor.objectives.child_dialog_shown(),
            editor.objectives.fields.shown,
            editor.processors.shown,
            editor.resize_dialog.shown,
            editor.sector_generate.shown,
        ];
        let map_lists = [&ui.custom.list, &ui.editor_maps.list]
            .into_iter()
            .flat_map(|list| [list.shown, list.filters.shown, list.filters.planets_shown]);
        let rules = [&ui.game_rules, &ui.custom.play.custom_rules, &editor.info_rules]
            .into_iter()
            .flat_map(|dialog| {
                [
                    dialog.shown,
                    dialog.edit_dialog_shown(),
                    dialog.banned_blocks.shown,
                    dialog.banned_units.shown,
                    dialog.color_picker.shown,
                    dialog.loadout.shown,
                    dialog.weather.shown,
                ]
            });
        let stacks = [
            ui.game_data.dialog_depth(),
            ui.logic_dialog.child_dialog_depth(),
            ui.mod_browser.dialog_depth(),
            ui.schematics.dialog_depth(),
            editor.locales.child_dialog_depth(),
        ];
        let levels = visible
            .into_iter()
            .chain(map_lists)
            .chain(rules)
            .map(usize::from)
            .chain(stacks);
        let mut hidden = false;
        for (index, level) in levels.enumerate() {
            if let Some(previous) = self.levels.get_mut(index) {
                hidden |= *previous > level;
                *previous = level;
            } else {
                self.levels.push(level);
            }
        }
        hidden
    }
}
