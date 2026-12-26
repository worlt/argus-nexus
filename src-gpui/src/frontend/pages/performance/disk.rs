//! Disk performance overview view and disk title/medium helpers.
use super::super::super::*;
use super::{Device, HALF_MIN, fmt_capacity, missing};
use charts::{ChartHeight, Line, Look, MetricFormat, RateScale, Scale};

pub(super) fn disk_title(info: &argus_core::hardware::DiskInfo) -> String {
    if info.volumes.is_empty() {
        tr!("performance.disk.title", index = info.index)
    } else {
        tr!(
            "performance.disk.titleVolumes",
            index = info.index,
            volumes = info.volumes.join(" ")
        )
    }
}

/// A disk's medium and bus, e.g. "SSD (NVMe)".
pub(super) fn disk_kind(info: &argus_core::hardware::DiskInfo) -> String {
    let bus = match info.bus {
        "nvme" => "NVMe",
        "usb" => "USB",
        "sata" => "SATA",
        "ata" => "ATA",
        "scsi" => "SCSI",
        "sas" => "SAS",
        "raid" => "RAID",
        _ => "",
    };
    let media = match info.ssd {
        Some(true) => "SSD".into(),
        Some(false) => "HDD".into(),
        None if info.removable => label("performance.disk.removableMedia"),
        None => String::new(),
    };
    [
        media,
        if bus.is_empty() {
            String::new()
        } else {
            format!("({bus})")
        },
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" ")
}

impl Desktop {
    pub(super) fn disk_view(
        &self,
        device: &Device,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let p = self.nav.palette;
        let Some(disk) = self
            .snapshot
            .as_deref()
            .and_then(|snap| snap.hardware.disks.get(device.index))
        else {
            return Vec::new();
        };
        let info = &disk.info;
        let details = self.perf.disk_page == DiskPage::Details;
        let choices = DiskPage::ALL
            .iter()
            .map(|&page| {
                (
                    if page == DiskPage::Space {
                        label("performance.space.title")
                    } else {
                        label(&format!("performance.disk.page.{page}"))
                    },
                    None,
                    FrontendAction::Preference("diskPage".into(), json!(page)),
                    self.perf.disk_page == page,
                )
            })
            .collect::<Vec<_>>();
        let width = self.detail_width(window);
        let separate = width < 505. || info.volumes.len() > 3;
        let pages = if width < 370. {
            let mut buttons = div().flex().flex_wrap().items_center().gap(px(4.));
            for (i, (text, _, action, selected)) in choices.into_iter().enumerate() {
                use widgets::Tone;
                buttons = buttons.child(
                    self.btn_small(
                        format!("disk-page-{i}"),
                        text,
                        None,
                        if selected { Tone::Accent } else { Tone::Plain },
                    )
                    .on_click(cx.listener(move |this, _, w, cx| this.act(action.clone(), w, cx))),
                );
            }
            buttons.into_any_element()
        } else {
            self.segments("disk-page", choices, cx)
        };
        let controls = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(pages)
            .when_some(details.then_some(u64::from(info.index)), |d, index| {
                d.child(self.disk_refresh_button(index, cx))
            })
            .into_any_element();
        let title =
            |controls| self.perf_head(device.title.clone(), Some(device.model.clone()), controls);
        let head = if separate {
            div()
                .flex()
                .flex_col()
                .flex_shrink_0()
                .child(title(None))
                .child(controls)
                .mb(px(8.))
                .into_any_element()
        } else {
            title(Some(controls))
        };
        if details {
            return vec![head, self.disk_details(device, window, cx)];
        }
        if self.perf.disk_page == DiskPage::Space {
            return vec![head, self.space_view(window, cx)];
        }
        let counter_volumes = disk.performance_volumes.as_deref().unwrap_or(&[]);
        let volume_note = (!counter_volumes.is_empty()).then(|| {
            let volumes = counter_volumes.join(&label("common.listSeparator"));
            if counter_volumes.len() == 1 {
                tr!("performance.disk.volumeCounters", volumes = volumes)
            } else {
                tr!("performance.disk.volumeCountersMultiple", volumes = volumes)
            }
        });
        let head = div()
            .flex()
            .flex_col()
            .child(head)
            .when(
                disk.active.is_none()
                    && disk.read.is_none()
                    && disk.write.is_none()
                    && disk.response_ms.is_none(),
                |d| {
                    d.child(
                        div()
                            .mt(px(6.))
                            .text_size(theme::font(12.))
                            .text_color(p.muted)
                            .child(label("performance.disk.performanceUnavailable")),
                    )
                },
            )
            .when_some(volume_note, |d, note| {
                d.child(
                    div()
                        .mt(px(6.))
                        .text_size(theme::font(12.))
                        .text_color(p.muted)
                        .child(note),
                )
            })
            .into_any_element();
        let prefix = format!("hardware.disks.{}", device.index);
        let mut stats = vec![
            self.stat(
                label("performance.disk.activeTime"),
                disk.active
                    .map(f64::from)
                    .map(|v| format!("{}", v.round()))
                    .unwrap_or_else(missing),
                disk.active.is_some().then(|| "%".into()),
                None,
            ),
            self.stat(
                label("performance.disk.responseTime"),
                disk.response_ms
                    .map(f64::from)
                    .map(|v| crate::regional::number!("{v:.1}"))
                    .unwrap_or_else(missing),
                disk.response_ms
                    .is_some()
                    .then(|| label("performance.disk.ms")),
                None,
            ),
            self.stat_parts(
                label("performance.disk.readSpeed"),
                disk.read
                    .map(|v| charts::byte_rate(v as f64))
                    .unwrap_or_else(missing),
            ),
            self.stat_parts(
                label("performance.disk.writeSpeed"),
                disk.write
                    .map(|v| charts::byte_rate(v as f64))
                    .unwrap_or_else(missing),
            ),
        ];
        if let Some(celsius) = disk.temperature.map(f64::from).filter(|v| *v != 0.) {
            stats.push(self.stat(
                label("common.resource.temperature"),
                format!("{}", celsius.round()),
                Some("°C".into()),
                None,
            ));
        }
        let plain = |value: String| div().child(value).into_any_element();
        let volumes = info.volumes.join(" ");
        let kind = disk_kind(info);
        let mut rows = vec![
            (
                label("performance.disk.capacity"),
                plain(if info.size > 0 {
                    fmt_capacity(info.size as f64)
                } else {
                    missing()
                }),
            ),
            (
                label("performance.disk.type"),
                plain(if kind.is_empty() { missing() } else { kind }),
            ),
            (
                label("performance.disk.volumes"),
                plain(if volumes.is_empty() {
                    label("common.none")
                } else {
                    volumes
                }),
            ),
        ];
        if info.removable {
            rows.push((
                label("performance.disk.removable"),
                plain(label("performance.disk.yes")),
            ));
        }
        if let Some(warning) = disk.temperature_warning.map(f64::from).filter(|v| *v > 0.) {
            rows.push((
                label("performance.disk.warningTemperature"),
                plain(format!("{warning} °C")),
            ));
        }
        vec![
            head,
            self.chart_view(
                "disk-active",
                &[Line::new(format!("{prefix}.active"), p.io)],
                Some(Scale::Fixed(100.)),
                ChartHeight::Fill,
                Look::boxed(label("performance.disk.activeTime"))
                    .top("100%")
                    .format(MetricFormat::RoundPercent)
                    .min_height(px(HALF_MIN)),
                cx,
            ),
            div()
                .mt(px(18.))
                .flex_1()
                .flex()
                .flex_col()
                .child(
                    self.chart_view(
                        "disk-rate",
                        &[
                            Line::new(format!("{prefix}.read"), p.io)
                                .label(label("performance.disk.read")),
                            Line::new(format!("{prefix}.write"), p.io)
                                .dashed()
                                .label(label("performance.disk.write")),
                        ],
                        Some(Scale::Rate(RateScale::Disk)),
                        ChartHeight::Fill,
                        Look::boxed(label("performance.disk.transferRate"))
                            .format(MetricFormat::ByteRate)
                            .min_height(px(HALF_MIN))
                            .legend(vec![
                                (label("performance.disk.read"), false),
                                (label("performance.disk.write"), true),
                            ]),
                        cx,
                    ),
                )
                .into_any_element(),
            self.perf_stats(stats, rows, false, window),
        ]
    }
}
