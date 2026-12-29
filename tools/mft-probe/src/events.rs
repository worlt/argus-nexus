use std::sync::mpsc::SyncSender;

use crate::Failure;

pub const SYNTHETIC_VOLUME: u128 = 0xABCD_1234_0000_0001;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceEvent {
    Unrelated,
    StorageIoFailure { volume: u128, code: u32 },
    Lost,
}

pub fn classify(event: SourceEvent) -> Option<Failure> {
    match event {
        SourceEvent::StorageIoFailure { volume, code }
            if volume == SYNTHETIC_VOLUME && code != 0 =>
        {
            Some(Failure::StorageEvent(code))
        }
        SourceEvent::Lost => Some(Failure::EventSourceLost),
        SourceEvent::Unrelated | SourceEvent::StorageIoFailure { .. } => None,
    }
}

pub fn publish_fault(tx: &SyncSender<SourceEvent>) {
    for event in [
        SourceEvent::Unrelated,
        SourceEvent::StorageIoFailure {
            volume: SYNTHETIC_VOLUME + 1,
            code: 1117,
        },
        SourceEvent::StorageIoFailure {
            volume: SYNTHETIC_VOLUME,
            code: 23,
        },
    ] {
        if tx.send(event).is_err() {
            return;
        }
    }
}

pub fn publish_loss(tx: &SyncSender<SourceEvent>) {
    if tx.send(SourceEvent::Unrelated).is_ok() {
        let _ = tx.send(SourceEvent::Lost);
    }
}

pub fn publish_noise(tx: &SyncSender<SourceEvent>) {
    for i in 0..32 {
        let event = if i % 2 == 0 {
            SourceEvent::Unrelated
        } else {
            SourceEvent::StorageIoFailure {
                volume: SYNTHETIC_VOLUME + 1,
                code: 23,
            }
        };
        if tx.send(event).is_err() {
            return;
        }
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
