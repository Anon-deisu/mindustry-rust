// Source: core/src/mindustry/ui/dialogs/PlanetDialog.java
use super::{CampaignView, PlanetDialog, PlanetMode};
use crate::{
    arc::{graphics::Color, math::Mathf},
    game::{Team, team},
    graphics::{
        Pal,
        draw::{RegionSource, TextureRegion},
        g3d::{PlanetRenderer, PlanetScene},
    },
    maps::generators::world_generator::PlanetGeneratorRuntime,
    type_::{Planet, Sector, SectorId},
    ui::element::WHITE,
};

impl PlanetDialog {
    pub fn add_overlays(&self, scene: &mut PlanetScene, view: &CampaignView<'_>, time: f32) {
        let planet = &view.planets.all[self.state.planet as usize];
        if planet.has_grid() && self.state.draw_ui && self.state.ui_alpha > 0.02 {
            self.render_sectors(scene, view, planet, time);
        }
        self.render_over_projections(scene, view, planet, time);
    }
    fn render_sectors(
        &self,
        scene: &mut PlanetScene,
        view: &CampaignView<'_>,
        planet: &Planet,
        time: f32,
    ) {
        for sector in &planet.sectors {
            if self.selected == Some(sector.key) {
                continue;
            }
            let preset = sector.preset.map(|id| &view.presets.all[id as usize]);
            if !self.can_select(sector, view)
                && !sector.unlocked(&view.logic.state, preset)
                && !self.debug_select
            {
                scene.add_overlay(
                    planet,
                    PlanetRenderer::fill(
                        planet,
                        sector,
                        Color {
                            a: 0.7 * self.state.ui_alpha,
                            ..Color::BLACK
                        },
                        -0.001,
                    ),
                    true,
                );
                continue;
            }
            let color = if sector.has_base(&view.logic.state) {
                let mut color = Team::get(team::SHARDED.into()).color;
                if sector.has_enemy_base(&view.logic.state, preset) {
                    color.lerp(Team::get(team::CRUX.into()).color, 0.5);
                }
                Some(color)
            } else if let Some(preset) = preset.filter(|preset| preset.require_unlock) {
                Some(if view.unlocked_local(&preset.content_value()) {
                    let mut color = Team::get(team::DERELICT.into()).color;
                    color.lerp(WHITE, Mathf::absin(view.logic.time.time, 10.0, 1.0));
                    color
                } else {
                    Color::GRAY
                })
            } else if sector.has_enemy_base(&view.logic.state, preset) {
                Some(Team::get(team::CRUX.into()).color)
            } else {
                None
            };
            if let Some(mut color) = color {
                color.mul(0.8);
                color.a = self.state.ui_alpha;
                scene.add_overlay(
                    planet,
                    if !sector.is_captured(&view.logic.state, view.logic.network_client)
                        && preset.is_some_and(|preset| preset.show_hidden)
                    {
                        PlanetRenderer::draw_special_selection(planet, sector, color, 0.026, -0.001)
                    } else {
                        PlanetRenderer::draw_selection(planet, sector, color, 0.026, -0.001)
                    },
                    true,
                );
            }
        }
        let hover_color = Color {
            a: 0.5 * self.state.ui_alpha,
            ..Pal::ACCENT
        };
        if let Some(current) = view.logic.state.rules.sector.filter(|key| {
            key.planet == planet.id
                && view
                    .sector(*key)
                    .is_being_played(&view.logic.state, view.logic.network_client)
        }) {
            scene.add_overlay(
                planet,
                PlanetRenderer::fill(planet, view.sector(current), hover_color, -0.001),
                true,
            );
        }
        for (key, selected) in [(self.hovered, false), (self.selected, true)] {
            if let Some(key) = key {
                let sector = view.sector(key);
                if selected {
                    scene.add_overlay(
                        planet,
                        PlanetRenderer::draw_selection(
                            planet,
                            sector,
                            Color {
                                a: self.state.ui_alpha,
                                ..Pal::ACCENT
                            },
                            0.04,
                            0.001,
                        ),
                        true,
                    );
                } else {
                    scene.add_overlay(
                        planet,
                        PlanetRenderer::fill(planet, sector, hover_color, -0.003),
                        true,
                    );
                }
                scene.add_overlay(
                    planet,
                    PlanetRenderer::draw_borders(
                        planet,
                        sector,
                        Color {
                            a: 0.3,
                            ..Pal::ACCENT
                        },
                        self.state.ui_alpha,
                        time,
                    ),
                    true,
                );
            }
        }
    }
    fn render_over_projections(
        &self,
        scene: &mut PlanetScene,
        view: &CampaignView<'_>,
        planet: &Planet,
        time: f32,
    ) {
        let mut launch_arc = |from: SectorId, to: SectorId| {
            scene.add_over_projection(
                planet,
                PlanetRenderer::draw_arc(
                    planet,
                    view.sector(from).tile.v,
                    view.sector(to).tile.v,
                    Pal::ACCENT,
                    Color {
                        a: 0.0,
                        ..Pal::ACCENT
                    },
                    1.0,
                    80.0,
                    25,
                    time,
                    Some(0.006),
                ),
                false,
            );
        };
        if let Some(to) = self.hovered.or(self.selected) {
            let destination = view.sector(to);
            if !destination.has_base(&view.logic.state)
                && let Some(from) = self.find_launcher(destination, view)
                && from != to
                && self.can_select(destination, view)
            {
                launch_arc(from, to);
            }
        }
        if self.mode == PlanetMode::PlanetLaunch
            && let (Some(from), Some(to), None) = (self.launch_sector, self.selected, self.hovered)
        {
            launch_arc(from, to);
        }
        if self.state.ui_alpha <= 0.001 {
            return;
        }
        for sector in &planet.sectors {
            if let Some(target) = sector.shield_target.filter(|target| {
                !sector.is_captured(&view.logic.state, view.logic.network_client)
                    && !view
                        .sector(*target)
                        .is_captured(&view.logic.state, view.logic.network_client)
            }) {
                let kind = planet.generator.as_ref().unwrap();
                if [sector, view.sector(target)].iter().any(|sector| {
                    PlanetGeneratorRuntime::allow_landing_kind(
                        kind,
                        planet,
                        sector,
                        &view.logic.state,
                        view.logic.network_client,
                        &view.logic.world,
                        &view.logic.units,
                    )
                }) {
                    let red = Color {
                        a: self.state.ui_alpha,
                        ..Team::get(team::CRUX.into()).color
                    };
                    scene.add_over_projection(
                        planet,
                        PlanetRenderer::draw_arc(
                            planet,
                            sector.tile.v,
                            view.sector(target).tile.v,
                            red,
                            Color {
                                a: red.a * 0.5,
                                ..red
                            },
                            0.3,
                            110.0,
                            25,
                            time,
                            Some(0.006),
                        ),
                        false,
                    );
                }
            }
            if !sector.has_base(&view.logic.state) {
                continue;
            }
            if planet.campaign_rules.sector_invasion {
                for enemy in sector.near().iter().map(|key| view.sector(*key)) {
                    let preset = enemy.preset.map(|id| &view.presets.all[id as usize]);
                    if enemy.has_enemy_base(&view.logic.state, preset)
                        && preset.is_none_or(|preset| !preset.require_unlock)
                    {
                        scene.add_over_projection(
                            planet,
                            PlanetRenderer::draw_arc(
                                planet,
                                enemy.tile.v,
                                sector.tile.v,
                                Color {
                                    a: self.state.ui_alpha,
                                    ..Team::get(team::CRUX.into()).color
                                },
                                Color::CLEAR,
                                0.24,
                                110.0,
                                25,
                                time,
                                Some(0.005),
                            ),
                            false,
                        );
                    }
                }
            }
            if let Some(selected) = self
                .selected
                .filter(|key| *key != sector.key && view.sector(*key).has_base(&view.logic.state))
            {
                let selected = view.sector(selected);
                if sector.info.destination == Some(selected.key) && sector.info.any_exports() {
                    scene.add_over_projection(
                        planet,
                        PlanetRenderer::draw_arc(
                            planet,
                            sector.tile.v,
                            selected.tile.v,
                            Color {
                                a: self.state.ui_alpha,
                                ..Color::GRAY
                            },
                            Color {
                                a: self.state.ui_alpha,
                                ..Pal::ACCENT
                            },
                            0.4,
                            90.0,
                            25,
                            time,
                            None,
                        ),
                        false,
                    );
                }
                if selected.info.destination == Some(sector.key) && selected.info.any_exports() {
                    scene.add_over_projection(
                        planet,
                        PlanetRenderer::draw_arc(
                            planet,
                            selected.tile.v,
                            sector.tile.v,
                            Color {
                                a: self.state.ui_alpha,
                                ..Pal::PLACE
                            },
                            Color {
                                a: self.state.ui_alpha,
                                ..Pal::ACCENT
                            },
                            0.4,
                            90.0,
                            25,
                            time,
                            None,
                        ),
                        false,
                    );
                }
            }
        }
    }
    pub fn populate_projections(
        &self,
        scene: &mut PlanetScene,
        view: &CampaignView<'_>,
        atlas: &impl RegionSource,
        large_icon: impl Fn(&str) -> TextureRegion,
    ) {
        let planet = &view.planets.all[self.state.planet as usize];
        let preferred_icon = |sector: &Sector| {
            sector.icon(
                sector.preset.map(|id| &view.presets.all[id as usize]),
                atlas,
                |preset| view.unlocked_local(&preset.content_value()),
                |value| view.content(value).ui_icon.clone(),
                &large_icon,
            )
        };
        let mut project = |sector: &Sector, icon: &TextureRegion, mut color: Color| {
            let plane = PlanetRenderer::set_plane(planet, sector, scene.seconds);
            if plane.front_facing(&scene.camera) {
                color.a = self.state.ui_alpha;
                scene.add_projection(
                    &icon.name,
                    plane.quad(0.0, 0.0, 16.0, 16.0 * icon.height / icon.width),
                    color,
                );
            }
        };
        for sector in &planet.sectors {
            if self.hovered == Some(sector.key) {
                continue;
            }
            let preset = sector.preset.map(|id| &view.presets.all[id as usize]);
            let preferred = preferred_icon(sector);
            let attacked = sector.is_attacked(&view.logic.state, view.logic.network_client);
            let warning;
            let lock;
            let icon = if attacked {
                warning = large_icon("warning");
                Some(&warning)
            } else if !sector.has_base(&view.logic.state)
                && preferred.is_none()
                && preset.is_some_and(|preset| {
                    (preset.require_unlock && view.unlocked_local(&preset.content_value()))
                        || (preset.show_hidden && self.mode == PlanetMode::PlanetLaunch)
                })
            {
                preset.and_then(|preset| preset.ui_icon.as_ref())
            } else if preset.is_some_and(|preset| {
                preset.require_unlock
                    && !view.unlocked_local(&preset.content_value())
                    && preset.tech_node.is_some_and(|id| {
                        view.tree.get(id).parent.is_none_or(|parent| {
                            view.unlocked_local(&view.tree.get(parent).content)
                        })
                    })
            }) {
                lock = large_icon("lock");
                Some(&lock)
            } else {
                preferred.as_ref()
            };
            if let Some(icon) = icon {
                let content = sector.info.content_icon.is_some()
                    && preferred
                        .as_ref()
                        .is_some_and(|region| region.identity == icon.identity);
                let color = if attacked && !content {
                    Team::get(team::SHARDED.into()).color
                } else {
                    WHITE
                };
                project(sector, icon, color);
            }
        }
        if let Some(key) = self.hovered.filter(|_| self.state.ui_alpha > 0.01) {
            let sector = view.sector(key);
            let preset = sector.preset.map(|id| &view.presets.all[id as usize]);
            let attacked = sector.is_attacked(&view.logic.state, view.logic.network_client);
            let icon = if sector.locked(&view.logic.state, preset)
                && !self.can_select(sector, view)
                && planet.generator.is_some()
            {
                (preset.is_some() || planet.allow_launch_to_numbered).then(|| large_icon("lock"))
            } else if attacked {
                Some(large_icon("warning"))
            } else {
                preferred_icon(sector)
            };
            if let Some(icon) = icon {
                let mut color = if attacked { Pal::REMOVE } else { WHITE };
                color.lerp(Pal::ACCENT, Mathf::absin(view.logic.time.time, 5.0, 1.0));
                project(sector, &icon, color);
            }
        }
    }
}
