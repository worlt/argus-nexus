//! Check the complete System sequence before filtering by provider or target.
use std::io;

pub(super) trait Source {
    fn live(&mut self) -> io::Result<Option<String>>;
    fn seek(&mut self, from: u64) -> io::Result<()>;
    fn replay(&mut self) -> io::Result<Option<String>>;
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Fault {
    Gap,
    Lost,
}

impl From<io::Error> for Fault {
    fn from(_: io::Error) -> Self {
        Self::Lost
    }
}

fn record_id(xml: &str) -> Result<u64, Fault> {
    fn unique<'a>(
        parent: roxmltree::Node<'a, 'a>,
        name: &str,
    ) -> Result<roxmltree::Node<'a, 'a>, Fault> {
        let mut fields = parent.children().filter(|n| n.has_tag_name(name));
        let node = fields.next().ok_or(Fault::Lost)?;
        fields.next().is_none().then_some(node).ok_or(Fault::Lost)
    }
    let doc = roxmltree::Document::parse(xml).map_err(|_| Fault::Lost)?;
    let event = doc.root_element();
    let system = unique(event, "System")?;
    let channel = unique(system, "Channel")?;
    let id = unique(system, "EventRecordID")?;
    if !event.has_tag_name("Event")
        || channel.children().count() != 1
        || channel.text() != Some("System")
        || id.children().count() != 1
    {
        return Err(Fault::Lost);
    }
    id.text()
        .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|s| s.parse().ok())
        .filter(|&n| n != 0)
        .ok_or(Fault::Lost)
}

pub(super) struct Journal<S> {
    source: S,
    cursor: u64,
    anchor: Option<String>,
    querying: bool,
    // A notification ahead of the cursor is evidence that this record
    // exists. An empty or partial query cannot erase that evidence.
    ahead: Option<(u64, String)>,
}

impl<S: Source> Journal<S> {
    #[cfg(all(windows, feature = "vhdx-lab"))]
    pub(super) fn into_source(self) -> S {
        self.source
    }

    pub fn new(source: S, cursor: u64) -> Self {
        Self {
            source,
            cursor,
            anchor: None,
            querying: false,
            ahead: None,
        }
    }

    pub fn next_xml(&mut self) -> Result<Option<String>, Fault> {
        if !self.querying {
            if let Some(xml) = self.source.live()? {
                let id = record_id(&xml)?;
                if self.cursor.checked_add(1) == Some(id) {
                    return Ok(self.accept(id, xml));
                }
                if id > self.cursor {
                    self.ahead = Some((id, xml));
                } else if id == self.cursor && self.anchor.as_ref().is_some_and(|old| *old != xml) {
                    return Err(Fault::Gap);
                }
            }
            self.source.seek(self.cursor)?;
            let anchor = self.source.replay()?.ok_or(Fault::Gap)?;
            if record_id(&anchor)? != self.cursor
                || self.anchor.as_ref().is_some_and(|old| *old != anchor)
            {
                return Err(Fault::Gap);
            }
            self.anchor = Some(anchor);
            self.querying = true;
        }
        let Some(xml) = self.source.replay()? else {
            if self.ahead.is_some() {
                return Err(Fault::Gap);
            }
            self.querying = false;
            return Ok(None);
        };
        let id = record_id(&xml)?;
        if self.cursor.checked_add(1) != Some(id) {
            return Err(Fault::Gap);
        }
        if let Some((expected, original)) = &self.ahead
            && id == *expected
        {
            if xml != *original {
                return Err(Fault::Gap);
            }
            self.ahead = None;
        }
        Ok(self.accept(id, xml))
    }

    fn accept(&mut self, id: u64, xml: String) -> Option<String> {
        self.cursor = id;
        self.anchor = Some(xml.clone());
        Some(xml)
    }
}

// The same two input paths as the Windows adapter, without touching any log.
struct Script {
    live: std::vec::IntoIter<String>,
    query: std::vec::IntoIter<String>,
}

impl Source for Script {
    fn live(&mut self) -> io::Result<Option<String>> {
        Ok(self.live.next())
    }
    fn seek(&mut self, _: u64) -> io::Result<()> {
        Ok(())
    }
    fn replay(&mut self) -> io::Result<Option<String>> {
        Ok(self.query.next())
    }
}

fn xml(id: u64) -> String {
    format!(
        "<Event><System><Channel>System</Channel><EventRecordID>{id}</EventRecordID></System></Event>"
    )
}

fn script(live: &[u64], query: &[u64]) -> Journal<Script> {
    let records = |ids: &[u64]| ids.iter().copied().map(xml).collect::<Vec<_>>().into_iter();
    Journal::new(
        Script {
            live: records(live),
            query: records(query),
        },
        40,
    )
}

pub(super) fn missing_record() -> Result<Option<String>, Fault> {
    // The subscription has already seen 42, but the query stops at 40.
    script(&[42], &[40]).next_xml()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_or_partial_replay_cannot_discard_a_live_record() {
        assert_eq!(missing_record(), Err(Fault::Gap));
        let mut journal = script(&[43], &[40, 41, 42]);
        for id in [41, 42] {
            assert_eq!(journal.next_xml(), Ok(Some(xml(id))));
        }
        assert_eq!(journal.next_xml(), Err(Fault::Gap));
    }

    #[test]
    fn fully_replayed_gap_is_delivered_in_order_and_duplicates_are_not_repeated() {
        let mut journal = script(&[43, 42, 44], &[40, 41, 42, 43]);
        for id in [41, 42, 43] {
            assert_eq!(journal.next_xml(), Ok(Some(xml(id))));
        }
        assert_eq!(journal.next_xml(), Ok(None));
        journal.source.query = vec![xml(43)].into_iter();
        assert_eq!(journal.next_xml(), Ok(None));
        assert_eq!(journal.next_xml(), Ok(Some(xml(44))));
    }

    #[test]
    fn missing_reused_or_discontinuous_records_invalidate_the_session() {
        for query in [&[][..], &[39], &[41], &[40, 40], &[40, 42]] {
            assert_eq!(script(&[], query).next_xml(), Err(Fault::Gap));
        }
        for mut journal in [script(&[41], &[41]), script(&[42], &[40, 41, 42])] {
            journal
                .source
                .query
                .as_mut_slice()
                .last_mut()
                .unwrap()
                .push(' ');
            assert_eq!(journal.next_xml(), Ok(Some(xml(41))));
            assert_eq!(journal.next_xml(), Err(Fault::Gap));
        }
    }

    #[test]
    fn uncertain_record_numbers_never_grant_continuity() {
        for value in [
            "0",
            "+41",
            "41<Extra/>",
            "41</EventRecordID><EventRecordID>41",
            "18446744073709551616",
        ] {
            assert_eq!(record_id(&xml(41).replace("41", value)), Err(Fault::Lost));
        }
        assert_eq!(
            record_id(&xml(41).replace(">System<", ">Application<")),
            Err(Fault::Lost)
        );
    }
}
