// Source: core/src/mindustry/core/NetServer.java
// Source: core/src/mindustry/io/TypeIO.java
// Source: core/src/mindustry/logic/LExecutor.java
//! The wire reader and writer stay in TypeIO. The tags below only distinguish
//! Java containers that otherwise look identical in ECMAScript (e.g. byte[]
//! and int[]), including when the array has zero elements.
use super::{GameHost, HostError, HostValue, global_vars, number_arg, number_value};
use crate::{
    arc::math::{Vec2, geom::Point2},
    ctype::ContentType,
    io::type_io::Object,
    net::logic_media_calls::send_client_logic_data,
};

fn container(kind: &str, data: impl IntoIterator<Item = HostValue>) -> HostValue {
    HostValue::Array(vec![
        HostValue::String(kind.into()),
        HostValue::Array(data.into_iter().collect()),
    ])
}
fn point(point: Point2) -> HostValue {
    container(
        "Point2",
        [
            HostValue::Number(point.x.into()),
            HostValue::Number(point.y.into()),
        ],
    )
}
fn vector(vector: Vec2) -> HostValue {
    container(
        "Vec2",
        [
            HostValue::Number(vector.x.into()),
            HostValue::Number(vector.y.into()),
        ],
    )
}

impl GameHost<'_> {
    pub(in crate::modding) fn packet_value(
        world: &crate::core::World,
        object: &Object,
    ) -> HostValue {
        match object {
            Object::Null => HostValue::Null,
            Object::Integer(value) => HostValue::Number((*value).into()),
            Object::Long(value) => HostValue::Number(*value as f64),
            Object::Float(value) => HostValue::Number((*value).into()),
            Object::Double(value) => HostValue::Number(*value),
            Object::Boolean(value) => HostValue::Bool(*value),
            Object::String(text) => HostValue::String(text.clone()),
            Object::StringUtf16(units) => HostValue::Utf16(units.clone()),
            Object::Character(unit) => HostValue::Utf16(vec![*unit]),
            Object::Building(building) => Self::building_value(building),
            Object::BuildingBox(pos) => {
                container("BuildingBox", [HostValue::Number((*pos).into())])
            }
            Object::Unit(unit) => Self::unit_value(unit),
            Object::UnitBox(id) => container("UnitBox", [HostValue::Number((*id).into())]),
            Object::Team(id) => Self::team_value(*id),
            Object::Block(block) => Self::block_value(block),
            Object::Content(kind, id) => Self::world_content(world, *kind, *id),
            Object::UnitCommand(id) => Self::content(ContentType::UnitCommand, *id as i16),
            Object::LAccess(access) => global_vars::access(*access),
            Object::BlockTechNode(block) => container("TechNode", [Self::block_value(block)]),
            Object::TechNode(kind, id) => {
                container("TechNode", [Self::world_content(world, *kind, *id)])
            }
            Object::Point2(value) => point(*value),
            Object::Vec2(value) => vector(*value),
            Object::Point2Array(values) => container("Point2[]", values.iter().copied().map(point)),
            Object::Vec2Array(values) => container("Vec2[]", values.iter().copied().map(vector)),
            Object::Ints(values) => {
                container("int[]", values.iter().map(|&v| HostValue::Number(v.into())))
            }
            Object::IntSeq(values) => container(
                "IntSeq",
                values.iter().map(|&v| HostValue::Number(v.into())),
            ),
            Object::Bytes(bytes) => container(
                "byte[]",
                bytes.iter().map(|&v| HostValue::Number((v as i8).into())),
            ),
            Object::Booleans(values) => {
                container("boolean[]", values.iter().copied().map(HostValue::Bool))
            }
            Object::Objects(values) => container(
                "Object[]",
                values.iter().map(|value| Self::packet_value(world, value)),
            ),
        }
    }

    pub(super) fn packet_object(value: &HostValue) -> Result<Object, HostError> {
        use HostValue::{Array, Number};
        Ok(match value {
            HostValue::Null => Object::Null,
            HostValue::String(text) => Object::String(text.clone()),
            HostValue::Utf16(units) => Object::StringUtf16(units.clone()),
            HostValue::Bool(value) => Object::Boolean(*value),
            Number(value) => Object::Double(*value),
            HostValue::Object(handle) => match handle.class() {
                "mindustry.game.Team" => Object::Team(handle.team()?.id),
                "mindustry.gen.Unit" => Object::Unit(handle.unit()?.clone()),
                "mindustry.world.Building" => Object::Building(handle.building()?.clone()),
                "mindustry.logic.LAccess" => Object::LAccess(handle.access()?),
                "mindustry.world.Block" => Object::Block(handle.block()?.clone()),
                "arc.struct.Seq" | "mindustry.gen.Bullet" => Object::Null,
                _ => {
                    let (kind, id) = Self::parse_content(handle)?;
                    Object::Content(kind, id)
                }
            },
            Array(tagged) => {
                let [HostValue::String(kind), Array(values)] = tagged.as_slice() else {
                    return Err(HostError::new("Expected a typed logic packet value"));
                };
                let integers = || {
                    values
                        .iter()
                        .map(|v| number_value(v.clone()).map(|n| n as i32))
                        .collect::<Result<Vec<_>, _>>()
                };
                match kind.as_str() {
                    "BuildingBox" => Object::BuildingBox(number_arg(values, 0)? as i32),
                    "UnitBox" => Object::UnitBox(number_arg(values, 0)? as i32),
                    "TechNode" => match values.as_slice() {
                        [HostValue::Object(content)]
                            if content.class() == "mindustry.world.Block" =>
                        {
                            Object::BlockTechNode(content.block()?.clone())
                        }
                        [HostValue::Object(content)] => {
                            let (kind, id) = Self::parse_content(content)?;
                            Object::TechNode(kind, id)
                        }
                        _ => return Err(HostError::new("Expected TechNode content")),
                    },
                    "Point2" => Object::Point2(Point2::new(
                        number_arg(values, 0)? as i32,
                        number_arg(values, 1)? as i32,
                    )),
                    "Vec2" => Object::Vec2(Vec2::new(
                        number_arg(values, 0)? as f32,
                        number_arg(values, 1)? as f32,
                    )),
                    "int[]" => Object::Ints(integers()?),
                    "IntSeq" => Object::IntSeq(integers()?),
                    "byte[]" => Object::Bytes(integers()?.into_iter().map(|v| v as u8).collect()),
                    "boolean[]" => Object::Booleans(
                        values
                            .iter()
                            .cloned()
                            .map(super::bool_value)
                            .collect::<Result<_, _>>()?,
                    ),
                    "Point2[]" => Object::Point2Array(
                        values
                            .iter()
                            .map(|v| match Self::packet_object(v)? {
                                Object::Point2(point) => Ok(point),
                                _ => Err(HostError::new("Expected Point2")),
                            })
                            .collect::<Result<_, _>>()?,
                    ),
                    "Vec2[]" => Object::Vec2Array(
                        values
                            .iter()
                            .map(|v| match Self::packet_object(v)? {
                                Object::Vec2(vector) => Ok(vector),
                                _ => Err(HostError::new("Expected Vec2")),
                            })
                            .collect::<Result<_, _>>()?,
                    ),
                    "Object[]" => Object::Objects(
                        values
                            .iter()
                            .map(Self::packet_object)
                            .collect::<Result<_, _>>()?,
                    ),
                    _ => {
                        return Err(HostError::new(format!(
                            "Unknown logic packet container '{kind}'"
                        )));
                    }
                }
            }
            _ => return Err(HostError::new("Expected a value supported by TypeIO")),
        })
    }

    pub(super) fn send_logic_data(
        &mut self,
        reliable: bool,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let [channel, value] = args else {
            return Err(HostError::new("Expected a channel and logic data"));
        };
        let channel = match channel {
            HostValue::Null => None,
            HostValue::String(channel) => Some(channel.as_str()),
            _ => return Err(HostError::new("Expected a channel name")),
        };
        let object = Self::packet_object(value)?;
        if let Some(net) = self.net.as_deref_mut() {
            send_client_logic_data(
                &self.logic.world,
                &self.logic.units,
                net,
                channel,
                &object,
                reliable,
            )
            .map_err(|error| HostError::new(error.to_string()))?;
        }
        Ok(HostValue::Undefined)
    }
}
