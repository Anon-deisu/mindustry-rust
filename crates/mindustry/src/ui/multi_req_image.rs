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
        for display in &mut self.displays {
            display.act();
            display.visible = false;
        }
        if let Some(index) =
            Self::active_index(&mut self.time, time_delta, self.displays.len(), |index| {
                self.displays[index].valid()
            })
        {
            self.displays[index].visible = true;
        }
    }

    /// Shared actor selection for requirement stacks whose image has amount /
    /// tooltip children. The same source clock and first-valid rule apply.
    pub fn active_index(
        time: &mut f32,
        time_delta: f32,
        count: usize,
        mut valid: impl FnMut(usize) -> bool,
    ) -> Option<usize> {
        *time += time_delta / 60.0;
        (0..count)
            .find(|&index| valid(index))
            .or_else(|| (count > 0).then(|| *time as i32 as usize % count))
    }
}
