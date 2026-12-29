// Source: core/src/mindustry/editor/data/MapAudioView.java
//! Map editor previews use the application's registered Sound/Music objects.
use crate::audio_backend::MapAudioSource;
use mindustry::{
    editor::map_assets_dialog::{MapAssetKey, MapAudioView},
    modding::data::DataAssetType,
};
use std::io;

#[derive(Default)]
pub struct MapAssetAudioState {
    // Sound and Music have separate MapAudioView instances in the source UI.
    last_playing: [Option<MapAudioSource>; 2],
    current: Option<DataAssetType>,
}

impl MapAssetAudioState {
    fn index(kind: DataAssetType) -> usize {
        match kind {
            DataAssetType::Sound => 0,
            DataAssetType::Music => 1,
            _ => unreachable!("only sound/music views own an audio preview"),
        }
    }
    fn last(&self, kind: DataAssetType) -> Option<MapAudioSource> {
        self.last_playing[Self::index(kind)]
    }
    pub(super) fn clear_last(&mut self, kind: DataAssetType) {
        self.last_playing[Self::index(kind)] = None;
    }
    fn current_source(&self) -> Option<MapAudioSource> {
        self.current.and_then(|kind| self.last(kind))
    }
}

impl super::Application {
    /// `name` is the original file name without extension, before DataAudioLoader's
    /// separate registration-name transformation, matching MapAudioView's check.
    pub(super) fn editor_audio_name_exists(&self, name: &str) -> bool {
        self.audio.as_ref().is_some_and(|audio| {
            audio
                .borrow()
                .editor_audio_name_exists(&format!("dp-{name}"))
        })
    }

    pub(super) fn stop_editor_audio(&mut self) {
        if let Some(source) = self.ui_actions.editor_audio.current_source() {
            if let Some(audio) = &mut self.audio {
                audio.borrow_mut().stop_editor_audio_source(source);
            }
        }
    }

    pub(super) fn editor_audio_play(&mut self, key: &MapAssetKey) -> io::Result<()> {
        let name = {
            let data = self.logic.state.data.borrow();
            let asset = &data.assets[key.index];
            format!("dp-{}", asset.base().name)
        };
        let audio = self
            .audio
            .as_mut()
            .ok_or_else(|| io::Error::other("@asset.audio.invalid"))?;
        let mut audio = audio.borrow_mut();
        let source = audio
            .editor_audio_source(&name, key.kind == DataAssetType::Music)
            .ok_or_else(|| io::Error::other("@asset.audio.invalid"))?;
        if !audio.editor_audio_playable(source) {
            return Err(io::Error::other("@asset.audio.invalid"));
        }
        if let Some(previous) = self.ui_actions.editor_audio.last(key.kind) {
            if audio.editor_audio_active(previous) {
                audio.stop_editor_audio_source(previous);
                if previous == source {
                    return Ok(());
                }
            }
        }
        self.ui_actions.editor_audio.last_playing[MapAssetAudioState::index(key.kind)] =
            Some(source);
        self.ui_actions.editor_audio.current = Some(key.kind);
        audio.play_editor_audio_source(source);
        Ok(())
    }

    pub(super) fn seek_editor_audio(&mut self, key: &MapAssetKey, seconds: f32) -> io::Result<()> {
        let name = {
            let data = self.logic.state.data.borrow();
            let asset = &data.assets[key.index];
            format!("dp-{}", asset.base().name)
        };
        if let Some(audio) = &mut self.audio {
            let mut audio = audio.borrow_mut();
            if let Some(source) = audio.editor_audio_source(&name, true) {
                if Some(source) == self.ui_actions.editor_audio.last(DataAssetType::Music) {
                    audio.seek_editor_audio_source(source, seconds)?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn keep_editor_audio_silent(&mut self) {
        if !self.ui.editor.assets.shown {
            return;
        }
        if let Some(source) = self.ui_actions.editor_audio.current_source() {
            if self
                .audio
                .as_ref()
                .is_some_and(|audio| audio.borrow().editor_audio_active(source))
            {
                self.sound.control.borrow_mut().keep_silent();
            }
        }
    }

    pub(super) fn editor_audio_views(&mut self) -> io::Result<Vec<MapAudioView>> {
        let kind = self.ui.editor.assets.current_type;
        if !matches!(kind, DataAssetType::Sound | DataAssetType::Music) {
            self.ui_actions.editor_audio.current = None;
            return Ok(Vec::new());
        }
        self.ui_actions.editor_audio.current = Some(kind);
        let data = self.logic.state.data.borrow();
        let mut views = Vec::new();
        for (index, asset) in data.assets.iter().enumerate() {
            let base = asset.base();
            if base.asset_type != kind || !self.ui.editor.assets.asset_matches_search(&base.name) {
                continue;
            }
            let key = MapAssetKey::at(index, asset);
            let cache_present = base.cache_file(&self.asset_cache).is_some();
            let source = self.audio.as_ref().and_then(|audio| {
                audio
                    .borrow()
                    .editor_audio_source(&format!("dp-{}", base.name), kind == DataAssetType::Music)
            });
            match source {
                Some(source) => {
                    let mut audio = self.audio.as_ref().unwrap().borrow_mut();
                    audio.prepare_editor_audio(source)?;
                    let view = audio.editor_audio_view(source);
                    views.push(MapAudioView {
                        asset: key,
                        valid: view.valid,
                        is_lazy: view.is_lazy,
                        active: view.active,
                        playing: self.ui_actions.editor_audio.last(kind) == Some(source)
                            && view.playing,
                        length: view.length,
                        position: view.position,
                        cache_present,
                    });
                }
                None => views.push(MapAudioView {
                    asset: key,
                    valid: false,
                    is_lazy: false,
                    active: false,
                    playing: false,
                    length: 0.0,
                    position: 0.0,
                    cache_present,
                }),
            }
        }
        Ok(views)
    }
}
