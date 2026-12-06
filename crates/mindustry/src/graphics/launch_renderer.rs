// Source: core/src/mindustry/core/Renderer.java
// Source: core/src/mindustry/world/blocks/LaunchAnimator.java
// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java
use crate::{
    arc::{
        graphics::Color,
        math::{
            Angles, Mathf, Rand, Vec2,
            interp::{Interp, Interpolation},
        },
    },
    core::{World, runtime_context::UnitFrameContext},
    entities::UnitWorld,
    game::Team,
    graphics::{
        DrawList, Drawf, Pal,
        draw::{Primitive, RegionSource, TextureRegion},
    },
    world::{
        Block, Building, BuildingRef, TILE_SIZE,
        blocks::{
            campaign::accelerator::{
                AcceleratorCloud, AcceleratorCoreRegions, AcceleratorLaunchFrame,
            },
            distribution::runtime::{LogisticsBlock, LogisticsState},
            storage::{CoreBlock, CoreBuild},
        },
        building_ref::{self, BuildingRefTarget},
    },
};

/// Renderer has one launchAnimator and one remaining-time field for both core
/// landings and accelerator launches. The retained reference is the real object.
pub struct LaunchRenderer {
    pub animator: Option<BuildingRef>,
    pub land_time: f32,
    pub launching: bool,
    pub weather_alpha: f32,
    duration: f32,
}
impl Default for LaunchRenderer {
    fn default() -> Self {
        Self {
            animator: None,
            land_time: 0.0,
            launching: false,
            weather_alpha: 0.0,
            duration: 0.0,
        }
    }
}
impl LaunchRenderer {
    pub fn show(&mut self, source: BuildingRef, duration: f32, launching: bool) {
        self.animator = Some(source);
        self.duration = duration;
        self.land_time = duration;
        self.launching = launching;
    }
    pub fn is_cutscene(&self) -> bool {
        self.land_time > 0.0
    }
    pub fn land_time_in(&self) -> f32 {
        if self.animator.is_none() {
            return 0.0;
        }
        let fin = self.land_time / self.duration;
        if self.launching { fin } else { 1.0 - fin }
    }
    pub fn land_scale(&self, display_scale: f32) -> f32 {
        if self.land_time > 0.0 {
            display_scale
        } else {
            1.0
        }
    }
    pub fn advance(&mut self, delta: f32, paused: bool) {
        if self.animator.is_none() {
            self.land_time = 0.0;
        }
        if self.land_time > 0.0 {
            self.weather_alpha = 0.0;
            if !paused {
                self.land_time -= delta;
            }
        } else {
            self.weather_alpha = Mathf::lerp_delta(self.weather_alpha, 1.0, 0.08, delta);
        }
    }
}

pub struct CoreRegions {
    pub region: TextureRegion,
    pub team_region: TextureRegion,
    pub team_base_region: TextureRegion,
    pub thruster1: TextureRegion,
    pub thruster2: TextureRegion,
}
impl CoreRegions {
    pub fn load(
        block: &Block,
        team: crate::TeamId,
        regions: &(impl RegionSource + ?Sized),
    ) -> Self {
        let base = regions.region(&format!("{}-team", block.name));
        let team = Team::get(team as i32);
        let name = format!("{}-team-{}", block.name, team.name);
        let team_region = if team.has_palette && regions.has_region(&name) {
            regions.region(&name)
        } else {
            base.clone()
        };
        let thruster = |suffix: &str| {
            let name = format!("{}-{suffix}", block.name);
            regions.region(if regions.has_region(&name) {
                &name
            } else {
                "clear-effect"
            })
        };
        Self {
            region: regions.region(&block.name),
            team_region,
            team_base_region: base,
            thruster1: thruster("thruster1"),
            thruster2: thruster("thruster2"),
        }
    }
    pub fn borrowed(&self) -> AcceleratorCoreRegions<'_> {
        AcceleratorCoreRegions {
            region: &self.region,
            team_region: &self.team_region,
            team_base_region: &self.team_base_region,
            thruster1: &self.thruster1,
            thruster2: &self.thruster2,
        }
    }
}

pub fn core_definition<'a>(
    world: &'a World,
    units: &UnitWorld,
    source: &BuildingRef,
) -> std::cell::Ref<'a, CoreBlock> {
    let object_id = world
        .resolve_building_ref(units, source, None)
        .block
        .object_id();
    std::cell::Ref::map(world.logistics.definitions[&object_id].borrow(), |definition| {
        let LogisticsBlock::Core(config) = definition else {
            unreachable!()
        };
        config
    })
}
pub fn core_begin_launch(
    world: &mut World,
    units: &mut UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    launching: bool,
) {
    let seed = world.rng.random_max(1.0);
    with_core(world, units, source, |_, build| build.cloud_seed = seed);
    if launching {
        let building = world.resolve_building_ref(units, source, None);
        frame.emit_plain_effect(
            &world.timers,
            "coreLaunchConstruct",
            building.x,
            building.y,
            world.resolve_block(&building.block).size as f32,
            Color::WHITE,
        );
    }
}
pub fn core_update_launch(
    world: &mut World,
    units: &mut UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    fin: f32,
    delta: f32,
) {
    let duration = core_definition(world, units, source).land_duration;
    let size = Mathf::sample(
        &CoreBlock::THRUSTER_SIZES,
        (fin * duration + 35.0) / duration,
    );
    let emit = with_core(world, units, source, |_, build| {
        build.land_particle_timer += size * delta;
        build.land_particle_timer >= 1.0
    });
    if emit {
        let building = world.resolve_building_ref(units, source, None);
        let tile = building.tile;
        // Tile.getLinkedTiles obtains the tile's current block and x-major footprint.
        let tile = world.tile_at(tile).unwrap();
        let block = world.resolve_block(&tile.block);
        let (tx, ty, size, offset) = (tile.x as i32, tile.y as i32, block.size, block.size_offset);
        for dx in 0..size {
            for dy in 0..size {
                if let Some(tile) = world.tile(tx + dx + offset, ty + dy + offset) {
                    let tile_position = tile.pos();
                    if world.rng.chance(0.4f32 as f64) {
                        let tile = world.tile_at(tile_position).unwrap();
                        let (x, y) = (tile.x as f32 * TILE_SIZE, tile.y as f32 * TILE_SIZE);
                        let building = world.resolve_building_ref(units, source, None);
                        let angle = Mathf::angle(x - building.x, y - building.y);
                        let rotation = angle + world.rng.range(30.0);
                        let tile = world.tile_at(tile_position).unwrap();
                        let mut color = world.resolve_block(&tile.floor).map_color;
                        color.mul(1.5 + world.rng.range(0.15));
                        frame.emit_plain_effect(
                            &world.timers, "coreLandDust", x, y, rotation, color,
                        );
                    }
                }
            }
        }
        with_core(world, units, source, |_, build| {
            build.land_particle_timer = 0.0
        });
    }
}
pub fn core_zoom(config: &CoreBlock, building: &Building, fin: f32, ui_scale: f32) -> (Vec2, f32) {
    (
        Vec2::new(building.x, building.y),
        config.land_zoom_interp.apply_range(
            ui_scale * config.land_zoom_from,
            ui_scale * config.land_zoom_to,
            fin,
        ),
    )
}

pub fn draw_core_launch(
    config: &CoreBlock,
    build: &CoreBuild,
    building: &Building,
    block: &Block,
    regions: &CoreRegions,
    frame: AcceleratorLaunchFrame,
    draw: &mut DrawList,
    random: &mut Rand,
    mut cloud_draw: impl FnMut(&mut DrawList, AcceleratorCloud),
) {
    let fin = frame.land_time_in;
    let fout = 1.0 - fin;
    let scale = frame.ui_scale * 4.0 / frame.display_scale;
    let pfin = Interp::POW3_OUT.apply(fin);
    let pf = Interp::POW2_IN.apply(fout);
    draw.color = Pal::LIGHT_TRAIL;
    Angles::rand_len_particles(1, pfin, 100, 800.0 * scale * pfin, |x, y, ffin, _| {
        draw.stroke = scale * ffin * pf * 3.0;
        let angle = Mathf::angle(x, y);
        let length = (ffin * 20.0 + 1.0) * scale;
        draw.line(
            [building.x + x, building.y + y],
            [
                building.x + x + Angles::trnsx(angle, length),
                building.y + y + Angles::trnsy(angle, length),
            ],
        );
    });
    draw.color = Color::WHITE;
    draw_core_landing(config, building, block, regions, frame, draw, random);
    draw.color = Color::WHITE;
    draw.mix = Color {
        a: Interp::POW5_IN.apply(fout),
        ..Color::WHITE
    };
    if frame.launching {
        let f = Mathf::clamp(1.0 - fout * 12.0);
        if f > 0.001 {
            draw.mix = Color {
                a: f,
                ..Pal::ACCENT
            };
        }
    }
    if frame.cloud_color.a > 0.0001 {
        let scale = (1.0 + Mathf::clamp(fin + CoreBlock::C_FIN_OFFSET) * CoreBlock::C_FIN_SCL)
            .max(0.0)
            * frame.display_scale;
        let [x, y, w, h] = frame.camera;
        draw.color.a = Mathf::sample(
            &CoreBlock::CLOUD_ALPHAS,
            fin + CoreBlock::C_ALPHA_FIN_OFFSET,
        ) * CoreBlock::CLOUD_ALPHA;
        draw.mix = frame.cloud_color;
        cloud_draw(
            draw,
            AcceleratorCloud {
                texture_path: "sprites/clouds.png",
                uv: [
                    (x - w / 2.0 * scale) / CoreBlock::CLOUD_SCALING,
                    (y - h / 2.0 * scale) / CoreBlock::CLOUD_SCALING,
                    (x + w / 2.0 * scale) / CoreBlock::CLOUD_SCALING,
                    (y + h / 2.0 * scale) / CoreBlock::CLOUD_SCALING,
                ],
                scroll: [10.0 * build.cloud_seed; 2],
                center: [x, y],
                size: [w, h],
            },
        );
        draw.reset();
    }
}
pub fn draw_core_landing(
    config: &CoreBlock,
    building: &Building,
    block: &Block,
    regions: &CoreRegions,
    frame: AcceleratorLaunchFrame,
    draw: &mut DrawList,
    random: &mut Rand,
) {
    let fin = frame.land_time_in;
    let fout = 1.0 - fin;
    let scale = frame.ui_scale * 4.0 / frame.display_scale;
    let shadow =
        regions.region.width * regions.region.scale * scale * 3.6 * Interp::POW2_OUT.apply(fout);
    let rotation = Interp::POW2_IN.apply(fout) * 135.0;
    let x = building.x + random.range(0.0);
    let y = building.y + random.range(0.0);
    let mut thruster_frame = if fin >= 0.25 { 1.0 } else { fin / 0.25 };
    let mut thruster_size = Mathf::sample(&CoreBlock::THRUSTER_SIZES, fin);
    if frame.launching {
        thruster_frame = Interp::POW2_OUT.apply(Mathf::clamp(fout * 13.0));
        thruster_size = Interp::POW2_OUT.apply(Mathf::clamp(fout * 9.0));
    }
    draw.color = Pal::LIGHT_TRAIL;
    absolute_sprite(draw, "circle-shadow", x, y, shadow, shadow, 0.0);
    draw.scale = [scale; 2];
    let strength = (1.0 + (block.size - 3) as f32 / 2.5)
        * scale
        * thruster_size
        * (0.95 + Mathf::absin(frame.time, 2.0, 0.1));
    let offset = (block.size - 3) as f32 * 3.0 * scale;
    let team = Team::get(building.team as i32);
    for i in 0..4 {
        let angle = i as f32 * 90.0 + rotation;
        let mut v = Vec2::new(Angles::trnsx(angle, 1.0), Angles::trnsy(angle, 1.0));
        v.set_length((block.size as f32 * TILE_SIZE / 2.0 + 1.0) * scale + strength * 2.0 + offset);
        draw.color = team.color;
        absolute_sprite(
            draw,
            "circle",
            x + v.x,
            y + v.y,
            12.0 * strength,
            12.0 * strength,
            0.0,
        );
        v.set_length((block.size as f32 * TILE_SIZE / 2.0 + 1.0) * scale + strength * 0.5 + offset);
        draw.color = Color::WHITE;
        absolute_sprite(
            draw,
            "circle",
            x + v.x,
            y + v.y,
            7.0 * strength,
            7.0 * strength,
            0.0,
        );
    }
    draw_landing_thrusters(config, regions, x, y, rotation, thruster_frame, draw);
    Drawf::spin_sprite(draw, &regions.region, x, y, rotation);
    draw.color.a = Interp::POW4_IN.apply(thruster_frame);
    draw_landing_thrusters(config, regions, x, y, rotation, thruster_frame, draw);
    draw.color.a = 1.0;
    if regions.team_region.identity == regions.team_base_region.identity {
        draw.color = team.color;
    }
    Drawf::spin_sprite(draw, &regions.team_region, x, y, rotation);
    draw.reset();
}
fn draw_landing_thrusters(
    config: &CoreBlock,
    regions: &CoreRegions,
    x: f32,
    y: f32,
    rotation: f32,
    frame: f32,
    draw: &mut DrawList,
) {
    let length = config.thruster_length * (frame - 1.0) - 0.25;
    let alpha = draw.color.a;
    for pass in 0..2 {
        for i in 0..4 {
            let region = if i >= 2 {
                &regions.thruster2
            } else {
                &regions.thruster1
            };
            let mut angle = i as f32 * 90.0 + rotation % 90.0;
            let mut v = Vec2::new(
                Angles::trnsx(angle, length * draw.scale[0]),
                Angles::trnsy(angle, length * draw.scale[0]),
            );
            if pass == 1 {
                v.rotate(-90.0);
                draw.color.a = (rotation % 90.0) / 90.0 * alpha;
                angle -= 90.0;
            } else {
                draw.color.a = alpha;
            }
            region_sprite(draw, region, x + v.x, y + v.y, angle);
        }
    }
    draw.color.a = 1.0;
}
pub fn draw_core_idle(
    config: &CoreBlock,
    build: &CoreBuild,
    building: &Building,
    block: &Block,
    regions: &(impl RegionSource + ?Sized),
    draw: &mut DrawList,
) {
    let regions = CoreRegions::load(block, building.team, regions);
    let length = config.thruster_length * (build.thruster_time - 1.0) - 0.25;
    let thrusters = |draw: &mut DrawList| {
        for i in 0..4 {
            let angle = i as f32 * 90.0;
            region_sprite(
                draw,
                if i >= 2 {
                    &regions.thruster2
                } else {
                    &regions.thruster1
                },
                building.x + Angles::trnsx(angle, length),
                building.y + Angles::trnsy(angle, length),
                angle,
            );
        }
    };
    draw.color.a = 1.0;
    thrusters(draw);
    region_sprite(draw, &regions.region, building.x, building.y, 0.0);
    draw.color.a = Interp::POW4_IN.apply(build.thruster_time);
    thrusters(draw);
    draw.reset();
    if regions.team_region.identity == regions.team_base_region.identity {
        draw.color = Team::get(building.team as i32).color;
    }
    region_sprite(draw, &regions.team_region, building.x, building.y, 0.0);
    draw.reset();
}
fn with_core<R>(
    world: &mut World,
    units: &mut UnitWorld,
    source: &BuildingRef,
    action: impl FnOnce(&mut Building, &mut CoreBuild) -> R,
) -> R {
    building_ref::with_building_ref(world, units, source, |target, world, _| {
        let (building, state) = match target {
            BuildingRefTarget::Live(id) => {
                let building = world.buildings.get_mut(&id).unwrap();
                let state = world
                    .logistics
                    .states
                    .get_ref_mut(&building.reference)
                    .unwrap();
                (building, state)
            }
            BuildingRefTarget::Payload(payload) => (
                &mut payload.build,
                payload.logistics.as_deref_mut().unwrap(),
            ),
        };
        let LogisticsState::Core(build) = state else {
            unreachable!()
        };
        action(building, build)
    })
}
fn region_sprite(draw: &mut DrawList, region: &TextureRegion, x: f32, y: f32, rotation: f32) {
    draw.sprite(
        &region.name,
        x,
        y,
        region.width * region.scale,
        region.height * region.scale,
        rotation,
    );
}
fn absolute_sprite(
    draw: &mut DrawList,
    name: &str,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    rotation: f32,
) {
    draw.push(Primitive::Sprite {
        region: name.into(),
        center: [x, y],
        size: [width, height],
        origin: [width / 2.0, height / 2.0],
        rotation,
    });
}
