// Source: core/src/mindustry/core/NetClient.java (sound, soundAt)
// Source: core/src/mindustry/io/TypeIO.java (readSound)
// Source: Arc/arc-core/src/arc/audio/Sound.java (play, at)
use super::{DesktopClientContext, RpcId, RpcPacket};
use std::io;

pub(super) fn read(packet: &RpcPacket, context: &mut DesktopClientContext<'_>) -> io::Result<()> {
    packet.read(|input| {
        // TypeIO reads a signed registry key, never a native sound object ID.
        let id = i32::from(input.read_i16()?);
        match packet.id {
            RpcId::Sound => {
                let volume = input.read_f32()?.clamp(0.0, 8.0);
                let pitch = input.read_f32()?.clamp(0.0, 20.0);
                let pan = input.read_f32()?;
                if let Some(audio) = context.audio.as_deref_mut() {
                    let audio = &mut *audio.borrow_mut();
                    let sound = audio.sound_from_registry(id);
                    audio.play_sound(sound, volume * audio.sfx_volume, pitch, pan, false, false);
                }
            }
            RpcId::SoundAt => {
                let x = input.read_f32()?;
                let y = input.read_f32()?;
                let volume = input.read_f32()?.clamp(0.0, 4.0);
                let pitch = input.read_f32()?.clamp(0.0, 20.0);
                if let Some(audio) = context.audio.as_deref_mut() {
                    let audio = &mut *audio.borrow_mut();
                    let sound = audio.sound_from_registry(id);
                    // Loaded worlds and earlier SetCameraPosition calls can move
                    // Core.camera after the frame's regular audio update.
                    let size = context.native.as_ref().unwrap().window.inner_size();
                    let camera = context.camera.view(size.width, size.height);
                    audio.set_camera(camera.x, camera.y, camera.width);
                    // Sound.at applies sfxVolume with positional falloff and checks the frame.
                    audio.play_at(sound, x, y, pitch, volume);
                }
            }
            _ => unreachable!(),
        }
        Ok(())
    })
}
