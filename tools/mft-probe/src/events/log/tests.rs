use super::*;

fn event(provider: &str, id: u16, data: &str) -> String {
    format!(
        r#"<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event">
        <System><Provider Name="{provider}"/><EventID>{id}</EventID>
        <Level>2</Level><Channel>System</Channel></System>
        <EventData>{data}</EventData></Event>"#
    )
}

#[test]
fn targets_are_typed_numbers_or_a_single_letter_only() {
    for (s, expected) in [
        ("volume:81", Target::Volume(81)),
        ("disk:0", Target::Disk(0)),
        ("drive:q", Target::Drive(b'Q')),
    ] {
        assert_eq!(Target::parse(s), Ok(expected));
    }
    for invalid in [
        "",
        "disk:",
        "disk:+1",
        "disk:4294967296",
        "drive:ß",
        "drive:QQ",
        "volume:-1",
        r"drive:Q:\",
        "disk:1 or *",
        r"\Device\Harddisk4\DR0",
    ] {
        assert_eq!(Target::parse(invalid), Err(Failure::Arguments));
    }
}

#[test]
fn physical_disk_number_is_distinct_from_instance_and_volume_number() {
    for &id in DISK {
        for data in [
            r"<Data>\DEVICE\Harddisk8\dr19</Data>",
            r#"<Data Name="DiskNumber">8</Data>"#,
        ] {
            let xml = event("disk", id, data);
            assert_eq!(
                decode(&xml, Target::Disk(8)),
                Ok(SourceEvent::WindowsFault(id))
            );
            for target in [Target::Volume(8), Target::Disk(19), Target::Disk(80)] {
                assert_eq!(decode(&xml, target), Ok(SourceEvent::Unrelated));
            }
        }
    }
}

#[test]
fn ntfs_matches_only_explicit_identity_fields() {
    for (provider, ids) in [("Microsoft-Windows-Ntfs", NTFS), ("Ntfs", CLASSIC_NTFS)] {
        for &id in ids {
            let xml = event(
                provider,
                id,
                r#"
                <Data Name="VolumeId">q:</Data>
                <Data Name="DeviceName">\Device\HarddiskVolume81</Data>
                <Data Name="FileName">R:</Data><Data Name="Error">0xc0000185</Data>"#,
            );
            for target in [Target::Drive(b'Q'), Target::Volume(81)] {
                assert_eq!(decode(&xml, target), Ok(SourceEvent::WindowsFault(id)));
            }
            for target in [Target::Volume(8), Target::Drive(b'R'), Target::Disk(81)] {
                assert_eq!(decode(&xml, target), Ok(SourceEvent::Unrelated));
            }
        }
    }
}

#[test]
fn accepts_structured_userdata_templates_when_identity_is_explicit() {
    let disk = event(
        "disk",
        51,
        r#"<Data Name="Ignored">warning</Data>"#,
    )
    .replace(
        "<EventData><Data Name=\"Ignored\">warning</Data></EventData>",
        r#"<UserData><DiskError><DiskNumber>8</DiskNumber><Status>0xc0000185</Status></DiskError></UserData>"#,
    );
    assert_eq!(
        decode(&disk, Target::Disk(8)),
        Ok(SourceEvent::WindowsFault(51))
    );

    let volume = event(
        "Microsoft-Windows-Ntfs",
        140,
        r#"<Data Name="Ignored">warning</Data>"#,
    )
    .replace(
        "<EventData><Data Name=\"Ignored\">warning</Data></EventData>",
        r#"<UserData><NtfsError><VolumeName>Q:\</VolumeName><Error>0xc0000185</Error></NtfsError></UserData>"#,
    );
    assert_eq!(
        decode(&volume, Target::Drive(b'Q')),
        Ok(SourceEvent::WindowsFault(140))
    );
}

#[test]
fn missing_target_identity_remains_unrelated_even_when_message_text_mentions_it() {
    let xml = event(
        "disk",
        51,
        r#"<Data Name="Message">I/O error on \\Device\\Harddisk8\\DR42</Data>"#,
    );
    assert_eq!(decode(&xml, Target::Disk(8)), Ok(SourceEvent::Unrelated));

    let xml = event(
        "Microsoft-Windows-Ntfs",
        140,
        r#"<Data Name="Error">0xc0000185</Data><Data Name="Message">Q:</Data>"#,
    );
    assert_eq!(
        decode(&xml, Target::Drive(b'Q')),
        Ok(SourceEvent::Unrelated)
    );
}

#[test]
fn ignore_other_providers_channels_levels_ids_and_embedded_paths() {
    let data = r"<Data>\Device\Harddisk8\DR9</Data>";
    let xml = event("disk", 51, data);
    for noise in [
        event("Other", 51, data),
        event("Ntfs", 51, data),
        event("disk", 140, data),
        xml.replace("<Channel>System", "<Channel>Application"),
        xml.replace("<Level>2", "<Level>4"),
        xml.replace("Harddisk8", "Harddisk80"),
        xml.replace("DR9", r"DR9\file"),
        xml.replace("<Data>", r#"<Data Name="FileName">"#),
        xml.replace("EventData", "RenderingInfo"),
        xml.replace(data, ""),
    ] {
        assert_eq!(decode(&noise, Target::Disk(8)), Ok(SourceEvent::Unrelated));
    }
    let zero = event(
        "Microsoft-Windows-Ntfs",
        140,
        r#"<Data Name="VolumeId">Q:</Data><Data Name="Error">0x00000000</Data>"#,
    );
    assert_eq!(
        decode(&zero, Target::Drive(b'Q')),
        Ok(SourceEvent::Unrelated)
    );
}

#[test]
fn incomplete_or_corrupt_system_metadata_fails_the_feed() {
    for invalid in [
        "<Event",
        "<Event/>",
        "<Event><System/></Event>",
        "<!DOCTYPE Event><Event/>",
    ] {
        assert!(decode(invalid, Target::Disk(1)).is_err());
    }
}

#[cfg(windows)]
#[test]
#[ignore = "opt-in, subscribes to future System events"]
fn live_strict_subscription_polls_repeatedly() {
    let mut sub = system_events::Subscription::open(&query()).unwrap();
    for _ in 0..25 {
        if let Some(xml) = sub.next_xml().unwrap() {
            decode(&xml, Target::Disk(4294967294)).unwrap();
        }
    }
}

#[test]
fn provider_templates_distinguish_uncorrected_damage_from_repair() {
    for (provider, id, name) in [
        ("Ntfs", 55, "DriveName"),
        ("Ntfs", 131, "VolumeId"),
        ("Microsoft-Windows-Ntfs", 7, "VolumeName"),
        ("Microsoft-Windows-Ntfs", 140, "VolumeId"),
        ("Microsoft-Windows-Ntfs", 143, "VolumeName"),
        ("Microsoft-Windows-Ntfs", 144, "VolumeName"),
        ("Microsoft-Windows-Ntfs", 150, "VolumeName"),
        ("Microsoft-Windows-Ntfs", 162, "VolumeId"),
        ("Microsoft-Windows-Ntfs", 163, "VolumeId"),
        ("Microsoft-Windows-Ntfs", 211, "VolumeId"),
    ] {
        let fields = format!(r#"<Data Name="{name}">q:</Data><Data Name="VolumeLabel">R:</Data>"#);
        let xml = event(provider, id, &fields);
        assert_eq!(
            decode(&xml, Target::Drive(b'Q')),
            Ok(SourceEvent::WindowsFault(id))
        );
        assert_eq!(
            decode(&xml, Target::Drive(b'R')),
            Ok(SourceEvent::Unrelated)
        );
    }
    for (provider, id) in [("Ntfs", 130), ("Microsoft-Windows-Ntfs", 210)] {
        let fields = r#"<Data Name="VolumeId">q:</Data>"#;
        assert_eq!(
            decode(&event(provider, id, fields), Target::Drive(b'Q')),
            Ok(SourceEvent::Unrelated)
        );
    }
}

#[test]
fn classic_insertion_strings_are_scoped_and_never_create_aliases() {
    let volume = r"<Data>\Device\HarddiskVolume81</Data>";
    let drive = r"<Data>q:\</Data>";
    for data in [volume, drive] {
        let target = if data == volume {
            Target::Volume(81)
        } else {
            Target::Drive(b'Q')
        };
        assert_eq!(
            decode(&event("Ntfs", 57, data), target),
            Ok(SourceEvent::WindowsFault(57))
        );
        assert_eq!(
            decode(&event("disk", 51, data), target),
            Ok(SourceEvent::Unrelated)
        );
        assert_eq!(
            decode(&event("Microsoft-Windows-Ntfs", 140, data), target),
            Ok(SourceEvent::Unrelated)
        );
    }
    for data in [
        r#"<Data Name="VolumeName">Q:\folder</Data>"#,
        r#"<Data Name="VolumeName">\\?\Volume{00000000-0000-0000-0000-000000000000}\</Data>"#,
        r#"<Data Name="VolumeId">Q:</Data><Data Name="DriveName">R:</Data>"#,
        r#"<Data Name="DeviceName">\Device\HarddiskVolume81</Data><Data Name="VolumeName">\Device\HarddiskVolume8</Data>"#,
    ] {
        for target in [
            Target::Drive(b'Q'),
            Target::Drive(b'R'),
            Target::Volume(8),
            Target::Volume(81),
        ] {
            assert_eq!(
                decode(&event("Ntfs", 55, data), target),
                Ok(SourceEvent::Unrelated)
            );
        }
    }
}

#[test]
fn only_scalar_identity_fields_in_the_template_can_match() {
    for body in [
        r#"<EventData><Data Name="DiskNumber">8</Data><Data>\Device\Harddisk80\DR8</Data></EventData>"#,
        r#"<EventData><Data Name="DiskNumber">8<x/>0</Data></EventData>"#,
        r#"<EventData><Data Name="DiskNumber">8<!--split-->0</Data></EventData>"#,
        r#"<EventData><Message><Data>\Device\Harddisk8\DR1</Data></Message></EventData>"#,
        r#"<UserData><Message><DiskNumber>8</DiskNumber></Message></UserData>"#,
        r#"<UserData><DiskError><FileName><DiskNumber>8</DiskNumber></FileName></DiskError></UserData>"#,
        r#"<UserData><DiskError><Data>\Device\Harddisk8\DR42</Data></DiskError></UserData>"#,
        r#"<UserData><DiskError><DiskNumber>80</DiskNumber><DiskNumber>8</DiskNumber></DiskError></UserData>"#,
        r#"<EventData><Data>8</Data><Data Name="DeviceName">\Device\Harddisk80\DR8</Data></EventData>"#,
    ] {
        let xml = event("disk", 51, "").replace("<EventData></EventData>", body);
        assert_eq!(
            decode(&xml, Target::Disk(8)),
            Ok(SourceEvent::Unrelated),
            "{body}"
        );
    }
}

#[test]
fn prefixed_userdata_and_classic_fields_can_identify_the_same_target() {
    for body in [
        r#"<UserData><d:DiskError xmlns:d="urn:test"><d:Data Name="DiskNumber">8</d:Data></d:DiskError></UserData>"#,
        r#"<UserData><DiskNumber>8</DiskNumber></UserData>"#,
        r#"<EventData><Data Name="DeviceName">\DEVICE\Harddisk8\DR81</Data><Data Name="DiskNumber">8</Data></EventData>"#,
    ] {
        let xml = event("disk", 51, "").replace("<EventData></EventData>", body);
        assert_eq!(
            decode(&xml, Target::Disk(8)),
            Ok(SourceEvent::WindowsFault(51))
        );
    }
}

#[test]
fn ntstatus_zero_is_exact_and_applies_to_the_correct_template_only() {
    for (id, field) in [(140, "Error"), (150, "FailureStatus")] {
        for zero in ["0", " 0X00000000 ", "00000000000"] {
            let data =
                format!(r#"<Data Name="{field}">{zero}</Data><Data Name="VolumeName">Q:</Data>"#);
            let xml = event("Microsoft-Windows-Ntfs", id, &data);
            assert_eq!(
                decode(&xml, Target::Drive(b'Q')),
                Ok(SourceEvent::Unrelated)
            );
        }
        let data = format!(
            r#"<Data Name="VolumeName">Q:</Data><Data Name="{field}">0xc0000185</Data><Data Name="WorkerStatus">0</Data>"#
        );
        let xml = event("Microsoft-Windows-Ntfs", id, &data);
        assert_eq!(
            decode(&xml, Target::Drive(b'Q')),
            Ok(SourceEvent::WindowsFault(id))
        );
    }
}

#[test]
fn ambiguous_system_metadata_fails_closed() {
    let xml = event("disk", 51, r#"<Data Name="DiskNumber">8</Data>"#);
    for invalid in [
        xml.replace("</System>", "<EventID>7</EventID></System>"),
        xml.replace("</System>", "</System><System/>"),
        xml.replace("51</EventID>", "51<x/>1</EventID>"),
    ] {
        assert_eq!(decode(&invalid, Target::Disk(8)), Err(()));
    }
}
