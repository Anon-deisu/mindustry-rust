// Source: core/src/mindustry/editor/MapEditorDialog.java (importimage)
// Source: core/src/mindustry/editor/MapResizeDialog.java (maxSize)
use std::{error::Error, path::Path};

impl super::Application {
    pub(super) fn import_editor_image(&mut self, path: &Path) -> Result<(), Box<dyn Error>> {
        let image = image::open(path)?.into_rgba8();
        const MAX_SIZE: u32 = 800;
        if image.width() > MAX_SIZE || image.height() > MAX_SIZE {
            return Err(
                format!("Image is too large (maximum size is {MAX_SIZE}x{MAX_SIZE})").into(),
            );
        }
        self.with_editor_simulation(|editor, logic, services| {
            let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                event_owners: mindustry::core::simulation_events::EventOwners::default(),
                weather: &mut logic.weather,
                detached_turrets: Vec::new(),
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                fog: &mut logic.fog,
                players: &mut logic.players,
                effects: &mut logic.effects,
                spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                services,
            };
            let mut access = mindustry::entities::UnitCombatAccess::new(&mut logic.units);
            editor.editor.begin_edit_image(
                &mut logic.world,
                image.width() as i32,
                image.height() as i32,
                |x, y| u32::from_be_bytes(image.get_pixel(x as u32, y as u32).0),
                &mut logic.combat,
                &mut access,
                &mut frame,
            )
        })?;
        self.map_render_dirty = true;
        Ok(())
    }
}
