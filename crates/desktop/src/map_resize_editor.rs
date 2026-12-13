// Source: core/src/mindustry/editor/MapEditorDialog.java (resizeDialog listener)
use mindustry::{core::runtime_context::UnitFrameContext,
    editor::map_resize_dialog::{MapResizeCommand, MapResizeValues}};
use std::io;

impl super::Application {
    pub(super) fn show_map_resize(&mut self) {
        let renderer = &self.native.as_ref().unwrap().renderer;
        self.ui.editor.resize_dialog.show(self.logic.world.width(), self.logic.world.height(),
            self.input.pointer, renderer.font_metrics());
        self.ui.editor.resize_dialog.layout(&self.ui.bundle, renderer.font_metrics(), renderer);
        self.ui.editor.menu_shown = false;
    }
    pub(super) fn map_resize_command(&mut self, command: MapResizeCommand) {
        let MapResizeCommand::Resize(size) = command else {
            unreachable!("text commands are routed through the shared native TextField host");
        };
        if self.logic.world.width() != size.width || self.logic.world.height() != size.height
            || size.shift_x != 0 || size.shift_y != 0 {
            self.schedule_editor_load(super::ui_actions::EditorLoadTask::Resize(size));
        }
    }
    pub(super) fn resize_editor_map(&mut self, size: MapResizeValues) -> io::Result<()> {
        self.with_editor_simulation(|editor, logic, services| {
            let mut frame = UnitFrameContext {
                event_owners: mindustry::core::simulation_events::EventOwners::default(),
                weather: &mut logic.weather,
                detached_turrets: Vec::new(),
                state: &mut logic.state, paths: &mut logic.pathfinder, fog: &mut logic.fog,
                players: &mut logic.players, effects: &mut logic.effects,
                spawner: &mut logic.spawner, unit_physics: &mut logic.physics, services,
            };
            editor.editor.resize_map(&mut logic.world, &mut logic.units, &mut logic.combat,
                &mut frame, size)
        })?;
        self.map_render_dirty = true;
        Ok(())
    }
}
