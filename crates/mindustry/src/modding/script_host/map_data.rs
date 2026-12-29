// Source: core/src/mindustry/mod/DataManager.java
// Source: core/src/mindustry/mod/data/{DataAsset,PatchAsset}.java
use super::{
    HostError, HostHandle, HostReference, HostValue, save_events::AssetRef, team_data::seq,
};
use crate::modding::{
    data::{Asset, DataAssetType},
    data_manager::{AssetSession, DataManagerHandle},
};
use std::{rc::Rc, sync::Arc};

#[derive(Clone, Debug)]
pub(super) struct Batch {
    owner: DataManagerHandle,
    session: AssetSession,
}

impl Batch {
    pub(super) fn incoming(owner: &DataManagerHandle) -> Self {
        Self {
            owner: owner.clone(),
            session: owner.borrow().loading_session.clone(),
        }
    }

    fn current(owner: &DataManagerHandle) -> Self {
        Self {
            owner: owner.clone(),
            session: owner.borrow().asset_session.clone(),
        }
    }

    fn with<R>(&self, read: impl FnOnce(&[Asset]) -> R) -> R {
        match &self.session.borrow().detached {
            Some(assets) => read(assets),
            None => read(&self.owner.borrow().assets),
        }
    }

    pub(super) fn with_asset<R>(
        &self,
        identity: &Arc<()>,
        action: impl FnOnce(&mut Asset) -> Result<R, HostError>,
    ) -> Result<R, HostError> {
        let mut view = self.session.borrow_mut();
        let view = &mut *view;
        let mut manager;
        let assets = match &mut view.detached {
            Some(assets) => assets,
            None => {
                manager = self.owner.borrow_mut();
                &mut manager.assets
            }
        };
        let asset = assets
            .iter_mut()
            .chain(view.removed.iter_mut())
            .find(|asset| Arc::ptr_eq(&asset.base().identity, identity))
            .ok_or_else(|| HostError::new("DataAsset not in this map"))?;
        action(asset)
    }
}

#[derive(Clone, Debug)]
pub(super) enum MapData {
    Manager(DataManagerHandle),
    Assets(Batch, DataAssetType),
    Warnings(AssetRef),
}

impl MapData {
    pub(super) fn manager(owner: &DataManagerHandle) -> HostValue {
        HostHandle::new(
            "mindustry.mod.DataManager",
            format!("map-data:{:p}", Rc::as_ptr(owner)),
        )
        .retaining(HostReference::MapData(Self::Manager(owner.clone())))
    }

    pub(super) fn warnings(asset: &AssetRef) -> HostValue {
        HostHandle::new(
            "arc.struct.Seq",
            format!("map-warnings:{:p}", Arc::as_ptr(&asset.identity)),
        )
        .retaining(HostReference::MapData(Self::Warnings(asset.clone())))
    }

    pub(super) fn member(&self, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        match self {
            Self::Manager(owner) => {
                let kind = match (name, args) {
                    ("getPatches", []) => DataAssetType::Patch,
                    ("getContent", []) => DataAssetType::Content,
                    ("getImages", []) => DataAssetType::Image,
                    ("getSounds", []) => DataAssetType::Sound,
                    ("getMusic", []) => DataAssetType::Music,
                    ("getBundles", []) => DataAssetType::Bundle,
                    ("getAssets", [HostValue::Object(kind)]) => {
                        super::save_events::asset_kind(kind)?
                    }
                    ("hasExternalAssets", []) => {
                        return Ok(HostValue::Bool(owner.borrow().has_external_assets()));
                    }
                    _ => return Err(HostError::new(format!("Unknown DataManager.{name}"))),
                };
                let batch = Batch::current(owner);
                Ok(HostHandle::new(
                    "arc.struct.Seq",
                    format!("map-assets:{:p}:{kind:?}", Rc::as_ptr(&batch.session)),
                )
                .retaining(HostReference::MapData(Self::Assets(batch, kind))))
            }
            Self::Assets(batch, kind) => batch.with(|assets| {
                let values = assets
                    .iter()
                    .filter(|a| a.base().asset_type == *kind)
                    .collect::<Vec<_>>();
                seq(
                    &values,
                    true,
                    |asset| AssetRef::installed(asset, batch.clone()).value(),
                    name,
                    args,
                )
            }),
            Self::Warnings(asset) => asset.with(|asset| {
                let Asset::Patch(patch) = asset else {
                    unreachable!()
                };
                seq(
                    &patch.warnings,
                    true,
                    |line| HostValue::String(line.clone()),
                    name,
                    args,
                )
            }),
        }
    }
}
