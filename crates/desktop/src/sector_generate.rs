// Source: core/src/mindustry/editor/SectorGenerateDialog.java
//! Editor generation borrows the existing campaign generator and canonical world.
use mindustry::{
    content::Planets,
    core::{runtime_context::UnitFrameContext, sector_loader::SectorLoadEnvironment},
    editor::sector_generate_dialog::SectorGenerateCommand,
    entities::UnitCombatAccess,
    io::save_runtime::SaveRuntimeHooks,
    type_::SectorId,
    world::WorldParams,
};
use std::{error::Error, io};

impl super::Application {
    pub(super) fn sector_generate_command(&mut self, command: SectorGenerateCommand) {
        match command {
            SectorGenerateCommand::Apply { sector, seed } => {
                self.schedule_editor_load(super::ui_actions::EditorLoadTask::SectorGenerateStart {
                    sector,
                    seed,
                });
            }
            SectorGenerateCommand::TextField(_) => {
                unreachable!("Sector generator text commands use the native text dispatcher")
            }
        }
    }

    pub(super) fn show_sector_generate(&mut self) {
        self.ui.editor.menu_shown = false;
        self.ui.editor.sector_generate.show(self.ui.menu.platform.mobile);
    }

    pub(super) fn apply_editor_sector(
        &mut self,
        key: SectorId,
        seed: i32,
    ) -> Result<(), Box<dyn Error>> {
        self.ui.editor.editor.clear_op();
        self.ui.editor.editor.begin_load();
        let preset = self.planets.all[key.planet as usize].sectors[key.id as usize]
            .preset
            .take();
        self.reset_logic()?;
        let params = WorldParams {
            seed_offset: seed,
            save_info: false,
            ..WorldParams::default()
        };
        let visibility = super::visibility(&self.logic);
        let environment = SectorLoadEnvironment {
            visibility: &visibility,
            advanced_launch_pad_unlocked: super::advanced_launch_unlocked(&self.logic),
            sun_id: Planets::SUN,
        };
        let mut loader = self.native_campaign.loader.take().unwrap();
        let result = self.with_save_runtime(|runtime| {
            loader.load_sector(
                runtime,
                key,
                &params,
                &environment,
                &mut |map, logic, registry, hooks, resources| {
                    hooks.with_runtime_services(logic, registry, resources, &mut |logic, services| {
                        let default_team = logic.state.rules.default_team;
                        let wave_team = logic.state.rules.wave_team;
                        let mut frame = UnitFrameContext {
                            state: &mut logic.state,
                            paths: &mut logic.pathfinder,
                            fog: &mut logic.fog,
                            players: &mut logic.players,
                            effects: &mut logic.effects,
                            spawner: &mut logic.spawner,
                            unit_physics: &mut logic.physics,
                            services,
                        };
                        map.apply_filters(
                            &mut logic.world, &mut logic.combat,
                            &mut UnitCombatAccess::new(&mut logic.units), &mut frame,
                            registry, default_team, wave_team,
                            |filter, world, combat, access, frame| {
                                mindustry::world::blocks::logic::runtime::LogicRuntime::run_map_filter(
                                    filter, world, &mut *access.world, combat,
                                    mindustry::core::logic::ScriptFrame {
                                        weather: &mut logic.weather,
                                        time: &logic.time,
                                        events: &mut logic.events,
                                        mouse_world: logic.script_mouse_world,
                                    },
                                    frame, 1.0,
                                ).map(|_| ()).map_err(|error| error.to_string())
                            },
                        ).map_err(io::Error::other)
                    })
                },
            )
        });
        self.native_campaign.loader = Some(loader);
        result?;
        self.planets.all[key.planet as usize].sectors[key.id as usize].preset = preset;
        self.with_editor_simulation(|editor, logic, services| {
            let mut frame = UnitFrameContext {
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                fog: &mut logic.fog,
                players: &mut logic.players,
                effects: &mut logic.effects,
                spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                services,
            };
            editor.editor.update_renderer(
                &mut logic.world,
                &mut logic.combat,
                &mut UnitCombatAccess::new(&mut logic.units),
                &mut frame,
            )?;
            frame.state.rules.sector = None;
            editor.editor.tags.insert("genfilters".into(), "{}".into());
            editor.editor.end_load();
            Ok(())
        })?;
        self.map_render_dirty = true;
        Ok(())
    }
}
