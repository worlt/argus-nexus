//! Pre-launch and post-exit checks using only a fixed synthetic binding.
use std::{thread, time::Duration};

use super::{Feed, SourceEvent, Target, log};
use crate::{
    Failure, SAMPLE,
    identity::{Access, Binding},
};

#[derive(Clone, Copy)]
pub enum Rehearsal {
    Clean,
    Denied,
    Unbound,
    Mismatch,
    InitialFault,
    InitialLoss,
    TailFault,
    TailLoss,
    TailStall,
}

impl Rehearsal {
    pub fn prepare(self) -> Result<Feed, Failure> {
        // Supply the simulated observation separately from the plan so a stale
        // selector cannot be silently replaced by the one on the reader.
        let access = Access {
            granted: !matches!(self, Self::Denied),
            observed: match self {
                Self::Unbound => None,
                Self::Mismatch => Some(Binding {
                    target: Target::Volume(8),
                    ..SAMPLE
                }),
                _ => Some(SAMPLE),
            },
        };
        access.verify(SAMPLE)?;
        let feed = Feed::spawn(move || {
            let mut tail = 0;
            Ok(move |finishing| {
                match self {
                    Self::InitialLoss => return Err(()),
                    Self::InitialFault => return Self::fault(SAMPLE.target),
                    _ => {}
                }
                thread::sleep(Duration::from_millis(25));
                if finishing {
                    tail += 1;
                    // Return two empty polls before the delayed delivery.
                    if tail == 3 {
                        match self {
                            Self::TailFault => return Self::fault(SAMPLE.target),
                            Self::TailLoss => return Err(()),
                            Self::TailStall => thread::sleep(Duration::from_secs(2)),
                            _ => {}
                        }
                    }
                }
                Ok(None)
            })
        })?;
        feed.ready()
    }

    fn fault(target: Target) -> Result<Option<SourceEvent>, ()> {
        log::decode(
            r#"<Event><System><Provider Name="disk"/><EventID>51</EventID>
               <Level>3</Level><Channel>System</Channel></System>
               <EventData><Data>\Device\Harddisk8\DR42</Data></EventData></Event>"#,
            target,
        )
        .map(Some)
    }
}
