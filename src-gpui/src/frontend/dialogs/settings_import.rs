//! Settings and UI preferences import preview, independent per-unit commit,
//! and conditional undo modal (`kind == "settingsImport"`).

use std::collections::BTreeMap;

use argus_app::settings_import::{
    DiffKind, ExclusionReason, ImportSelection, ImportUnit, UnitPreview,
};
use gpui_kit::component::dialog::Dialog;
use widgets::{Field, Tone};

use super::*;
use crate::commands::{
    SettingsImportCommitReply, SettingsImportPreviewReply, UnitCommitOutcome, UnitPreviewOutcome,
};

#[derive(Default)]
pub(in crate::frontend) struct SettingsImportState {
    pub preview: Option<SettingsImportPreviewReply>,
    pub settings_selection: ImportSelection,
    pub preferences_selection: ImportSelection,
    pub commit_result: Option<SettingsImportCommitReply>,
    pub settings_undone: bool,
    pub preferences_undone: bool,
    pub settings_undo_error: Option<String>,
    pub preferences_undo_error: Option<String>,
    pub error: Option<String>,
}

impl SettingsImportState {
    pub fn reset_for_preview(&mut self) {
        self.preview = None;
        self.settings_selection = ImportSelection::default();
        self.preferences_selection = ImportSelection::default();
        self.commit_result = None;
        self.settings_undone = false;
        self.preferences_undone = false;
        self.settings_undo_error = None;
        self.preferences_undo_error = None;
        self.error = None;
    }

    pub fn has_selected_changes(&self) -> bool {
        let Some(preview) = &self.preview else {
            return false;
        };
        let settings_selected = match &preview.settings {
            UnitPreviewOutcome::Ready { preview } => !preview
                .selected_changes(&self.settings_selection)
                .is_empty(),
            _ => false,
        };
        let prefs_selected = match &preview.preferences {
            UnitPreviewOutcome::Ready { preview } => !preview
                .selected_changes(&self.preferences_selection)
                .is_empty(),
            _ => false,
        };
        settings_selected || prefs_selected
    }
}

fn reason_label(reason: ExclusionReason) -> String {
    match reason {
        ExclusionReason::PathUpdateVersion => label("settings.import.reason.pathUpdateVersion"),
        ExclusionReason::SideEffect => label("settings.import.reason.sideEffect"),
        ExclusionReason::MachineSpecific => label("settings.import.reason.machineSpecific"),
        ExclusionReason::WindowPlacement => label("settings.import.reason.windowPlacement"),
        ExclusionReason::Unknown => label("settings.import.reason.unknown"),
        ExclusionReason::InvalidValue => label("settings.import.reason.invalidValue"),
    }
}

fn import_checkbox_box(checked: bool, p: theme::Palette) -> Div {
    div()
        .size(px(16.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .border_1()
        .border_color(if checked { p.accent } else { p.muted })
        .bg(if checked {
            p.accent
        } else {
            p.background.opacity(0.)
        })
        .when(checked, |d| {
            d.child(icon("CheckIcon", p.on_accent).size(px(11.)))
        })
}

impl Desktop {
    pub(super) fn init_settings_import_dialog(
        &mut self,
        args: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let initial = text(args, "sourceDir");
        self.form("importSource", initial, window, cx);
        if let Some(input) = self.overlay.forms.get("importSource").cloned() {
            self.overlay.input_subscriptions.push(cx.subscribe_in(
                &input,
                window,
                |this, _, event, window, cx| match event {
                    InputEvent::Change => {
                        this.overlay.settings_import.error = None;
                        window.refresh();
                    }
                    InputEvent::PressEnter { .. } => {
                        this.preview_settings_import_action(window, cx);
                    }
                    _ => {}
                },
            ));
        }
        self.overlay.settings_import.error = None;
    }

    pub(in crate::frontend) fn open_settings_import(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_dialog("settingsImport", json!({}), window, cx);
    }

    pub(in crate::frontend) fn browse_settings_import_source(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.overlay.busy.contains("importBrowse") {
            return;
        }
        self.overlay.busy.insert("importBrowse".into());
        self.request(
            crate::app_command::AppCommand::PickPath {
                folder: true,
                task: None,
            },
            None,
            crate::app_command::RequestMeta::default(),
            window,
            cx,
        );
    }

    pub(in crate::frontend) fn preview_settings_import_action(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.overlay.busy.contains("importPreview") || self.overlay.busy.contains("importCommit")
        {
            return;
        }
        let source_dir = self
            .overlay
            .forms
            .get("importSource")
            .map(|v| v.read(cx).value().to_string())
            .unwrap_or_default()
            .trim()
            .to_string();
        if source_dir.is_empty() {
            self.overlay.settings_import.error = Some(label("settings.import.error.emptySource"));
            cx.notify();
            return;
        }
        self.overlay.settings_import.reset_for_preview();
        self.overlay.busy.insert("importPreview".into());
        self.request(
            crate::app_command::AppCommand::PreviewSettingsImport { source_dir },
            None,
            crate::app_command::RequestMeta::default(),
            window,
            cx,
        );
    }

    pub(in crate::frontend) fn commit_settings_import_action(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.overlay.busy.contains("importCommit") || self.overlay.busy.contains("importPreview")
        {
            return;
        }
        let Some(preview) = self.overlay.settings_import.preview.clone() else {
            return;
        };
        let settings_preview = match preview.settings {
            UnitPreviewOutcome::Ready { preview } => Some(preview),
            _ => None,
        };
        let preferences_preview = match preview.preferences {
            UnitPreviewOutcome::Ready { preview } => Some(preview),
            _ => None,
        };
        let settings_selection = settings_preview
            .as_ref()
            .map(|_| self.overlay.settings_import.settings_selection.clone());
        let preferences_selection = preferences_preview
            .as_ref()
            .map(|_| self.overlay.settings_import.preferences_selection.clone());

        self.overlay.settings_import.commit_result = None;
        self.overlay.settings_import.settings_undone = false;
        self.overlay.settings_import.preferences_undone = false;
        self.overlay.settings_import.settings_undo_error = None;
        self.overlay.settings_import.preferences_undo_error = None;
        self.overlay.settings_import.error = None;
        self.overlay.busy.insert("importCommit".into());

        self.request(
            crate::app_command::AppCommand::CommitSettingsImport {
                source_dir: preview.source_dir,
                settings_preview,
                settings_selection,
                preferences_preview,
                preferences_selection,
            },
            None,
            crate::app_command::RequestMeta::default(),
            window,
            cx,
        );
    }

    pub(in crate::frontend) fn undo_settings_import_action(
        &mut self,
        unit: ImportUnit,
        tx_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let busy_key = match unit {
            ImportUnit::Settings => "importUndoSettings",
            ImportUnit::Preferences => "importUndoPreferences",
        };
        if self.overlay.busy.contains(busy_key) {
            return;
        }
        match unit {
            ImportUnit::Settings => self.overlay.settings_import.settings_undo_error = None,
            ImportUnit::Preferences => self.overlay.settings_import.preferences_undo_error = None,
        }
        self.overlay.busy.insert(busy_key.into());
        self.request(
            crate::app_command::AppCommand::UndoSettingsImport { unit, tx_id },
            None,
            crate::app_command::RequestMeta::default(),
            window,
            cx,
        );
    }

    pub(super) fn settings_import_dialog(
        &mut self,
        dialog: Dialog,
        modal: &Modal,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Dialog {
        let p = self.nav.palette;
        let preview_busy = self.overlay.busy.contains("importPreview");
        let commit_busy = self.overlay.busy.contains("importCommit");
        let browse_busy = self.overlay.busy.contains("importBrowse");
        let any_busy = preview_busy || commit_busy;

        let source_input = self
            .overlay
            .forms
            .get("importSource")
            .cloned()
            .map(|input| {
                self.text_field(
                    &input,
                    widgets::input(&input).readonly(any_busy),
                    Field::Boxed,
                    label("settings.import.sourcePlaceholder").into(),
                    !any_busy,
                    window,
                    cx,
                )
            });

        let browse_btn = self
            .btn(
                "import-browse",
                label("settings.import.browse"),
                None,
                Tone::Ghost,
            )
            .disabled(any_busy || browse_busy)
            .on_click(cx.listener(|this, _, window, cx| {
                this.browse_settings_import_source(window, cx);
            }));

        let preview_btn = self
            .btn(
                "import-preview",
                label("settings.import.preview"),
                None,
                Tone::Ghost,
            )
            .disabled(any_busy)
            .on_click(cx.listener(|this, _, window, cx| {
                this.preview_settings_import_action(window, cx);
            }));

        let mut body = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .min_w_0()
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(p.muted)
                    .child(label("settings.import.desc")),
            )
            // Source folder row (wraps cleanly on narrow windows)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.ink)
                            .child(label("settings.import.sourceLabel")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.))
                            .min_w_0()
                            .children(
                                source_input.map(|el| div().flex_1().min_w(px(180.)).child(el)),
                            )
                            .child(browse_btn)
                            .child(div().relative().child(preview_btn).child(
                                crate::frontend::layout::anchor_probe(
                                    "import-preview",
                                    self.nav.anchors.clone(),
                                ),
                            )),
                    ),
            )
            // Explicit history-excluded-by-default notice
            .child(
                div()
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.layer)
                    .text_size(px(12.))
                    .text_color(p.muted)
                    .child(label("settings.import.historyNote")),
            );

        if let Some(error) = &self.overlay.settings_import.error {
            body = body.child(
                div()
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(p.danger)
                    .text_size(px(12.5))
                    .text_color(p.danger)
                    .child(error.clone()),
            );
        }

        if let Some(preview_reply) = self.overlay.settings_import.preview.clone() {
            let commit_result = self.overlay.settings_import.commit_result.clone();
            let settings_undone = self.overlay.settings_import.settings_undone;
            let settings_undo_error = self.overlay.settings_import.settings_undo_error.clone();
            let preferences_undone = self.overlay.settings_import.preferences_undone;
            let preferences_undo_error =
                self.overlay.settings_import.preferences_undo_error.clone();
            let settings_card = self.render_import_unit_card(
                ImportUnit::Settings,
                &preview_reply.settings,
                commit_result.as_ref().and_then(|r| r.settings.as_ref()),
                settings_undone,
                settings_undo_error.as_deref(),
                self.overlay.busy.contains("importUndoSettings"),
                any_busy,
                cx,
            );
            let prefs_card = self.render_import_unit_card(
                ImportUnit::Preferences,
                &preview_reply.preferences,
                commit_result.as_ref().and_then(|r| r.preferences.as_ref()),
                preferences_undone,
                preferences_undo_error.as_deref(),
                self.overlay.busy.contains("importUndoPreferences"),
                any_busy,
                cx,
            );
            body = body.child(settings_card).child(prefs_card);
        }

        let can_commit = self.overlay.settings_import.has_selected_changes() && !any_busy;
        let close_btn = self
            .btn(
                format!("modal-{}-close", modal.id),
                label("common.close"),
                None,
                Tone::Ghost,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.close_overlay(window, cx);
            }));

        let commit_btn = self
            .btn(
                format!("modal-{}-primary", modal.id),
                label("settings.import.commit"),
                None,
                Tone::Accent,
            )
            .disabled(!can_commit)
            .on_click(cx.listener(|this, _, window, cx| {
                this.commit_settings_import_action(window, cx);
            }));

        let commit_btn =
            div()
                .relative()
                .child(commit_btn)
                .child(crate::frontend::layout::anchor_probe(
                    "import-commit",
                    self.nav.anchors.clone(),
                ));

        dialog
            .title(label("settings.import.title"))
            .child(self.dialog_body(modal.id).child(body))
            .footer(
                self.measure(modal.id, 1).child(
                    self.dialog_footer()
                        .flex_wrap()
                        .child(close_btn)
                        .child(commit_btn),
                ),
            )
    }

    #[allow(clippy::too_many_arguments)]
    fn render_import_unit_card(
        &mut self,
        unit: ImportUnit,
        outcome: &UnitPreviewOutcome,
        commit_outcome: Option<&UnitCommitOutcome>,
        undone: bool,
        undo_error: Option<&str>,
        undo_busy: bool,
        disabled: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.nav.palette;
        let title_key = match unit {
            ImportUnit::Settings => "settings.import.unit.settings",
            ImportUnit::Preferences => "settings.import.unit.preferences",
        };
        let unit_tag = unit.unit_tag();

        let mut card = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .min_w_0()
            .rounded(px(6.))
            .border_1()
            .border_color(p.stroke)
            .bg(p.layer)
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child(label(title_key)),
            );

        match outcome {
            UnitPreviewOutcome::NotFound => {
                card = card.child(
                    div()
                        .text_size(px(12.))
                        .text_color(p.muted)
                        .child(label("settings.import.status.notFound")),
                );
            }
            UnitPreviewOutcome::Error { message, .. } => {
                card = card.child(
                    div()
                        .text_size(px(12.))
                        .text_color(p.danger)
                        .child(message.clone()),
                );
            }
            UnitPreviewOutcome::Ready { preview } => {
                card = self.render_unit_preview_details(card, unit, preview, disabled, cx);
            }
        }

        // Independent per-unit commit result & conditional undo button
        if let Some(outcome) = commit_outcome {
            match outcome {
                UnitCommitOutcome::Committed {
                    tx_id,
                    applied_keys,
                } => {
                    if undone {
                        card = card.child(
                            div()
                                .text_size(px(12.))
                                .text_color(p.accent)
                                .child(label("settings.import.status.undone")),
                        );
                    } else {
                        let tx_id_clone = tx_id.clone();
                        let undo_btn = self
                            .btn(
                                format!("import-undo-{unit_tag}"),
                                label("settings.import.undo"),
                                None,
                                Tone::Ghost,
                            )
                            .disabled(undo_busy || disabled)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.undo_settings_import_action(
                                    unit,
                                    tx_id_clone.clone(),
                                    window,
                                    cx,
                                );
                            }));
                        let undo_btn = div().relative().child(undo_btn).child(
                            crate::frontend::layout::anchor_probe(
                                format!("import-undo-{unit_tag}"),
                                self.nav.anchors.clone(),
                            ),
                        );
                        card = card.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .pt(px(4.))
                                .border_t_1()
                                .border_color(p.stroke)
                                .child(div().text_size(px(12.)).text_color(p.accent).child(tr!(
                                    "settings.import.status.committed",
                                    count = applied_keys.len()
                                )))
                                .child(undo_btn),
                        );
                    }
                }
                UnitCommitOutcome::NoOp => {
                    card = card.child(
                        div()
                            .text_size(px(12.))
                            .text_color(p.muted)
                            .child(label("settings.import.status.noChanges")),
                    );
                }
                UnitCommitOutcome::Failed { message, .. } => {
                    card = card.child(
                        div()
                            .text_size(px(12.))
                            .text_color(p.danger)
                            .child(tr!("settings.import.status.failed", error = message)),
                    );
                }
            }
        }

        if let Some(err) = undo_error {
            card = card.child(
                div()
                    .text_size(px(12.))
                    .text_color(p.danger)
                    .child(err.to_string()),
            );
        }

        card.into_any_element()
    }

    fn render_unit_preview_details(
        &mut self,
        mut card: Div,
        unit: ImportUnit,
        preview: &UnitPreview,
        disabled: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.nav.palette;
        let unit_tag = unit.unit_tag();
        let selection = match unit {
            ImportUnit::Settings => &self.overlay.settings_import.settings_selection,
            ImportUnit::Preferences => &self.overlay.settings_import.preferences_selection,
        };
        let include_missing = selection.include_missing;
        let overwrite_keys = selection.overwrite_keys.clone();

        let missing_count = preview
            .diffs
            .iter()
            .filter(|d| d.kind == DiffKind::FillMissing)
            .count();
        let conflicts: Vec<&str> = preview
            .diffs
            .iter()
            .filter(|d| d.kind == DiffKind::Conflict)
            .map(|d| d.key.as_str())
            .collect();
        let unchanged_count = preview
            .diffs
            .iter()
            .filter(|d| d.kind == DiffKind::Unchanged)
            .count();

        if missing_count > 0 {
            let focus = self.focus_for(&format!("import-missing-{unit_tag}"), cx);
            card = card.child(
                div()
                    .id(SharedString::from(format!("import-missing-{unit_tag}")))
                    .track_focus(&focus)
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .cursor_pointer()
                    .when(!disabled, |d| {
                        d.on_click(cx.listener(move |this, _, _, cx| {
                            let sel = match unit {
                                ImportUnit::Settings => {
                                    &mut this.overlay.settings_import.settings_selection
                                }
                                ImportUnit::Preferences => {
                                    &mut this.overlay.settings_import.preferences_selection
                                }
                            };
                            sel.include_missing = !sel.include_missing;
                            cx.notify();
                        }))
                    })
                    .child(import_checkbox_box(include_missing, p))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(p.ink)
                            .child(tr!("settings.import.fillMissing", count = missing_count)),
                    ),
            );
        }

        if !conflicts.is_empty() {
            let mut conflict_list = div().flex().flex_col().gap(px(4.)).child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.ink)
                    .child(label("settings.import.conflictsTitle")),
            );
            for &key in &conflicts {
                let key_owned = key.to_string();
                let checked = overwrite_keys.contains(key);
                let focus = self.focus_for(&format!("import-conflict-{unit_tag}-{key}"), cx);
                conflict_list = conflict_list.child(
                    div()
                        .id(SharedString::from(format!(
                            "import-conflict-{unit_tag}-{key}"
                        )))
                        .track_focus(&focus)
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .pl(px(8.))
                        .cursor_pointer()
                        .when(!disabled, |d| {
                            let key_click = key_owned.clone();
                            d.on_click(cx.listener(move |this, _, _, cx| {
                                let sel = match unit {
                                    ImportUnit::Settings => {
                                        &mut this.overlay.settings_import.settings_selection
                                    }
                                    ImportUnit::Preferences => {
                                        &mut this.overlay.settings_import.preferences_selection
                                    }
                                };
                                if !sel.overwrite_keys.remove(&key_click) {
                                    sel.overwrite_keys.insert(key_click.clone());
                                }
                                cx.notify();
                            }))
                        })
                        .child(import_checkbox_box(checked, p))
                        .child(div().text_size(px(12.)).text_color(p.ink).child(key_owned)),
                );
            }
            card = card.child(conflict_list);
        }

        if unchanged_count > 0 {
            card = card.child(div().text_size(px(12.)).text_color(p.muted).child(tr!(
                "settings.import.unchangedCount",
                count = unchanged_count
            )));
        }

        if missing_count == 0 && conflicts.is_empty() && unchanged_count == 0 {
            card = card.child(
                div()
                    .text_size(px(12.))
                    .text_color(p.muted)
                    .child(label("settings.import.status.noChanges")),
            );
        }

        if !preview.excluded.is_empty() {
            let mut by_reason: BTreeMap<u8, (ExclusionReason, Vec<&str>)> = BTreeMap::new();
            for item in &preview.excluded {
                let order = match item.reason {
                    ExclusionReason::SideEffect => 0,
                    ExclusionReason::PathUpdateVersion => 1,
                    ExclusionReason::WindowPlacement => 2,
                    ExclusionReason::MachineSpecific => 3,
                    ExclusionReason::Unknown => 4,
                    ExclusionReason::InvalidValue => 5,
                };
                by_reason
                    .entry(order)
                    .or_insert_with(|| (item.reason, Vec::new()))
                    .1
                    .push(item.key.as_str());
            }
            let mut excluded_box = div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .pt(px(4.))
                .border_t_1()
                .border_color(p.stroke)
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.muted)
                        .child(tr!(
                            "settings.import.excludedTitle",
                            count = preview.excluded.len()
                        )),
                );
            for (_, (reason, keys)) in by_reason {
                let summary = format!("{} ({})", reason_label(reason), keys.join(", "));
                excluded_box = excluded_box.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(p.muted)
                        .pl(px(8.))
                        .child(summary),
                );
            }
            card = card.child(excluded_box);
        }

        card
    }
}
