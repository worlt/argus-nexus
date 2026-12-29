use roxmltree::Node;

use super::{SourceEvent, Target};
use crate::Failure;

const DISK: &[u16] = &[7, 11, 15, 51, 153, 157];
const NTFS: &[u16] = &[7, 140, 143, 144, 150, 162, 163, 211];
const CLASSIC_NTFS: &[u16] = &[55, 57, 131, 137];
const PROVIDERS: &[(&str, &[u16])] = &[
    ("disk", DISK),
    ("Microsoft-Windows-Ntfs", NTFS),
    ("Ntfs", CLASSIC_NTFS),
];
const USERDATA_FIELDS: &[&str] = &[
    "DiskNumber",
    "DeviceName",
    "DriveName",
    "VolumeName",
    "VolumeId",
    "Error",
    "FailureStatus",
];

#[cfg(windows)]
pub(super) fn query() -> String {
    // Keep each selector small. Only constants enter XPath, never target text.
    let mut xml = String::from("<QueryList><Query Id='0' Path='System'>");
    for (provider, ids) in PROVIDERS {
        let ids = ids
            .iter()
            .map(|id| format!("EventID={id}"))
            .collect::<Vec<_>>()
            .join(" or ");
        xml.push_str(&format!(
            "<Select Path='System'>*[System[Provider[@Name='{provider}'] and ({ids})]]</Select>"
        ));
    }
    xml.push_str("</Query></QueryList>");
    xml
}

fn number(s: &str) -> Option<u32> {
    if s.len() > 10 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

impl Target {
    pub fn parse(s: &str) -> Result<Self, Failure> {
        let (kind, value) = s.split_once(':').ok_or(Failure::Arguments)?;
        match kind {
            "disk" => number(value).map(Self::Disk),
            "volume" => number(value).map(Self::Volume),
            "drive" if value.len() == 1 && value.as_bytes()[0].is_ascii_alphabetic() => {
                Some(Self::Drive(value.as_bytes()[0].to_ascii_uppercase()))
            }
            _ => None,
        }
        .ok_or(Failure::Arguments)
    }

    // Parse only the requested kind, including a *different* ID so that a
    // contradictory pair cannot match either target by field order.
    fn identity(self, name: Option<&str>, value: &str) -> Option<Self> {
        match self {
            Self::Disk(_) if name == Some("DiskNumber") => number(value).map(Self::Disk),
            Self::Disk(_) if matches!(name, None | Some("DeviceName")) => {
                let value = value.to_ascii_lowercase();
                let (disk, instance) = value
                    .strip_prefix(r"\device\harddisk")?
                    .split_once(r"\dr")?;
                number(instance)?;
                number(disk).map(Self::Disk)
            }
            Self::Volume(_)
                if matches!(name, None | Some("DeviceName" | "VolumeName" | "VolumeId")) =>
            {
                number(
                    value
                        .to_ascii_lowercase()
                        .strip_prefix(r"\device\harddiskvolume")?,
                )
                .map(Self::Volume)
            }
            Self::Drive(_)
                if matches!(name, None | Some("DriveName" | "VolumeName" | "VolumeId")) =>
            {
                let drive = value.strip_suffix('\\').unwrap_or(value);
                match drive.as_bytes() {
                    [letter, b':'] if letter.is_ascii_alphabetic() => {
                        Some(Self::Drive(letter.to_ascii_uppercase()))
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

fn unique<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Result<Node<'a, 'input>, ()> {
    let mut fields = node.children().filter(|n| n.has_tag_name(name));
    let field = fields.next().ok_or(())?;
    if fields.next().is_some() || field.tag_name().namespace() != node.tag_name().namespace() {
        return Err(());
    }
    Ok(field)
}

// Node::text alone would accept the prefix of a value split by markup.
fn scalar<'a>(node: Node<'a, '_>) -> Option<&'a str> {
    let text = node.first_child()?;
    if text.next_sibling().is_some() || !text.is_text() {
        return None;
    }
    text.text()
}

fn field_name<'a>(node: Node<'a, '_>, user: bool) -> Option<&'a str> {
    if node.has_tag_name("Data") {
        node.attribute("Name")
    } else if user && USERDATA_FIELDS.contains(&node.tag_name().name()) {
        Some(node.tag_name().name())
    } else {
        None
    }
}

fn zero_status(value: &str) -> bool {
    let value = value.trim();
    let digits = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
        .unwrap_or(value);
    !digits.is_empty() && digits.bytes().all(|b| b == b'0')
}

pub(super) fn decode(xml: &str, target: Target) -> Result<SourceEvent, ()> {
    let doc = roxmltree::Document::parse(xml).map_err(|_| ())?;
    let root = doc.root_element();
    if !root.has_tag_name("Event") {
        return Err(());
    }
    let system = unique(root, "System")?;
    let field = |name: &str| scalar(unique(system, name)?).ok_or(());
    let provider = unique(system, "Provider")?.attribute("Name").ok_or(())?;
    let id: u16 = field("EventID")?.parse().map_err(|_| ())?;
    let level: u8 = field("Level")?.parse().map_err(|_| ())?;
    if field("Channel")? != "System"
        || !(1..=3).contains(&level)
        || !PROVIDERS
            .iter()
            .any(|&(name, ids)| name == provider && ids.contains(&id))
    {
        return Ok(SourceEvent::Unrelated);
    }
    // Only classic providers may supply unnamed insertion strings. Never
    // interpret a bare number, localized message or binary data as an ID.
    let classic = match target {
        Target::Disk(_) => provider == "disk",
        Target::Volume(_) | Target::Drive(_) => provider == "Ntfs" && matches!(id, 55 | 57 | 137),
    };
    let mut matched = false;
    for section in root
        .children()
        .filter(|n| n.has_tag_name("EventData") || n.has_tag_name("UserData"))
    {
        let user = section.has_tag_name("UserData");
        if section.tag_name().namespace() != root.tag_name().namespace() {
            continue;
        }
        // EventData has direct Data children. UserData may have a namespaced
        // template wrapper, but its fields must themselves be scalar leaves.
        let wrapped = section
            .children()
            .filter(|n| {
                user && n.is_element()
                    && !matches!(
                        n.tag_name().name(),
                        "Message" | "FileName" | "Binary" | "RenderingInfo" | "Data"
                    )
                    && !USERDATA_FIELDS.contains(&n.tag_name().name())
            })
            .flat_map(|n| n.children());
        for data in section.children().chain(wrapped).filter(|n| n.is_element()) {
            let name = field_name(data, user);
            if !user && data.tag_name().namespace() != section.tag_name().namespace() {
                continue;
            }
            if name.is_none() && (user || !classic || !data.has_tag_name("Data")) {
                continue;
            }
            let Some(value) = scalar(data) else { continue };
            if matches!(
                (id, name),
                (140, Some("Error")) | (150, Some("FailureStatus"))
            ) && zero_status(value)
            {
                return Ok(SourceEvent::Unrelated);
            }
            if let Some(identity) = target.identity(name, value) {
                if identity != target {
                    return Ok(SourceEvent::Unrelated);
                }
                matched = true;
            }
        }
    }
    Ok(if matched {
        SourceEvent::WindowsFault(id)
    } else {
        SourceEvent::Unrelated
    })
}

#[cfg(test)]
mod tests;
