// Source: core/src/mindustry/ui/MultiReqImage.java
use super::req_image::ReqImage;

#[derive(Default)]
pub struct MultiReqImage {
    pub displays: Vec<ReqImage>,
    pub time: f32,
}

impl MultiReqImage {
    pub fn add(&mut self, display: ReqImage) {
        self.displays.push(display);
    }

    /// The source uses global Time.delta rather than the actor's seconds delta.
    pub fn act(&mut self, time_delta: f32) {
        self.time += time_delta / 60.0;
        for display in &mut self.displays {
            display.visible = false;
        }
        if let Some(index) = self.displays.iter().position(ReqImage::valid) {
            self.displays[index].visible = true;
        } else if !self.displays.is_empty() {
            let index = self.time as i32 as usize % self.displays.len();
            self.displays[index].visible = true;
        }
    }
}
