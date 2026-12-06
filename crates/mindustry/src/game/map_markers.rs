// Source: core/src/mindustry/game/MapMarkers.java
use super::objective_markers::{ObjectiveMarker, enabled};
use crate::arc::structs::int_map::IntMap;
use crate::io::{
    data::{Reads, Writes},
    ubjson,
};
use crate::{TilePosition, content::ContentRegistry, logic::LMarkerControl, world::{BlockStore, BuildingRef}};
use serde::{Serialize, Serializer, ser::SerializeMap};
use serde_json::{Map, Value};
use std::io::{self, Read, Write};

#[derive(Clone, Copy, Debug)]
pub enum MarkerChannel {
    World,
    Minimap,
    Light,
}
impl MarkerChannel {
    fn index(self, marker: &ObjectiveMarker) -> i32 {
        match self {
            Self::World => marker.common.world,
            Self::Minimap => marker.common.minimap,
            Self::Light => marker.common.light,
        }
    }
    fn set(self, marker: &mut ObjectiveMarker, index: i32) {
        match self {
            Self::World => marker.common.world = index,
            Self::Minimap => marker.common.minimap = index,
            Self::Light => marker.common.light = index,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct MapMarkers {
    map: IntMap<ObjectiveMarker>,
    pub world_markers: Vec<i32>,
    pub map_markers: Vec<i32>,
    pub light_markers: Vec<i32>,
}
impl MapMarkers {
    pub fn clear(&mut self) {
        self.map.clear();
        self.world_markers.clear();
        self.map_markers.clear();
        self.light_markers.clear();
    }
    pub fn get(&self, id: i32) -> Option<&ObjectiveMarker> {
        self.map.get(&id)
    }
    pub fn get_mut(&mut self, id: i32) -> Option<&mut ObjectiveMarker> {
        self.map.get_mut(&id)
    }
    pub fn has(&self, id: i32) -> bool {
        self.map.contains_key(&id)
    }
    pub fn size(&self) -> usize {
        self.map.len()
    }
    pub fn add(&mut self, id: i32, marker: ObjectiveMarker) {
        let previous = self.map.insert(id, marker);
        for channel in [
            MarkerChannel::World,
            MarkerChannel::Minimap,
            MarkerChannel::Light,
        ] {
            let current_index = channel.index(&self.map[&id]);
            let previous_index = previous.as_ref().map_or(-1, |marker| channel.index(marker));
            if previous_index != -1 {
                if current_index != -1 {
                    channel.set(self.map.get_mut(&id).unwrap(), previous_index);
                    self.list_mut(channel)[previous_index as usize] = id;
                } else {
                    self.remove_slot(channel, previous_index as usize);
                }
            } else if current_index != -1 {
                let index = self.list_mut(channel).len() as i32;
                channel.set(self.map.get_mut(&id).unwrap(), index);
                self.list_mut(channel).push(id);
            }
        }
    }
    pub fn remove(&mut self, id: i32) {
        if let Some(previous) = self.map.remove(&id) {
            for channel in [
                MarkerChannel::World,
                MarkerChannel::Minimap,
                MarkerChannel::Light,
            ] {
                let index = channel.index(&previous);
                if index != -1 {
                    self.remove_slot(channel, index as usize);
                }
            }
        }
    }
    pub fn set_visible(&mut self, id: i32, channel: MarkerChannel, visible: bool) {
        let index = channel.index(&self.map[&id]);
        if (index != -1) == visible {
            return;
        }
        if visible {
            let index = self.list_mut(channel).len();
            channel.set(self.map.get_mut(&id).unwrap(), index as i32);
            self.list_mut(channel).push(id);
        } else {
            self.remove_slot(channel, index as usize);
            channel.set(self.map.get_mut(&id).unwrap(), -1);
        }
    }
    pub fn control(&mut self, id: i32, control: LMarkerControl, p1: f64, p2: f64, p3: f64) {
        if !p1.is_nan() {
            let channel = match control {
                LMarkerControl::World => Some(MarkerChannel::World),
                LMarkerControl::Minimap => Some(MarkerChannel::Minimap),
                LMarkerControl::Light => Some(MarkerChannel::Light),
                _ => None,
            };
            if let Some(channel) = channel {
                self.set_visible(id, channel, enabled(p1));
            }
        }
        self.map.get_mut(&id).unwrap().control(control, p1, p2, p3);
    }
    fn list_mut(&mut self, channel: MarkerChannel) -> &mut Vec<i32> {
        match channel {
            MarkerChannel::World => &mut self.world_markers,
            MarkerChannel::Minimap => &mut self.map_markers,
            MarkerChannel::Light => &mut self.light_markers,
        }
    }
    fn remove_slot(&mut self, channel: MarkerChannel, index: usize) {
        let list = self.list_mut(channel);
        list.swap_remove(index);
        if let Some(&moved) = list.get(index) {
            channel.set(self.map.get_mut(&moved).unwrap(), index as i32);
        }
    }
    pub fn to_json(&self, registry: &ContentRegistry, blocks: &BlockStore, position: &dyn Fn(&BuildingRef) -> TilePosition) -> Result<Value, String> {
        let mut object = Map::new();
        for (&id, marker) in &self.map {
            object.insert(id.to_string(), marker.to_json(registry, blocks, position)?);
        }
        Ok(Value::Object(object))
    }
    pub fn from_json(value: &Value, registry: &ContentRegistry, binding: &dyn Fn(TilePosition) -> Option<BuildingRef>, textures: crate::graphics::objective_marker_renderer::MarkerReadTextures<'_>) -> Result<Self, String> {
        let object = value.as_object().ok_or("MapMarkers must be an object")?;
        let mut markers = Self::default();
        for (id, value) in object {
            markers.map.insert(
                id.parse::<i32>().map_err(|e| e.to_string())?,
                ObjectiveMarker::from_json(value, registry, binding, textures)?,
            );
        }
        markers.rebuild_channels();
        Ok(markers)
    }
    pub fn write<W: Write>(
        &self,
        output: &mut Writes<W>,
        registry: &ContentRegistry,
        blocks: &BlockStore,
        position: &dyn Fn(&BuildingRef) -> TilePosition,
    ) -> io::Result<()> {
        ubjson::write_serialized(
            output,
            &SerializedMarkers {
                markers: self,
                registry,
                blocks,
                position,
            },
        )
    }
    pub fn read<R: Read>(input: &mut Reads<R>, registry: &ContentRegistry, binding: &dyn Fn(TilePosition) -> Option<BuildingRef>, textures: crate::graphics::objective_marker_renderer::MarkerReadTextures<'_>) -> io::Result<Self> {
        let ubjson::UbjsonValue::Object(values) = ubjson::read_value(input)? else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "MapMarkers must be an object",
            ));
        };
        let mut markers = Self::default();
        for (id, value) in values {
            let id = id
                .parse::<i32>()
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
            let marker = ObjectiveMarker::from_ubjson(value, registry, binding, textures)
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
            markers.map.insert(id, marker);
        }
        markers.rebuild_channels();
        Ok(markers)
    }
    fn rebuild_channels(&mut self) {
        self.world_markers.clear();
        self.map_markers.clear();
        self.light_markers.clear();
        for (&id, marker) in self.map.iter_mut() {
            if marker.common.world != -1 {
                marker.common.world = self.world_markers.len() as i32;
                self.world_markers.push(id);
            }
            if marker.common.minimap != -1 {
                marker.common.minimap = self.map_markers.len() as i32;
                self.map_markers.push(id);
            }
            if marker.common.light != -1 {
                marker.common.light = self.light_markers.len() as i32;
                self.light_markers.push(id);
            }
        }
    }
}

struct SerializedMarkers<'a> {
    markers: &'a MapMarkers,
    registry: &'a ContentRegistry,
    blocks: &'a BlockStore,
    position: &'a dyn Fn(&BuildingRef) -> TilePosition,
}
impl Serialize for SerializedMarkers<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.markers.map.len()))?;
        for (id, marker) in &self.markers.map {
            let marker = marker
                .serialized(self.registry, self.blocks, self.position)
                .map_err(serde::ser::Error::custom)?;
            map.serialize_entry(&id.to_string(), &marker)?;
        }
        map.end()
    }
}
