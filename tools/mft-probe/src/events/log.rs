use super::SourceEvent;
use crate::Failure;

const DISK: &[u16] = &[7, 11, 15, 51, 153, 157];
const NTFS: &[u16] = &[7, 140, 150, 162, 163];
const CLASSIC_NTFS: &[u16] = &[55, 57, 137];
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

// These identifiers are only compared with event fields. Never resolve aliases
// through a device, mount point, volume, registry, or authorization service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Disk(u32),
    Volume(u32),
    Drive(u8),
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

    fn matches(self, name: Option<&str>, value: &str) -> bool {
        match self {
            Self::Disk(n) if name == Some("DiskNumber") => number(value) == Some(n),
            Self::Disk(n) if matches!(name, None | Some("DeviceName")) => {
                let value = value.to_ascii_lowercase();
                let Some((disk, instance)) = value
                    .strip_prefix(r"\device\harddisk")
                    .and_then(|s| s.split_once(r"\dr"))
                else {
                    return false;
                };
                number(disk) == Some(n) && number(instance).is_some()
            }
            Self::Volume(n)
                if matches!(name, None | Some("DeviceName" | "VolumeName" | "VolumeId")) =>
            {
                value.eq_ignore_ascii_case(&format!(r"\Device\HarddiskVolume{n}"))
            }
            Self::Drive(letter)
                if matches!(name, None | Some("DriveName" | "VolumeName" | "VolumeId")) =>
            {
                let drive = value.strip_suffix('\\').unwrap_or(value);
                drive.as_bytes().eq_ignore_ascii_case(&[letter, b':'])
            }
            _ => false,
        }
    }
}

pub(super) fn decode(xml: &str, target: Target) -> Result<SourceEvent, ()> {
    let doc = roxmltree::Document::parse(xml).map_err(|_| ())?;
    let root = doc.root_element();
    if !root.has_tag_name("Event") {
        return Err(());
    }
    let system = root
        .children()
        .find(|n| n.has_tag_name("System"))
        .ok_or(())?;
    let field = |name: &str| system.children().find(|n| n.has_tag_name(name)).ok_or(());
    let provider = field("Provider")?.attribute("Name").ok_or(())?;
    let id: u16 = field("EventID")?
        .text()
        .ok_or(())?
        .parse()
        .map_err(|_| ())?;
    let level: u8 = field("Level")?.text().ok_or(())?.parse().map_err(|_| ())?;
    if field("Channel")?.text() != Some("System")
        || !(1..=3).contains(&level)
        || !PROVIDERS
            .iter()
            .any(|&(name, ids)| name == provider && ids.contains(&id))
    {
        return Ok(SourceEvent::Unrelated);
    }
    // Classic disk and Ntfs records can have unnamed insertion strings.
    // Do not search the localized message, binary payload, or arbitrary paths.
    let mut matched = false;
    for section in root
        .children()
        .filter(|n| n.has_tag_name("EventData") || n.has_tag_name("UserData"))
    {
        for data in section.descendants().filter(|n| n.is_element()) {
            let name = if data.has_tag_name("Data") {
                // Unnamed insertion strings are a classic EventData shape.
                // UserData must identify the value through an explicit field.
                if section.has_tag_name("EventData") || data.attribute("Name").is_some() {
                    Some(data.attribute("Name"))
                } else {
                    None
                }
            } else if section.has_tag_name("UserData")
                && USERDATA_FIELDS.contains(&data.tag_name().name())
            {
                Some(Some(data.tag_name().name()))
            } else {
                None
            };
            let Some(name) = name else { continue };
            let value = data.text().unwrap_or_default();
            if matches!(
                (id, name),
                (140, Some("Error")) | (150, Some("FailureStatus"))
            ) && number(
                value
                    .strip_prefix("0x")
                    .or_else(|| value.strip_prefix("0X"))
                    .unwrap_or(value),
            ) == Some(0)
            {
                return Ok(SourceEvent::Unrelated);
            }
            matched |= target.matches(name, value);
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
