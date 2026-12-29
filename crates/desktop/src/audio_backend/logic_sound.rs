// Source: core/src/mindustry/logic/LStatements.java (PlaySoundStatement)
use super::{AudioBus, MapAudioSource, NativeMixer, SoundAssetData, SoundBackend, SoundId};
use mindustry::ui::logic::l_canvas::SoundChoice;

impl NativeMixer {
    pub(crate) fn logic_sound_choices(&self) -> Vec<SoundChoice> {
        self.sounds
            .iter()
            .filter(|(_, asset)| !matches!(&asset.data, SoundAssetData::Empty))
            .map(|(&id, asset)| SoundChoice::new(&asset.entry_name, id))
            .collect()
    }

    pub(crate) fn logic_preview_active(&self, id: SoundId) -> bool {
        self.editor_audio_active(MapAudioSource::Sound(id))
    }

    pub(crate) fn preview_logic_sound(
        &mut self,
        previous: Option<SoundId>,
        sound: SoundId,
    ) -> SoundId {
        let button = self.sound_id("uiButton");
        if let Some(previous) = previous
            && self.logic_preview_active(previous)
            && previous != button
        {
            self.stop_logic_sound(previous);
            if previous == sound {
                return previous;
            }
        }
        if sound != button {
            self.stop_logic_sound(button);
        }
        self.play_sound_on_bus(sound, 1.0, 1.0, 0.0, false, true, Some(AudioBus::Ui));
        sound
    }

    pub(crate) fn stop_logic_sound(&mut self, id: SoundId) {
        self.stop_sound(id);
        if let SoundAssetData::Loading { first_play, .. } =
            &mut self.sounds.get_mut(&id).unwrap().data
        {
            *first_play = None;
        }
    }
}
