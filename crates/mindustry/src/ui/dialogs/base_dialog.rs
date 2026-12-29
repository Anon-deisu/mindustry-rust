// Source: core/src/mindustry/ui/dialogs/BaseDialog.java
use crate::ui::Ui;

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
            ui.about.shown,
            ui.about.credits_shown,
            ui.admins.shown,
            ui.bans.shown,
            ui.building_color.shown,
            ui.campaign_complete.shown,
            ui.canvas.shown,
            ui.content_info.shown,
            ui.custom.play.shown,
            ui.database.shown,
            ui.difficulty_guide.shown,
            ui.editor_maps.map_info_shown(),
            ui.effects.shown,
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
