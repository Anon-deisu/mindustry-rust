// Source: core/src/mindustry/world/Tile.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java
use crate::JavaHost;
use jni::{
    JNIEnv,
    errors::Result,
    objects::{GlobalRef, JObject, WeakRef},
};
use std::collections::HashMap;

pub struct BlockRef {
    pub id: i16,
    pub name: String,
    pub size: i32,
    pub health: i32,
    pub offset: f32,
}

pub struct TileRef {
    pub identity: u64,
    pub x: i16,
    pub y: i16,
    pub index: i32,
    pub data: i8,
    pub floor_data: i8,
    pub overlay_data: i8,
    pub extra_data: i32,
    pub floor_id: i16,
    pub overlay_id: i16,
    pub world_x: f32,
    pub world_y: f32,
    pub draw_x: f32,
    pub draw_y: f32,
    pub block: BlockRef,
    pub build_identity: Option<u64>,
}

pub struct BuildingRef {
    pub identity: u64,
    pub id: i32,
    pub team: i32,
    pub rotation: i32,
    pub pos: i32,
    pub x: f32,
    pub y: f32,
    pub health: f32,
    pub max_health: f32,
    pub efficiency: f32,
    pub dead: bool,
    pub enabled: bool,
    pub added: bool,
    pub block: BlockRef,
    pub tile: Option<TileRef>,
}

impl JavaHost {
    fn receiver(
        &self,
        env: &mut JNIEnv,
        cache: &mut HashMap<u64, WeakRef>,
        identity: u64,
        class: &str,
    ) -> Result<GlobalRef> {
        if let Some(reference) = cache.get(&identity)
            && let Some(object) = reference.upgrade_global(env)?
        {
            return Ok(object);
        }
        let class = self.api_class(env, class)?;
        let object = env.new_object(&class, "()V", &[])?;
        cache.insert(identity, env.new_weak_ref(&object)?.unwrap());
        env.new_global_ref(object)
    }

    pub(super) fn block(&self, env: &mut JNIEnv, data: &BlockRef) -> Result<GlobalRef> {
        if let Some(object) = self.content_refs.borrow().lookup(1, data.id) {
            return Ok(object);
        }
        let class = self.api_class(env, "mindustry.world.Block")?;
        let name = env.new_string(&data.name)?;
        let value = env.new_object(
            &class,
            "(Ljava/lang/String;S)V",
            &[(&name).into(), data.id.into()],
        )?;
        env.set_field(&value, "size", "I", data.size.into())?;
        env.set_field(&value, "health", "I", data.health.into())?;
        env.set_field(&value, "offset", "F", data.offset.into())?;
        let object = env.new_global_ref(value)?;
        self.content_refs
            .borrow_mut()
            .bind(1, data.id, object.clone());
        Ok(object)
    }

    fn tile_fields(&self, env: &mut JNIEnv, data: &TileRef) -> Result<GlobalRef> {
        let tile = self.receiver(
            env,
            &mut self.entities.borrow_mut().tiles,
            data.identity,
            "mindustry.world.Tile",
        )?;
        let block = self.block(env, &data.block)?;
        env.set_field(
            &tile,
            "block",
            "Lmindustry/world/Block;",
            block.as_obj().into(),
        )?;
        for (key, value) in [
            ("x", data.x),
            ("y", data.y),
            ("floorId", data.floor_id),
            ("overlayId", data.overlay_id),
        ] {
            env.set_field(&tile, key, "S", value.into())?;
        }
        for (key, value) in [
            ("data", data.data),
            ("floorData", data.floor_data),
            ("overlayData", data.overlay_data),
        ] {
            env.set_field(&tile, key, "B", value.into())?;
        }
        env.set_field(&tile, "index", "I", data.index.into())?;
        env.set_field(&tile, "extraData", "I", data.extra_data.into())?;
        for (key, value) in [
            ("worldX", data.world_x),
            ("worldY", data.world_y),
            ("drawX", data.draw_x),
            ("drawY", data.draw_y),
        ] {
            env.set_field(&tile, key, "F", value.into())?;
        }
        Ok(tile)
    }

    pub(crate) fn tile(
        &self,
        env: &mut JNIEnv,
        data: &TileRef,
        build: Option<&BuildingRef>,
    ) -> Result<GlobalRef> {
        let tile = self.tile_fields(env, data)?;
        let build = build
            .map(|building| self.building(env, building))
            .transpose()?;
        let null = JObject::null();
        env.set_field(
            &tile,
            "build",
            "Lmindustry/gen/Building;",
            build.as_ref().map_or(&null, GlobalRef::as_obj).into(),
        )?;
        Ok(tile)
    }

    pub(crate) fn building(&self, env: &mut JNIEnv, data: &BuildingRef) -> Result<GlobalRef> {
        let build = self.receiver(
            env,
            &mut self.entities.borrow_mut().buildings,
            data.identity,
            "mindustry.gen.Building",
        )?;
        let team = self.team(env, data.team)?;
        let block = self.block(env, &data.block)?;
        env.set_field(
            &build,
            "team",
            "Lmindustry/game/Team;",
            team.as_obj().into(),
        )?;
        env.set_field(
            &build,
            "block",
            "Lmindustry/world/Block;",
            block.as_obj().into(),
        )?;
        let null = JObject::null();
        let tile = data
            .tile
            .as_ref()
            .map(|source| -> Result<GlobalRef> {
                let tile = self.tile_fields(env, source)?;
                // Detached payloads retain their old Tile, but are no longer its building.
                if source.build_identity == Some(data.identity) {
                    env.set_field(
                        &tile,
                        "build",
                        "Lmindustry/gen/Building;",
                        build.as_obj().into(),
                    )?;
                } else if source.build_identity.is_none() {
                    env.set_field(&tile, "build", "Lmindustry/gen/Building;", (&null).into())?;
                }
                Ok(tile)
            })
            .transpose()?;
        env.set_field(
            &build,
            "tile",
            "Lmindustry/world/Tile;",
            tile.as_ref().map_or(&null, GlobalRef::as_obj).into(),
        )?;
        for (key, value) in [
            ("id", data.id),
            ("rotation", data.rotation),
            ("position", data.pos),
        ] {
            env.set_field(&build, key, "I", value.into())?;
        }
        for (key, value) in [
            ("x", data.x),
            ("y", data.y),
            ("health", data.health),
            ("maxHealth", data.max_health),
            ("efficiency", data.efficiency),
        ] {
            env.set_field(&build, key, "F", value.into())?;
        }
        for (key, value) in [
            ("dead", data.dead),
            ("added", data.added),
            ("enabled", data.enabled),
        ] {
            env.set_field(&build, key, "Z", value.into())?;
        }
        Ok(build)
    }
}
