use std::{thread, time::Duration};

use super::{Feed, SYNTHETIC_VOLUME, SourceEvent, Target, log};
use crate::Failure;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Fixture {
    StorageEvent,
    EventSourceLost,
    EventNoise,
    LogFault,
    LogVolume,
    LogLost,
    LogStall,
    LogNoise,
    LogTemplate,
    LogMissingIdentity,
    LogDelayedFault,
}

fn record(device: &str) -> Result<SourceEvent, ()> {
    let xml = format!(
        r#"<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event">
        <System><Provider Name="disk"/><EventID Qualifiers="32772">51</EventID>
        <Level>3</Level><Channel>System</Channel></System>
        <EventData><Data>{device}</Data></EventData></Event>"#
    );
    log::decode(&xml, Target::Disk(8))
}

fn structured_record() -> Result<SourceEvent, ()> {
    log::decode(
        r#"<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event">
            <System><Provider Name="disk"/><EventID Qualifiers="32772">51</EventID>
            <Level>3</Level><Channel>System</Channel></System>
            <UserData><DiskError><DiskNumber>8</DiskNumber>
                <Status>0xc0000185</Status></DiskError></UserData></Event>"#,
        Target::Disk(8),
    )
}

fn missing_identity_record() -> Result<SourceEvent, ()> {
    log::decode(
        r#"<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event">
            <System><Provider Name="disk"/><EventID>51</EventID>
            <Level>3</Level><Channel>System</Channel></System>
            <UserData><DiskError><Message>I/O error on \Device\Harddisk8\DR42</Message>
                <Status>0xc0000185</Status></DiskError></UserData></Event>"#,
        Target::Disk(8),
    )
}

impl Fixture {
    pub fn start(self) -> Result<Feed, Failure> {
        use SourceEvent::{Lost, StorageIoFailure, Unrelated};

        Feed::spawn(move || {
            let mut step = 0;
            Ok(move || {
                step += 1;
                let event = match (self, step) {
                    (Self::StorageEvent | Self::EventSourceLost, 1) => Unrelated,
                    (Self::StorageEvent, 2) => StorageIoFailure {
                        volume: SYNTHETIC_VOLUME + 1,
                        code: 1117,
                    },
                    (Self::StorageEvent, 3) => StorageIoFailure {
                        volume: SYNTHETIC_VOLUME,
                        code: 23,
                    },
                    (Self::EventSourceLost, 2) => Lost,
                    (Self::EventNoise, 1..=32) if step % 2 == 0 => Unrelated,
                    (Self::EventNoise, 1..=32) => StorageIoFailure {
                        volume: SYNTHETIC_VOLUME + 1,
                        code: 23,
                    },
                    (Self::LogNoise, 1..=32) | (Self::LogFault | Self::LogLost, 1) => {
                        record(r"\Device\Harddisk80\DR8")?
                    }
                    (Self::LogFault, 2) => record(r"\Device\Harddisk8\DR42")?,
                    (Self::LogTemplate, 1) => structured_record()?,
                    (Self::LogMissingIdentity, 1..=32) => missing_identity_record()?,
                    (Self::LogDelayedFault, 1) => Unrelated,
                    (Self::LogDelayedFault, 2) => {
                        thread::sleep(Duration::from_millis(120));
                        record(r"\Device\Harddisk8\DR42")?
                    }
                    (Self::LogVolume, 1) => log::decode(
                        r#"<Event><System><Provider Name="Microsoft-Windows-Ntfs"/>
                            <EventID>140</EventID><Level>3</Level><Channel>System</Channel></System>
                            <EventData><Data Name="DeviceName">\Device\HarddiskVolume81</Data>
                            <Data Name="Error">0xc0000185</Data></EventData></Event>"#,
                        Target::Volume(81),
                    )?,
                    // Drop the sole sender, including immediately after a fault.
                    (Self::LogLost, 2) | (Self::LogFault, 3) => return Err(()),
                    (Self::LogStall, 1) => {
                        thread::sleep(Duration::from_secs(2));
                        return Err(());
                    }
                    _ => {
                        thread::sleep(Duration::from_millis(40));
                        return Ok(None);
                    }
                };
                Ok(Some(event))
            })
        })
    }
}
