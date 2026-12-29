// Source: core/src/mindustry/maps/filters/FilterOption.java
use super::{Filter, FilterKind};
use crate::{ctype::ContentRef, world::Block};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockOption {
    FloorsOptional,
    WallsOptional,
    WallsOnly,
    WallsOresOptional,
    OresOnly,
    OresFloorsOptional,
    AnyOptional,
}
impl BlockOption {
    pub fn accepts(self, block: &Block, air: &ContentRef) -> bool {
        let found = block
            .content
            .full_icon
            .as_ref()
            .is_some_and(|icon| icon.name != "error");
        let floor = block.is_floor() && !block.is_overlay() && found;
        let wall = !block.synthetic() && !block.is_floor() && found;
        let ore = block.is_overlay() && found;
        match self {
            Self::FloorsOptional => block.reference() == *air || floor,
            Self::WallsOptional => (block.reference() == *air || wall) && block.in_editor,
            Self::WallsOnly => wall && block.in_editor,
            Self::WallsOresOptional => {
                block.reference() == *air || ((wall || ore) && block.in_editor)
            }
            Self::OresOnly => ore,
            Self::OresFloorsOptional => block.is_floor() && found,
            Self::AnyOptional => {
                (floor || wall || ore || block.reference() == *air) && block.in_editor
            }
        }
    }
}
#[derive(Clone, Debug)]
pub enum FilterOption {
    Code,
    Slider {
        name: &'static str,
        value: f32,
        min: f32,
        max: f32,
        step: f32,
    },
    Block {
        name: &'static str,
        value: ContentRef,
        selection: BlockOption,
    },
    Toggle {
        name: &'static str,
        value: bool,
    },
}
impl FilterOption {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Code => "code",
            Self::Slider { name, .. } | Self::Block { name, .. } | Self::Toggle { name, .. } => {
                name
            }
        }
    }
}
impl Filter {
    pub fn options(&self) -> Vec<FilterOption> {
        match &self.kind {
            FilterKind::Noise(filter) => vec![
                FilterOption::Slider {
                    name: "scale",
                    value: filter.scale as f32,
                    min: 1.0,
                    max: 500.0,
                    step: 0.00001,
                },
                FilterOption::Slider {
                    name: "threshold",
                    value: filter.threshold as f32,
                    min: 0.0,
                    max: 1.0,
                    step: 0.00001,
                },
                FilterOption::Slider {
                    name: "octaves",
                    value: filter.octaves as f32,
                    min: 1.0,
                    max: 10.0,
                    step: 0.00001,
                },
                FilterOption::Slider {
                    name: "falloff",
                    value: filter.falloff as f32,
                    min: 0.0,
                    max: 1.0,
                    step: 0.00001,
                },
                FilterOption::Slider {
                    name: "tilt",
                    value: filter.tilt as f32,
                    min: -4.0,
                    max: 4.0,
                    step: 0.00001,
                },
                FilterOption::Block {
                    name: "target",
                    value: filter.target.clone(),
                    selection: BlockOption::AnyOptional,
                },
                FilterOption::Block {
                    name: "floor",
                    value: filter.floor.clone(),
                    selection: BlockOption::FloorsOptional,
                },
                FilterOption::Block {
                    name: "wall",
                    value: filter.block.clone(),
                    selection: BlockOption::WallsOptional,
                },
            ],
            FilterKind::Scatter(filter) => vec![
                FilterOption::Slider {
                    name: "chance",
                    value: filter.chance as f32,
                    min: 0.0,
                    max: 1.0,
                    step: 0.00001,
                },
                FilterOption::Block {
                    name: "flooronto",
                    value: filter.floor_onto.clone(),
                    selection: BlockOption::FloorsOptional,
                },
                FilterOption::Block {
                    name: "floor",
                    value: filter.floor.clone(),
                    selection: BlockOption::FloorsOptional,
                },
                FilterOption::Block {
                    name: "block",
                    value: filter.block.clone(),
                    selection: BlockOption::WallsOresOptional,
                },
            ],
            FilterKind::Terrain(filter) => vec![
                FilterOption::Slider {
                    name: "scale",
                    value: filter.scale as f32,
                    min: 1.0,
                    max: 500.0,
                    step: 0.00001,
                },
                FilterOption::Slider {
                    name: "mag",
                    value: filter.magnitude as f32,
                    min: 0.0,
                    max: 2.0,
                    step: 0.00001,
                },
                FilterOption::Slider {
                    name: "threshold",
                    value: filter.threshold as f32,
                    min: 0.0,
                    max: 1.0,
                    step: 0.00001,
                },
                FilterOption::Slider {
                    name: "circle-scale",
                    value: filter.circle_scale as f32,
                    min: 0.0,
                    max: 3.0,
                    step: 0.00001,
                },
                FilterOption::Slider {
                    name: "octaves",
                    value: filter.octaves as f32,
                    min: 1.0,
                    max: 10.0,
                    step: 0.00001,
                },
                FilterOption::Slider {
                    name: "falloff",
                    value: filter.falloff as f32,
                    min: 0.0,
                    max: 1.0,
                    step: 0.00001,
                },
                FilterOption::Slider {
                    name: "tilt",
                    value: filter.tilt as f32,
                    min: -4.0,
                    max: 4.0,
                    step: 0.00001,
                },
                FilterOption::Block {
                    name: "floor",
                    value: filter.floor.clone(),
                    selection: BlockOption::FloorsOptional,
                },
                FilterOption::Block {
                    name: "wall",
                    value: filter.block.clone(),
                    selection: BlockOption::WallsOnly,
                },
            ],
            FilterKind::Distort(filter) => vec![
                FilterOption::Slider {
                    name: "scale",
                    value: filter.scale as f32,
                    min: 1.0,
                    max: 200.0,
                    step: 0.00001,
                },
                FilterOption::Slider {
                    name: "mag",
                    value: filter.magnitude as f32,
                    min: 0.5,
                    max: 100.0,
                    step: 0.00001,
                },
            ],
            FilterKind::RiverNoise(filter) => vec![
                FilterOption::Slider {
                    name: "scale",
                    value: filter.scale as f32,
                    min: 1.0,
                    max: 500.0,
                    step: 0.00001,
                },
                FilterOption::Slider {
                    name: "threshold",
                    value: filter.threshold as f32,
                    min: -1.0,
                    max: 1.0,
                    step: 0.00001,
                },
                FilterOption::Slider {
                    name: "threshold2",
                    value: filter.threshold2 as f32,
                    min: -1.0,
                    max: 1.0,
                    step: 0.00001,
                },
                FilterOption::Slider {
                    name: "octaves",
                    value: filter.octaves as f32,
                    min: 1.0,
                    max: 10.0,
                    step: 0.00001,
                },
                FilterOption::Slider {
                    name: "falloff",
                    value: filter.falloff as f32,
                    min: 0.0,
                    max: 1.0,
                    step: 0.00001,
                },
                FilterOption::Block {
                    name: "target",
                    value: filter.target.clone(),
                    selection: BlockOption::AnyOptional,
                },
                FilterOption::Block {
                    name: "block",
                    value: filter.block.clone(),
                    selection: BlockOption::WallsOptional,
                },
                FilterOption::Block {
                    name: "floor",
                    value: filter.floor.clone(),
                    selection: BlockOption::FloorsOptional,
                },
                FilterOption::Block {
                    name: "floor2",
                    value: filter.floor2.clone(),
                    selection: BlockOption::FloorsOptional,
                },
            ],
            FilterKind::Ore(filter) => vec![
                FilterOption::Slider {
                    name: "scale",
                    value: filter.scale as f32,
                    min: 1.0,
                    max: 500.0,
                    step: 0.00001,
                },
                FilterOption::Slider {
                    name: "threshold",
                    value: filter.threshold as f32,
                    min: 0.0,
                    max: 1.0,
                    step: 0.00001,
                },
                FilterOption::Slider {
                    name: "octaves",
                    value: filter.octaves as f32,
                    min: 1.0,
                    max: 10.0,
                    step: 0.00001,
                },
                FilterOption::Slider {
                    name: "falloff",
                    value: filter.falloff as f32,
                    min: 0.0,
                    max: 1.0,
                    step: 0.00001,
                },
                FilterOption::Slider {
                    name: "tilt",
                    value: filter.tilt as f32,
                    min: -4.0,
                    max: 4.0,
                    step: 0.00001,
                },
                FilterOption::Block {
                    name: "ore",
                    value: filter.ore.clone(),
                    selection: BlockOption::OresOnly,
                },
                FilterOption::Block {
                    name: "target",
                    value: filter.target.clone(),
                    selection: BlockOption::OresFloorsOptional,
                },
            ],
            FilterKind::OreMedian(filter) => vec![
                FilterOption::Slider {
                    name: "radius",
                    value: filter.radius as f32,
                    min: 1.0,
                    max: 12.0,
                    step: 0.00001,
                },
                FilterOption::Slider {
                    name: "percentile",
                    value: filter.percentile as f32,
                    min: 0.0,
                    max: 1.0,
                    step: 0.00001,
                },
            ],
            FilterKind::Median(filter) => vec![
                FilterOption::Slider {
                    name: "radius",
                    value: filter.radius as f32,
                    min: 1.0,
                    max: 10.0,
                    step: 0.00001,
                },
                FilterOption::Slider {
                    name: "percentile",
                    value: filter.percentile as f32,
                    min: 0.0,
                    max: 1.0,
                    step: 0.00001,
                },
            ],
            FilterKind::Blend(filter) => vec![
                FilterOption::Slider {
                    name: "radius",
                    value: filter.radius as f32,
                    min: 1.0,
                    max: 10.0,
                    step: 0.00001,
                },
                FilterOption::Block {
                    name: "block",
                    value: filter.block.clone(),
                    selection: BlockOption::AnyOptional,
                },
                FilterOption::Block {
                    name: "floor",
                    value: filter.floor.clone(),
                    selection: BlockOption::AnyOptional,
                },
                FilterOption::Block {
                    name: "ignore",
                    value: filter.ignore.clone(),
                    selection: BlockOption::AnyOptional,
                },
            ],
            FilterKind::Mirror(filter) => vec![
                FilterOption::Slider {
                    name: "angle",
                    value: filter.angle as f32,
                    min: 0.0,
                    max: 360.0,
                    step: 15.00000,
                },
                FilterOption::Toggle {
                    name: "rotate",
                    value: filter.rotate,
                },
            ],
            FilterKind::Clear(filter) => vec![
                FilterOption::Block {
                    name: "target",
                    value: filter.target.clone(),
                    selection: BlockOption::AnyOptional,
                },
                FilterOption::Block {
                    name: "replacement",
                    value: filter.replace.clone(),
                    selection: BlockOption::AnyOptional,
                },
                FilterOption::Block {
                    name: "ignore",
                    value: filter.ignore.clone(),
                    selection: BlockOption::AnyOptional,
                },
            ],
            FilterKind::CoreSpawn(_) => vec![],
            FilterKind::EnemySpawn(filter) => vec![FilterOption::Slider {
                name: "amount",
                value: filter.amount as f32,
                min: 1.0,
                max: 10.0,
                step: 0.00001,
            }],
            FilterKind::SpawnPath(filter) => vec![
                FilterOption::Slider {
                    name: "radius",
                    value: filter.radius as f32,
                    min: 1.0,
                    max: 20.0,
                    step: 1.00000,
                },
                FilterOption::Block {
                    name: "wall",
                    value: filter.block.clone(),
                    selection: BlockOption::WallsOnly,
                },
            ],
            FilterKind::Logic(filter) => vec![
                FilterOption::Code,
                FilterOption::Toggle {
                    name: "loop",
                    value: filter.looping,
                },
            ],
            FilterKind::RandomItem(_) => vec![],
        }
    }
    pub fn set_option(&mut self, name: &str, value: FilterOption) {
        match &mut self.kind {
            FilterKind::Noise(filter) => match (name, value) {
                ("scale", FilterOption::Slider { value, .. }) => filter.scale = value,
                ("threshold", FilterOption::Slider { value, .. }) => filter.threshold = value,
                ("octaves", FilterOption::Slider { value, .. }) => filter.octaves = value,
                ("falloff", FilterOption::Slider { value, .. }) => filter.falloff = value,
                ("tilt", FilterOption::Slider { value, .. }) => filter.tilt = value,
                ("target", FilterOption::Block { value, .. }) => filter.target = value,
                ("floor", FilterOption::Block { value, .. }) => filter.floor = value,
                ("wall", FilterOption::Block { value, .. }) => filter.block = value,
                _ => unreachable!(),
            },
            FilterKind::Scatter(filter) => match (name, value) {
                ("chance", FilterOption::Slider { value, .. }) => filter.chance = value,
                ("flooronto", FilterOption::Block { value, .. }) => filter.floor_onto = value,
                ("floor", FilterOption::Block { value, .. }) => filter.floor = value,
                ("block", FilterOption::Block { value, .. }) => filter.block = value,
                _ => unreachable!(),
            },
            FilterKind::Terrain(filter) => match (name, value) {
                ("scale", FilterOption::Slider { value, .. }) => filter.scale = value,
                ("mag", FilterOption::Slider { value, .. }) => filter.magnitude = value,
                ("threshold", FilterOption::Slider { value, .. }) => filter.threshold = value,
                ("circle-scale", FilterOption::Slider { value, .. }) => filter.circle_scale = value,
                ("octaves", FilterOption::Slider { value, .. }) => filter.octaves = value,
                ("falloff", FilterOption::Slider { value, .. }) => filter.falloff = value,
                ("tilt", FilterOption::Slider { value, .. }) => filter.tilt = value,
                ("floor", FilterOption::Block { value, .. }) => filter.floor = value,
                ("wall", FilterOption::Block { value, .. }) => filter.block = value,
                _ => unreachable!(),
            },
            FilterKind::Distort(filter) => match (name, value) {
                ("scale", FilterOption::Slider { value, .. }) => filter.scale = value,
                ("mag", FilterOption::Slider { value, .. }) => filter.magnitude = value,
                _ => unreachable!(),
            },
            FilterKind::RiverNoise(filter) => match (name, value) {
                ("scale", FilterOption::Slider { value, .. }) => filter.scale = value,
                ("threshold", FilterOption::Slider { value, .. }) => filter.threshold = value,
                ("threshold2", FilterOption::Slider { value, .. }) => filter.threshold2 = value,
                ("octaves", FilterOption::Slider { value, .. }) => filter.octaves = value,
                ("falloff", FilterOption::Slider { value, .. }) => filter.falloff = value,
                ("target", FilterOption::Block { value, .. }) => filter.target = value,
                ("block", FilterOption::Block { value, .. }) => filter.block = value,
                ("floor", FilterOption::Block { value, .. }) => filter.floor = value,
                ("floor2", FilterOption::Block { value, .. }) => filter.floor2 = value,
                _ => unreachable!(),
            },
            FilterKind::Ore(filter) => match (name, value) {
                ("scale", FilterOption::Slider { value, .. }) => filter.scale = value,
                ("threshold", FilterOption::Slider { value, .. }) => filter.threshold = value,
                ("octaves", FilterOption::Slider { value, .. }) => filter.octaves = value,
                ("falloff", FilterOption::Slider { value, .. }) => filter.falloff = value,
                ("tilt", FilterOption::Slider { value, .. }) => filter.tilt = value,
                ("ore", FilterOption::Block { value, .. }) => filter.ore = value,
                ("target", FilterOption::Block { value, .. }) => filter.target = value,
                _ => unreachable!(),
            },
            FilterKind::OreMedian(filter) => match (name, value) {
                ("radius", FilterOption::Slider { value, .. }) => filter.radius = value,
                ("percentile", FilterOption::Slider { value, .. }) => filter.percentile = value,
                _ => unreachable!(),
            },
            FilterKind::Median(filter) => match (name, value) {
                ("radius", FilterOption::Slider { value, .. }) => filter.radius = value,
                ("percentile", FilterOption::Slider { value, .. }) => filter.percentile = value,
                _ => unreachable!(),
            },
            FilterKind::Blend(filter) => match (name, value) {
                ("radius", FilterOption::Slider { value, .. }) => filter.radius = value,
                ("block", FilterOption::Block { value, .. }) => filter.block = value,
                ("floor", FilterOption::Block { value, .. }) => filter.floor = value,
                ("ignore", FilterOption::Block { value, .. }) => filter.ignore = value,
                _ => unreachable!(),
            },
            FilterKind::Mirror(filter) => match (name, value) {
                ("angle", FilterOption::Slider { value, .. }) => filter.angle = value as i32,
                ("rotate", FilterOption::Toggle { value, .. }) => filter.rotate = value,
                _ => unreachable!(),
            },
            FilterKind::Clear(filter) => match (name, value) {
                ("target", FilterOption::Block { value, .. }) => filter.target = value,
                ("replacement", FilterOption::Block { value, .. }) => filter.replace = value,
                ("ignore", FilterOption::Block { value, .. }) => filter.ignore = value,
                _ => unreachable!(),
            },
            FilterKind::EnemySpawn(filter) => match (name, value) {
                ("amount", FilterOption::Slider { value, .. }) => filter.amount = value as i32,
                _ => unreachable!(),
            },
            FilterKind::SpawnPath(filter) => match (name, value) {
                ("radius", FilterOption::Slider { value, .. }) => filter.radius = value as i32,
                ("wall", FilterOption::Block { value, .. }) => filter.block = value,
                _ => unreachable!(),
            },
            FilterKind::Logic(filter) => match (name, value) {
                ("loop", FilterOption::Toggle { value, .. }) => filter.looping = value,
                _ => unreachable!(),
            },
            FilterKind::CoreSpawn(_) | FilterKind::RandomItem(_) => unreachable!(),
        }
    }
}
