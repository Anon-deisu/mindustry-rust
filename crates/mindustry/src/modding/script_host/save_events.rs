// Source: core/src/mindustry/game/EventType.java
// Source: core/src/mindustry/io/SaveIO.java and SaveVersion.java
// Source: core/src/mindustry/mod/data/DataAsset.java, PatchAsset.java and ContentAsset.java
use super::{
    GameEvent, GameHost, HostCallback, HostError, HostEvent, HostEventHub, HostHandle,
    HostReference, HostValue, Subscription,
    bool_value, content_type_arg, map_data::{Batch, MapData}, string_value,
};
use crate::{
    core::{Logic, logic::LogicEvent, runtime_context::RuntimeServices},
    modding::data::{Asset, ContentAsset, DataAssetType, PatchAsset},
};
use std::{cell::RefCell, io, rc::Rc, sync::Arc};

impl Logic {
    fn dispatch_save_event(
        &mut self,
        services: &mut RuntimeServices<'_>,
        event: HostEvent,
    ) -> io::Result<()> {
        self.queue_script_event(LogicEvent::Simulation(event));
        self.flush_script_events(services)
    }

    pub(crate) fn dispatch_world_load(&mut self, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        self.dispatch_save_event(services, GameEvent::host("WorldLoadEvent", []))?;
        services.net_server.fire_java_event(services.net, self, "WorldLoadEvent")
    }

    pub fn dispatch_save_write(&mut self, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        self.dispatch_save_event(services, GameEvent::host("SaveWriteEvent", []))?;
        services.net_server.fire_java_event(services.net, self, "SaveWriteEvent")
    }

    pub fn dispatch_save_load(
        &mut self,
        services: &mut RuntimeServices<'_>,
        is_map: bool,
    ) -> io::Result<()> {
        self.dispatch_save_event(
            services,
            GameEvent::host("SaveLoadEvent", [("isMap", HostValue::Bool(is_map))]),
        )?;
        services.net_server.fire_java_save_load(services.net, self, is_map)
    }

    pub(crate) fn dispatch_rules_load(
        &mut self,
        services: &mut RuntimeServices<'_>,
        from_save: bool,
    ) -> io::Result<()> {
        self.dispatch_save_event(
            services,
            GameEvent::host("RulesLoadEvent", [
                ("rules", GameHost::handle("mindustry.game.Rules", "singleton:Rules")),
                ("fromSave", HostValue::Bool(from_save)),
            ]),
        )
    }

    pub(crate) fn dispatch_data_patch_load(
        &mut self,
        services: &mut RuntimeServices<'_>,
        assets: &mut Vec<Asset>,
    ) -> io::Result<()> {
        let Some(scripts) = services.script_runtime.as_deref() else {
            return Ok(());
        };
        let hub = scripts.event_hub();
        if !hub.subscriptions.borrow().iter().any(|listener| {
            listener.trigger.is_none()
                && listener.class.as_deref().is_none_or(|name| name == "DataPatchLoadEvent")
        }) {
            return Ok(());
        }
        // Move the incoming list into a Seq for all listeners. Removal, replacement,
        // and field writes must precede both DataManager.load and the content header.
        let seq = Assets(Rc::new(RefCell::new(assets.drain(..).map(AssetRef::new).collect())));
        let value = HostHandle::new("arc.struct.Seq", format!("save-assets:{:p}", Rc::as_ptr(&seq.0)))
            .retaining(HostReference::SaveAssets(seq.clone()));
        self.dispatch_save_event(services, GameEvent::host("DataPatchLoadEvent", [("assets", value)]))?;
        let batch = Batch::incoming(&self.state.data);
        for asset in seq.0.borrow().iter() {
            let installed = asset.install(&batch, assets).map_err(io::Error::other)?;
            assets.push(installed);
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub(super) struct Assets(Rc<RefCell<Vec<AssetRef>>>);

#[derive(Clone, Debug)]
pub(super) struct AssetRef {
    pub(super) identity: Arc<()>,
    kind: DataAssetType,
    source: Rc<RefCell<Source>>,
}

#[derive(Debug)]
enum Source {
    Local(Asset),
    Installed(Batch),
}

// Source: server/src/mindustry/server/ServerControl.java (DataPatchLoadEvent)
// This listener must share both its position and the same mutable Seq with
// mod scripts loaded before setup and console listeners registered after it.
#[derive(Clone, Debug, Default)]
pub struct AssetOverrides(Rc<RefCell<Vec<AssetRef>>>);

impl AssetOverrides {
    pub fn register(&self, hub: &HostEventHub) {
        hub.subscriptions.borrow_mut().push(Subscription {
            class: Some("DataPatchLoadEvent".into()),
            trigger: None,
            callback: HostCallback::AssetOverrides(self.clone()),
        });
    }

    pub fn replace(&self, assets: Vec<Asset>) {
        self.0.replace(assets.into_iter().map(AssetRef::new).collect());
    }

    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }

    pub(super) fn apply(&self, payload: &HostValue) -> Result<(), HostError> {
        let HostValue::Object(HostHandle {
            reference: Some(HostReference::GameEvent(event)), ..
        }) = payload else {
            return Err(HostError::new("Expected DataPatchLoadEvent"));
        };
        let HostValue::Object(HostHandle {
            reference: Some(HostReference::SaveAssets(assets)), ..
        }) = event.field("assets")? else {
            return Err(HostError::new("Expected DataPatchLoadEvent.assets"));
        };
        let mut assets = assets.0.borrow_mut();
        for asset in self.0.borrow().iter() {
            let path = asset.with(|a| Ok(a.base().path.clone()))?;
            let mut index = None;
            for (i, entry) in assets.iter().enumerate() {
                if entry.kind == asset.kind && entry.with(|a| {
                    Ok(crate::arc::util::strings::equals_ignore_case(&a.base().path, &path))
                })? {
                    index = Some(i);
                    break;
                }
            }
            if let Some(index) = index {
                assets[index] = asset.clone();
            } else {
                assets.push(asset.clone());
            }
        }
        Ok(())
    }
}

impl Assets {
    pub(super) fn field(&self, name: &str) -> Result<HostValue, HostError> {
        match name {
            "size" => Ok(HostValue::Number(self.0.borrow().len() as f64)),
            "ordered" => Ok(HostValue::Bool(true)),
            _ => Err(HostError::new(format!("Unknown Seq field '{name}'"))),
        }
    }

    pub(super) fn call(
        &self,
        object: &HostHandle,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::{Array, Bool, Number, Object, Undefined};
        let mut seq = self.0.borrow_mut();
        let size = seq.len();
        let index = |n: f64| {
            let i = n as i32;
            if i < 0 || i as usize >= size {
                Err(HostError::new(format!("Seq index {i} out of bounds")))
            } else {
                Ok(i as usize)
            }
        };
        let empty = || HostError::new("Seq is empty.");
        Ok(match (name, args) {
            ("get", [Number(i)]) => seq[index(*i)?].value(),
            ("first", []) => seq.first().ok_or_else(empty)?.value(),
            ("peek", []) => seq.last().ok_or_else(empty)?.value(),
            ("pop", []) => seq.pop().ok_or_else(empty)?.value(),
            ("isEmpty", []) => Bool(seq.is_empty()),
            ("any", []) => Bool(!seq.is_empty()),
            ("toArray", []) => Array(seq.iter().map(AssetRef::value).collect()),
            ("set", [Number(i), asset]) => {
                seq[index(*i)?] = AssetRef::from_value(asset)?;
                Undefined
            }
            ("set", [Array(values)]) => {
                *seq = values.iter().map(AssetRef::from_value).collect::<Result<_, _>>()?;
                Undefined
            }
            ("add" | "addAll", values) => {
                let values = match values {
                    [Array(values)] => values.as_slice(),
                    _ => values,
                };
                for asset in values {
                    seq.push(AssetRef::from_value(asset)?);
                }
                Object(object.clone())
            }
            ("remove", [Number(i)]) => seq.remove(index(*i)?).value(),
            ("remove", [asset] | [asset, Bool(_)]) => {
                let asset = AssetRef::from_value(asset)?;
                let i = seq.iter().position(|entry| Arc::ptr_eq(&entry.identity, &asset.identity));
                if let Some(i) = i {
                    seq.remove(i);
                }
                Bool(i.is_some())
            }
            ("clear", []) => {
                seq.clear();
                Object(object.clone())
            }
            _ => return Err(HostError::new(format!("No matching Seq.{name} overload"))),
        })
    }
}

impl AssetRef {
    fn new(asset: Asset) -> Self {
        Self {
            identity: asset.base().identity.clone(),
            kind: asset.base().asset_type,
            source: Rc::new(RefCell::new(Source::Local(asset))),
        }
    }
    pub(super) fn installed(asset: &Asset, batch: Batch) -> Self {
        Self {
            identity: asset.base().identity.clone(),
            kind: asset.base().asset_type,
            source: Rc::new(RefCell::new(Source::Installed(batch))),
        }
    }
    fn install(&self, batch: &Batch, assets: &[Asset]) -> Result<Asset, HostError> {
        match self.source.replace(Source::Installed(batch.clone())) {
            Source::Local(asset) => Ok(asset),
            Source::Installed(previous) => match assets.iter().find(|a| Arc::ptr_eq(&a.base().identity, &self.identity)) {
                Some(earlier) => Ok(earlier.clone()),
                None => previous.with_asset(&self.identity, |asset| Ok(asset.clone())),
            }
        }
    }
    pub(super) fn with<R>(
        &self,
        action: impl FnOnce(&mut Asset) -> Result<R, HostError>,
    ) -> Result<R, HostError> {
        match &mut *self.source.borrow_mut() {
            Source::Local(asset) => action(asset),
            Source::Installed(batch) => batch.with_asset(&self.identity, action),
        }
    }
    fn from_value(value: &HostValue) -> Result<Self, HostError> {
        match value {
            HostValue::Object(HostHandle { reference: Some(HostReference::DataAsset(asset)), .. }) => Ok(asset.clone()),
            _ => Err(HostError::new("Expected DataAsset")),
        }
    }
    pub(super) fn value(&self) -> HostValue {
        let kind = self.kind;
        HostHandle::new(
            format!("mindustry.mod.data.{kind:?}Asset"),
            format!("dataasset:{:p}", Arc::as_ptr(&self.identity)),
        ).retaining(HostReference::DataAsset(self.clone()))
    }
    pub(super) fn field(&self, name: &str) -> Result<HostValue, HostError> {
        self.with(|asset| Ok(match (name, &*asset) {
            ("path", _) => HostValue::String(asset.base().path.clone()),
            ("name", _) => HostValue::String(asset.base().name.clone()),
            ("stringHash", _) => asset.base().string_hash.clone().map_or(HostValue::Null, HostValue::String),
            ("patch", Asset::Patch(asset)) => HostValue::String(asset.patch.clone()),
            ("error", Asset::Patch(asset)) => HostValue::Bool(asset.error),
            ("warnings", Asset::Patch(_)) => MapData::warnings(self),
            ("type", Asset::Content(asset)) => GameHost::content_type(asset.content_type),
            ("data", Asset::Content(asset)) => HostValue::String(asset.data.clone()),
            ("errored", Asset::Content(asset)) => HostValue::Bool(asset.errored),
            _ => return Err(HostError::new(format!("Unknown DataAsset field '{name}'"))),
        }))
    }
    pub(super) fn set(&self, name: &str, value: HostValue) -> Result<(), HostError> {
        self.with(|asset| {
            match (name, asset) {
                ("path", asset) => asset.base_mut().path = string_value(value)?,
                ("name", asset) => asset.base_mut().name = string_value(value)?,
                ("patch", Asset::Patch(asset)) => asset.patch = string_value(value)?,
                ("error", Asset::Patch(asset)) => asset.error = bool_value(value)?,
                ("type", Asset::Content(asset)) => asset.content_type = content_type_arg(&[value], 0)?,
                ("data", Asset::Content(asset)) => asset.data = string_value(value)?,
                ("errored", Asset::Content(asset)) => asset.errored = bool_value(value)?,
                _ => return Err(HostError::new(format!("Unknown DataAsset field '{name}'"))),
            }
            Ok(())
        })
    }
    pub(super) fn call(&self, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        self.with(|asset| Ok(match (name, args) {
            ("setPath", [HostValue::String(path)]) => {
                asset.base_mut().set_path(path);
                HostValue::Undefined
            }
            ("getType", []) => type_value(asset.base().asset_type),
            ("getFullPath", []) => HostValue::String(asset.full_path()),
            ("isAlwaysEmbedded", []) => HostValue::Bool(asset.base().is_always_embedded()),
            ("getData", []) => {
                let bytes = match &*asset {
                    Asset::Patch(patch) => patch.data(),
                    Asset::Content(content) => content.data(),
                    _ => return Err(HostError::new("Not implemented")),
                };
                HostValue::Array(bytes.iter().map(|byte| HostValue::Number(*byte as i8 as f64)).collect())
            }
            _ => return Err(HostError::new(format!("No matching DataAsset.{name} overload"))),
        }))
    }
}

fn type_value(kind: DataAssetType) -> HostValue {
    GameHost::handle("mindustry.mod.data.DataAssetType", format!("dataassettype:{}", kind.name()))
}
fn kind(name: &str) -> Result<DataAssetType, HostError> {
    DataAssetType::ALL.into_iter().find(|kind| kind.name() == name)
        .ok_or_else(|| HostError::new(format!("Unknown DataAssetType '{name}'")))
}
pub(super) fn asset_kind(handle: &HostHandle) -> Result<DataAssetType, HostError> {
    kind(handle.key().strip_prefix("dataassettype:").ok_or_else(|| HostError::new("Expected DataAssetType"))?)
}
pub(super) fn asset_type(name: &str) -> Result<HostValue, HostError> {
    if name == "all" {
        return Ok(HostValue::Array(DataAssetType::ALL.map(type_value).into()));
    }
    Ok(type_value(kind(name)?))
}
pub(super) fn type_field(key: &str, name: &str) -> Result<HostValue, HostError> {
    let kind = kind(key.strip_prefix("dataassettype:").unwrap())?;
    Ok(match name {
        "folder" => HostValue::String(kind.folder().to_owned()),
        "embedded" => HostValue::Bool(kind.embedded()),
        "extensions" => HostValue::Array(kind.extensions().iter().map(|s| HostValue::String((*s).to_owned())).collect()),
        _ => return Err(HostError::new(format!("Unknown DataAssetType field '{name}'"))),
    })
}
pub(super) fn type_method(host: &GameHost<'_>, key: &str, name: &str) -> Result<HostValue, HostError> {
    let kind = kind(key.strip_prefix("dataassettype:").unwrap())?;
    Ok(match name {
        "name" | "toString" => HostValue::String(kind.name().to_owned()),
        "ordinal" => HostValue::Number(kind as u8 as f64),
        "create" => AssetRef::new(kind.create()).value(),
        "localized" => HostValue::String(kind.localized(|key| host.bundle.format(key, &[]))),
        _ => return Err(HostError::new(format!("Unknown DataAssetType method '{name}'"))),
    })
}
pub(super) fn create_asset(name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
    let asset = match (name, args) {
        ("PatchAsset", [HostValue::String(patch)]) => Asset::Patch(PatchAsset::new(patch.clone(), crate::service::random_uuid)),
        ("ContentAsset", []) => Asset::Content(ContentAsset::default()),
        ("ContentAsset", [HostValue::String(path), _, HostValue::String(data)]) => {
            Asset::Content(ContentAsset::new(path, content_type_arg(args, 1)?, data.clone()))
        }
        ("values", []) => return Ok(HostValue::Array(DataAssetType::ALL.map(type_value).into())),
        ("valueOf", [HostValue::String(name)]) => return Ok(type_value(kind(name)?)),
        _ => return Err(HostError::new(format!("No matching DataAssetType.{name} overload"))),
    };
    Ok(AssetRef::new(asset).value())
}
