//! Read-only imported Argus history snapshot source switching and strip UI.

use super::*;
use crate::frontend::widgets::Tone;

fn format_day_utc(ms: i64) -> Option<String> {
    let dt = time::OffsetDateTime::from_unix_timestamp(ms.div_euclid(1000)).ok()?;
    Some(format!(
        "{:04}-{:02}-{:02}",
        dt.year(),
        u8::from(dt.month()),
        dt.day()
    ))
}

impl Desktop {
    /// Routes a system history read command to the active imported snapshot when one is selected.
    pub(super) fn history_source_command(
        &self,
        command: crate::app_command::AppCommand,
    ) -> crate::app_command::AppCommand {
        use crate::app_command::AppCommand;
        let Some(tx_id) = self.perf.active_snapshot_tx.clone() else {
            return command;
        };
        match command {
            AppCommand::HistoryRange => AppCommand::SnapshotHistoryRange { tx_id },
            AppCommand::HistoryChannels { from, to } => {
                AppCommand::SnapshotHistoryChannels { tx_id, from, to }
            }
            AppCommand::HistoryPoints {
                from,
                to,
                bucket,
                origin,
                keys,
            } => AppCommand::SnapshotHistoryPoints {
                tx_id,
                from,
                to,
                bucket,
                origin,
                keys,
            },
            AppCommand::HistoryFrame { ts } => AppCommand::SnapshotHistoryFrame { tx_id, ts },
            AppCommand::HistoryTable {
                from,
                to,
                trend,
                points,
            } => AppCommand::SnapshotHistoryTable {
                tx_id,
                from,
                to,
                trend,
                points,
            },
            other => other,
        }
    }

    /// Switches between Nexus current history (`None`) and an imported Argus snapshot (`Some(tx_id)`).
    /// Clears cached history data so dates and readings never mix across sources, and never starts
    /// live observation or recording.
    pub(in crate::frontend) fn select_history_snapshot(
        &mut self,
        tx_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.perf.history.source == Source::System && self.perf.active_snapshot_tx == tx_id {
            return;
        }
        if self.perf.history.source != Source::System {
            self.set_history_page(Source::System);
        }
        self.perf.active_snapshot_tx = tx_id;
        self.perf.active_snapshot_end = None;
        self.perf.snapshot_error = None;

        let h = &mut self.perf.history;
        h.points = None;
        h.overview = None;
        h.previous = None;
        h.stash.clear();
        h.channels.clear();
        h.frame = crate::frontend::held::Heard::NotYet;
        h.table = None;
        h.trends = None;
        h.curves.clear();
        h.first = None;
        h.pin = None;
        h.pin_lane = None;
        h.selection = None;
        h.tip = None;
        h.tip_for = None;
        h.picker = None;
        h.channels_asked = None;
        h.range_asked = None;
        h.points_asked = None;
        h.points_again = false;
        h.overview_asked = None;
        h.frame_at = None;
        h.ranges_asked.clear();
        h.table_cache = None;
        h.glides.clear();
        h.gliding = None;
        self.held.forget(&Answer::HistoryDays);
        self.held.forget(&Answer::HistoryEvents);
        self.history_catalogue();

        if self.perf.active_snapshot_tx.is_some() {
            self.perf.history.follow = false;
        } else {
            let saved = self
                .prefs
                .get::<String>(&Source::System.pref("range"), "5m".into());
            let clock = self.history_clock();
            self.perf.history.set_range(Range::parse(&saved), clock);
            self.perf.history.settle();
        }

        self.load_history(window, cx);
        self.history_redraw(window, cx);
        cx.notify();
    }

    pub(super) fn history_snapshot_strip(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.nav.palette;
        let active_tx = self.perf.active_snapshot_tx.clone();
        let snapshots = self.perf.history_snapshots.clone();
        let busy_import = self.overlay.busy.contains("historySnapshotBrowse")
            || self.overlay.busy.contains("historySnapshotImport");
        let busy_remove = self.overlay.busy.contains("historySnapshotRemove");
        let error = self.perf.snapshot_error.clone();

        let current_tone = if active_tx.is_none() {
            Tone::Accent
        } else {
            Tone::Ghost
        };
        let current_btn = self
            .btn(
                "history-source-current",
                label("history.snapshot.sourceCurrent"),
                None,
                current_tone,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.select_history_snapshot(None, window, cx);
            }));

        let mut source_row = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.muted)
                    .child(label("history.snapshot.sourceLabel")),
            )
            .child(current_btn);

        for snap in &snapshots {
            let tx_id = snap.tx_id.clone();
            let is_active = active_tx.as_deref() == Some(tx_id.as_str());
            let tone = if is_active { Tone::Accent } else { Tone::Ghost };
            let title = if let (Some(first), Some(last)) = (
                format_day_utc(snap.range_start_ms),
                format_day_utc(snap.range_end_ms),
            ) {
                if first == last {
                    format!(
                        "{} ({first})",
                        tr!("history.snapshot.item", days = snap.day_count)
                    )
                } else {
                    format!(
                        "{} ({first}–{last})",
                        tr!("history.snapshot.item", days = snap.day_count)
                    )
                }
            } else {
                tr!("history.snapshot.item", days = snap.day_count)
            };
            let btn_id = format!("history-source-snap-{tx_id}");
            let btn = self.btn(btn_id, title, None, tone).on_click(cx.listener(
                move |this, _, window, cx| {
                    this.select_history_snapshot(Some(tx_id.clone()), window, cx);
                },
            ));
            source_row = source_row.child(btn);
        }

        let import_label = if busy_import {
            label("history.snapshot.importing")
        } else {
            label("history.snapshot.import")
        };
        let import_btn = self
            .btn("history-snapshot-import", import_label, None, Tone::Ghost)
            .disabled(busy_import || busy_remove)
            .on_click(cx.listener(|this, _, window, cx| {
                this.perf.snapshot_error = None;
                this.overlay.busy.insert("historySnapshotBrowse".into());
                this.request(
                    crate::app_command::AppCommand::PickPath {
                        folder: true,
                        task: None,
                    },
                    None,
                    crate::app_command::RequestMeta::default(),
                    window,
                    cx,
                );
                cx.notify();
            }));
        source_row = source_row.child(import_btn);

        let mut container = div()
            .w_full()
            .min_w_0()
            .px(px(10.))
            .py(px(8.))
            .rounded(px(8.))
            .bg(p.layer)
            .border_1()
            .border_color(p.stroke)
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(source_row);

        if let Some(tx_id) = active_tx {
            let remove_label = if busy_remove {
                label("history.snapshot.removing")
            } else {
                label("history.snapshot.remove")
            };
            let remove_btn = self
                .btn("history-snapshot-remove", remove_label, None, Tone::Danger)
                .disabled(busy_import || busy_remove)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.perf.snapshot_error = None;
                    this.overlay.busy.insert("historySnapshotRemove".into());
                    this.request(
                        crate::app_command::AppCommand::RemoveHistorySnapshot {
                            tx_id: tx_id.clone(),
                        },
                        None,
                        crate::app_command::RequestMeta::default(),
                        window,
                        cx,
                    );
                    cx.notify();
                }));

            container = container.child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .text_size(px(12.))
                            .text_color(p.muted)
                            .child(label("history.snapshot.banner")),
                    )
                    .child(remove_btn),
            );
        }

        if let Some(err) = error {
            container = container.child(
                div()
                    .w_full()
                    .min_w_0()
                    .text_size(px(12.))
                    .text_color(p.danger)
                    .child(err),
            );
        }

        container.into_any_element()
    }
}
