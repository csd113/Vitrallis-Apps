//! CPU-side decisions for displaying a backbuffer and reusing unchanged UI uploads.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresentMode {
    Hidden,
    Static,
    Continuous,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameKey {
    pub drawable: (u32, u32),
    pub ui_revision: u64,
}

#[derive(Default)]
pub struct PresentSchedule {
    shown: Option<FrameKey>,
}

impl PresentSchedule {
    pub const fn invalidate(&mut self) {
        self.shown = None;
    }

    pub fn should_present(&mut self, mode: PresentMode, key: FrameKey) -> bool {
        if mode == PresentMode::Hidden {
            self.invalidate();
            return false;
        }
        let swapped = mode == PresentMode::Continuous || self.shown != Some(key);
        self.shown = Some(key);
        swapped
    }
}

/// The buffer is owned by one renderer. A dynamic write drops its previous key.
pub struct UploadCache<Key> {
    resident: Option<Key>,
}

impl<Key> Default for UploadCache<Key> {
    fn default() -> Self {
        Self { resident: None }
    }
}

impl<Key: Copy + Eq> UploadCache<Key> {
    pub fn should_upload(&mut self, key: Option<Key>) -> bool {
        if key.is_some() && self.resident == key {
            return false;
        }
        self.resident = key;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matched_frame_schedule_keeps_live_work_and_redraws_static_on_demand() {
        let key = FrameKey {
            drawable: (480, 272),
            ui_revision: 1,
        };
        let simulate = |mode| {
            let mut schedule = PresentSchedule::default();
            (0..120)
                .filter(|frame| {
                    if *frame == 60 {
                        schedule.invalidate();
                    }
                    let mut key = key;
                    if *frame >= 40 {
                        key.ui_revision = 2;
                    }
                    if *frame >= 90 {
                        key.drawable = (464, 256);
                    }
                    schedule.should_present(mode, key)
                })
                .count()
        };
        assert_eq!(simulate(PresentMode::Static), 4);
        assert_eq!(simulate(PresentMode::Continuous), 120);
        assert_eq!(simulate(PresentMode::Hidden), 0);
        let mut schedule = PresentSchedule::default();
        assert!(schedule.should_present(PresentMode::Static, key));
        assert!(!schedule.should_present(PresentMode::Hidden, key));
        assert!(schedule.should_present(PresentMode::Static, key));
    }

    #[test]
    fn overlays_and_layout_changes_do_not_reuse_stale_uploads() {
        let mut cache = UploadCache::default();
        for (key, upload) in [
            (Some((1, true)), true),
            (Some((1, true)), false),
            (None, true),
            (None, true),
            (Some((1, true)), true),
            (Some((1, false)), true),
            (Some((2, false)), true),
            (Some((2, false)), false),
        ] {
            assert_eq!(cache.should_upload(key), upload);
        }
        assert!(UploadCache::default().should_upload(Some((1, true))));
    }
}
