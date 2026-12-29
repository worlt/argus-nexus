use crate::Failure;

mod feed;
mod fixtures;
mod journal;
#[cfg(all(windows, feature = "vhdx-lab"))]
pub(crate) mod lab;
mod log;
mod rehearsal;

use crate::identity::Target;
pub use feed::Feed;
pub use fixtures::Fixture;
pub use rehearsal::Rehearsal;

const SYNTHETIC_VOLUME: u128 = crate::SAMPLE.volume;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceEvent {
    Unrelated,
    StorageIoFailure {
        volume: u128,
        code: u32,
    },
    WindowsFault(u16),
    #[cfg(all(windows, feature = "vhdx-lab"))]
    BindingLost,
    JournalGap,
    Lost,
}

pub fn classify(event: SourceEvent) -> Option<Failure> {
    match event {
        SourceEvent::StorageIoFailure { volume, code }
            if volume == SYNTHETIC_VOLUME && code != 0 =>
        {
            Some(Failure::StorageEvent(code))
        }
        SourceEvent::WindowsFault(id) => Some(Failure::StorageEvent(id.into())),
        #[cfg(all(windows, feature = "vhdx-lab"))]
        SourceEvent::BindingLost => Some(Failure::WrongVolume),
        SourceEvent::JournalGap => Some(Failure::JournalGap),
        SourceEvent::Lost => Some(Failure::EventSourceLost),
        SourceEvent::Unrelated | SourceEvent::StorageIoFailure { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_nonzero_io_failure_for_the_active_synthetic_volume_stops() {
        assert_eq!(classify(SourceEvent::Unrelated), None);
        assert_eq!(
            classify(SourceEvent::StorageIoFailure {
                volume: SYNTHETIC_VOLUME + 1,
                code: 23,
            }),
            None
        );
        assert_eq!(
            classify(SourceEvent::StorageIoFailure {
                volume: SYNTHETIC_VOLUME,
                code: 0,
            }),
            None
        );
        assert_eq!(
            classify(SourceEvent::StorageIoFailure {
                volume: SYNTHETIC_VOLUME,
                code: 23,
            }),
            Some(Failure::StorageEvent(23))
        );
        assert_eq!(classify(SourceEvent::Lost), Some(Failure::EventSourceLost));
    }
}
