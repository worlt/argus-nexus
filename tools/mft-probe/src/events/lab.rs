use super::{
    Feed, SourceEvent, Target,
    journal::{Fault, Journal, Source},
    log,
};
use crate::{
    Failure,
    lab::{Case, mark, signal_gap},
};
use std::{
    io,
    time::{Duration, Instant},
};
use system_events::lab::{Binding, SystemLog, signal};

// A marker is proof of end-to-end System delivery, not a driver fault.
// Storage records still go through the normal provider and level filters.
fn marker_id(xml: &str, marker: &str) -> Result<Option<u16>, ()> {
    let doc = roxmltree::Document::parse(xml).map_err(|_| ())?;
    let root = doc.root_element();
    let system = root
        .children()
        .find(|n| n.has_tag_name("System"))
        .ok_or(())?;
    let field = |s: &str| system.children().find(|n| n.has_tag_name(s)).ok_or(());
    if field("Provider")?.attribute("Name") != Some("ArgusMftLab") {
        return Ok(None);
    }
    let data = root
        .children()
        .find(|n| n.has_tag_name("EventData"))
        .ok_or(())?;
    let mut values = data.children().filter(|n| n.has_tag_name("Data"));
    if field("Channel")?.text() != Some("System")
        || field("Level")?.text() != Some("4")
        || values.next().and_then(|n| n.text()) != Some(marker)
        || values.next().is_some()
    {
        return Err(());
    }
    match field("EventID")?.text().ok_or(())?.parse() {
        Ok(id @ 771..=777) => Ok(Some(id)),
        _ => Err(()),
    }
}

// Only omit our own informational marker, from both delivery paths. Neither
// System nor the subscription is modified. Never suppress a storage event.
struct Delivery {
    log: SystemLog,
    omit: Option<String>,
}

impl Delivery {
    fn read(
        &mut self,
        next: fn(&mut SystemLog) -> io::Result<Option<String>>,
    ) -> io::Result<Option<String>> {
        let record = next(&mut self.log)?;
        if let (Some(marker), Some(xml)) = (&self.omit, &record)
            && marker_id(xml, marker) == Ok(Some(775))
        {
            return next(&mut self.log);
        }
        Ok(record)
    }
}

impl Source for Delivery {
    fn live(&mut self) -> io::Result<Option<String>> {
        self.read(SystemLog::live)
    }
    fn seek(&mut self, from: u64) -> io::Result<()> {
        self.log.seek(from)
    }
    fn replay(&mut self) -> io::Result<Option<String>> {
        self.read(SystemLog::replay)
    }
}

fn storage(xml: &str, targets: [Target; 3]) -> Result<SourceEvent, ()> {
    for target in targets {
        if let fault @ SourceEvent::WindowsFault(_) = log::decode(xml, target)? {
            return Ok(fault);
        }
    }
    Ok(SourceEvent::Unrelated)
}

// After loss-read has stopped and been reaped, create a real observer gap.
// No worker is running. Write 775 with no subscriber, start a future-only
// subscription, then prove 776 arrived live and 775 exists only in replay.
pub(crate) fn window() -> Result<(), Failure> {
    let binding = Binding::for_read().map_err(Failure::Open)?;
    binding.require_notice().map_err(Failure::Open)?;
    let marker = binding.marker(std::process::id());
    signal(775, &marker).map_err(Failure::Read)?;
    let lost = || Failure::EventSourceLost;
    let (mut log, cursor) = SystemLog::open().map_err(|_| lost())?;
    log.seek(cursor.checked_add(1).ok_or_else(lost)?)
        .map_err(|_| lost())?;
    let mut recovered = false;
    for _ in 0..256 {
        let Some(xml) = log.replay().map_err(|_| lost())? else {
            break;
        };
        if marker_id(&xml, &marker).map_err(|_| lost())? == Some(775) {
            recovered = true;
            break;
        }
    }
    if !recovered {
        return Err(Failure::JournalGap);
    }
    eprintln!("lab stage=window replay=775");
    signal(776, &marker).map_err(Failure::Read)?;
    let until = Instant::now() + Duration::from_secs(8);
    while Instant::now() < until {
        let Some(xml) = log.live().map_err(|_| lost())? else {
            continue;
        };
        match marker_id(&xml, &marker).map_err(|_| lost())? {
            Some(776) => {
                binding.verify().map_err(Failure::Open)?;
                log.disconnect().map_err(|_| lost())?;
                return Ok(());
            }
            Some(_) => return Err(Failure::JournalGap),
            None => {}
        }
    }
    eprintln!("lab stage=window live-timeout");
    Err(lost())
}

impl Feed {
    pub(crate) fn bound(binding: Binding, case: Case) -> Result<Self, Failure> {
        let targets = [
            Target::Disk(binding.disk),
            Target::Volume(binding.device),
            Target::Drive(binding.letter as u8),
        ];
        let marker = binding.marker(std::process::id());
        Self::spawn(move || {
            let (log, cursor) = SystemLog::open().map_err(|e| {
                eprintln!("lab stage=subscription code={:?}", e.raw_os_error());
            })?;
            let mut sub = Some(Journal::new(
                Delivery {
                    log,
                    omit: case.omit_marker().then(|| marker.clone()),
                },
                cursor,
            ));
            binding.verify().map_err(|_| ())?;
            signal(771, &marker).map_err(|_| ())?;
            let start = Instant::now();
            let mut ready = false;
            let mut tail = None;
            let mut sealed = false;
            Ok(move |finishing: bool| {
                if binding.verify().is_err() {
                    mark("binding-lost");
                    return Ok(Some(SourceEvent::BindingLost));
                }
                if finishing && case == Case::Loss {
                    // Drop the actual subscription. Do not stop the log service.
                    return Err(());
                }
                if finishing && tail.is_none() {
                    tail = Some(Instant::now());
                    match case {
                        Case::GapTail => signal_gap(&marker),
                        Case::Tail => signal(773, &marker),
                        _ => signal(774, &marker),
                    }
                    .map_err(|_| ())?;
                }
                loop {
                    if !ready && start.elapsed() >= Duration::from_secs(2) {
                        return Err(());
                    }
                    if !sealed && tail.is_some_and(|t| t.elapsed() >= Duration::from_millis(500)) {
                        return Err(());
                    }
                    let xml = match sub.as_mut().ok_or(())?.next_xml() {
                        Err(Fault::Gap) => {
                            mark("gap");
                            return Ok(Some(SourceEvent::JournalGap));
                        }
                        Err(Fault::Lost) => return Err(()),
                        Ok(Some(xml)) => xml,
                        Ok(None) => {
                            if ready && (!finishing || sealed) {
                                return Ok(binding.verify().err().map(|_| {
                                    mark("binding-lost");
                                    SourceEvent::BindingLost
                                }));
                            }
                            continue;
                        }
                    };
                    match marker_id(&xml, &marker)
                        .inspect_err(|_| eprintln!("lab stage=marker-mismatch"))?
                    {
                        Some(771) if !ready => ready = true,
                        Some(777) if ready && !finishing && case == Case::LossRead => {
                            mark("marker-777");
                            sub.take()
                                .ok_or(())?
                                .into_source()
                                .log
                                .disconnect()
                                .map_err(|_| ())?;
                            mark("subscription-closed");
                            return Err(());
                        }
                        Some(774) if ready && finishing && case != Case::Tail => sealed = true,
                        Some(id @ (772 | 773)) if ready => {
                            mark("marker-fault");
                            return Ok(Some(SourceEvent::WindowsFault(id)));
                        }
                        Some(_) => return Err(()),
                        None => return storage(&xml, targets).map(Some),
                    }
                }
            })
        })?
        .ready()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_measured_identity_can_stop_the_same_session() {
        let targets = [Target::Disk(3), Target::Volume(17), Target::Drive(b'R')];
        for (name, value, hit) in [
            ("DiskNumber", "3", true),
            ("VolumeName", r"\Device\HarddiskVolume17", true),
            ("DriveName", "R:", true),
            ("VolumeName", r"\Device\HarddiskVolume3", false),
            ("DiskNumber", "17", false),
            ("DriveName", "S:", false),
        ] {
            let xml = format!(
                "<Event><System><Provider Name='Microsoft-Windows-Ntfs'/><Channel>System</Channel><Level>2</Level><EventID>140</EventID></System><EventData><Data Name='{name}'>{value}</Data></EventData></Event>"
            );
            assert_eq!(
                storage(&xml, targets),
                Ok(if hit {
                    SourceEvent::WindowsFault(140)
                } else {
                    SourceEvent::Unrelated
                })
            );
        }
    }

    #[test]
    fn test_marker_requires_the_bound_payload_and_own_provider() {
        let xml = "<Event><System><Provider Name='ArgusMftLab'/><Channel>System</Channel><Level>4</Level><EventID>771</EventID></System><EventData><Data>sample</Data></EventData></Event>";
        assert_eq!(marker_id(xml, "sample"), Ok(Some(771)));
        assert_eq!(marker_id(xml, "other"), Err(()));
        assert_eq!(
            marker_id(&xml.replace("ArgusMftLab", "disk"), "sample"),
            Ok(None)
        );
    }
}
