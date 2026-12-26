// Source: core/src/mindustry/input/PlaceMode.java
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PlaceMode {
    #[default]
    None,
    Breaking,
    Placing,
    SchematicSelect,
    RebuildSelect,
}
