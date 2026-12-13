// Source: core/src/mindustry/ui/dialogs/BaseDialog.java (hidden listener).
//! Visibility at scene mutation boundaries, independent of whether input emitted an action.

use super::Ui;

#[derive(Default)]
pub(super) struct BaseDialogState {
    shown: Vec<bool>,
}

impl BaseDialogState {
    fn sync(&mut self, shown: Vec<bool>) -> usize {
        let hidden = self.shown.iter().zip(&shown)
            .filter(|(before, after)| **before && !**after).count();
        self.shown = shown;
        hidden
    }
}

impl Ui {
    /// Consume each observed BaseDialog hide once. The host restores modal pause
    /// before playing one uiBack per returned instance, matching BaseDialog.hidden.
    pub fn take_base_dialog_hides(&mut self) -> usize {
        // KeybindDialog, DiscordDialog, PaletteDialog and the editor itself extend
        // plain Dialog. Loading, toasts, scene menus and collapsible rows are not
        // BaseDialogs. Do not infer their lifecycle from the presence of a button.
        let mut shown = vec![
            self.load_dialog.shown,
            self.save_dialog.shown,
            self.content_info.shown,
            self.database.shown,
            self.about.shown,
            self.about.shown && self.about.credits_shown,
            self.custom.list.shown,
            self.custom.list.filters.shown,
            self.custom.list.filters.planets_shown,
            self.custom.play.shown,
            self.custom.play.help_shown,
            self.editor_maps.list.shown,
            self.editor_maps.list.filters.shown,
            self.editor_maps.list.filters.planets_shown,
            self.editor.menu_shown,
            self.editor.generate.shown,
            self.editor.info_generate.shown,
            self.editor.sector_generate.shown,
            self.editor.map_load.shown,
            self.editor.map_load.import_shown,
            self.editor.map_load.export_shown,
            self.editor.locales.shown,
            self.editor.assets.shown,
            self.editor.objectives.shown,
            self.editor.objectives.fields.shown,
            self.editor.resize_dialog.shown,
            self.editor.processors.shown,
            self.editor.info.shown,
            self.wave_info.shown,
            self.effects.shown,
            self.planet_dialog.shown,
            self.planet_dialog.sectors_shown,
            self.planet_dialog.campaign_choice,
            self.planet_dialog.stats_sector.is_some(),
            self.planet_dialog.campaign_rules.shown,
            self.planet_dialog.select_dialog.shown,
            self.planet_dialog.loadouts.shown,
            self.planet_dialog.loadouts.loadout.shown,
            self.research_dialog.shown,
            self.join.shown,
            self.host.shown,
            self.admins.shown,
            self.bans.shown,
            self.traces.shown,
            self.mod_content.shown,
            self.canvas.shown,
            self.restart.shown,
            self.campaign_complete.shown,
            self.full_text.shown,
            self.difficulty_guide.shown,
            self.building_color.shown,
            self.message_config.shown,
            self.paused_dialog.shown,
            self.settings.shown,
            self.language.shown,
        ];
        shown.extend(self.game_data.base_dialog_visibility());
        shown.extend(self.mod_browser.base_dialog_visibility());
        shown.extend(self.mods.base_dialog_visibility());
        shown.extend(self.logic_dialog.base_dialog_visibility());
        shown.extend(self.schematics.base_dialog_visibility());
        shown.extend(self.schematics.tags.base_dialog_visibility());
        for rules in [&self.game_rules, &self.custom.play.custom_rules, &self.editor.info_rules] {
            shown.extend(rules.base_dialog_visibility());
            shown.extend([rules.loadout.shown, rules.banned_blocks.shown,
                rules.banned_units.shown, rules.color_picker.shown]);
            shown.extend(rules.weather.base_dialog_visibility());
        }
        // UI.showConfirm creates a separate BaseDialog above its owner.
        // MenuBuilder can replace dialogs between syncs, so Menus counts actual hides.
        let menu_hides = self.menus.take_base_dialog_hides();
        if self.menu.platform.mobile {
            return self.base_dialogs.sync(shown);
        }
        shown.extend([
            self.paused_dialog.shown && self.paused_dialog.confirming(),
            self.game_data.shown && self.game_data.confirming(),
            self.load_dialog.shown && self.load_dialog.confirming(),
            self.save_dialog.shown && self.save_dialog.confirming(),
        ]);
        self.base_dialogs.sync(shown) + menu_hides
    }
}
