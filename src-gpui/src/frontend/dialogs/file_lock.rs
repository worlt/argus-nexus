//! The file-lock dialog: paths dropped or picked, the processes holding them,
//! and ending them (the desktop's own Explorer is restarted instead).
use super::*;
use crate::explorer::Identity;
use argus_core::filelock::{LockReport, Locker};

#[derive(Debug, PartialEq)]
enum LockerReply {
    Keep,
    Retry(Vec<String>),
    Discard,
}

fn locker_reply(paths: &[Value], sent: Option<u64>, current: u64) -> LockerReply {
    if paths.is_empty() {
        LockerReply::Discard
    } else if sent == Some(current) {
        LockerReply::Keep
    } else {
        LockerReply::Retry(
            paths
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
        )
    }
}

/// A locker's action button.
#[derive(Clone, Copy, Debug, PartialEq)]
struct LockerAction {
    /// The desktop's own Explorer: restarted rather than ended, so the desktop
    /// and taskbar come back.
    restart: bool,
    /// Locale key of the label.
    text: &'static str,
    glyph: &'static str,
    danger: bool,
    disabled: bool,
}

/// The action for `locker`, given the desktop shell (`desktop_shell`) and
/// whether an Explorer restart is under way.
fn locker_action(locker: &Locker, shell: Option<&Identity>, restarting: bool) -> LockerAction {
    let restart = shell
        .is_some_and(|shell| shell.pid == locker.pid && shell.create_time == locker.create_time);
    LockerAction {
        restart,
        text: match (restart, restarting) {
            (false, _) => "fileLock.end",
            (true, false) => "tasks.explorer.restart",
            (true, true) => "tasks.explorer.restarting",
        },
        glyph: if restart { "RestartIcon" } else { "EndIcon" },
        danger: !restart,
        disabled: locker.create_time.raw() <= 0 || (restart && restarting),
    }
}

/// A path typed or pasted into the dialog, as a full Windows path, or the
/// locale key of what is wrong with it. Accepts the quotes of Explorer's
/// "Copy as path" and of web pages (straight, curly or corner, even on one
/// side), `file:` URLs, `%VARIABLE%` names, forward slashes and the doubled
/// backslashes of code samples.
fn typed_lock_path(raw: &str) -> Result<String, &'static str> {
    typed_lock_path_with(raw, |name| std::env::var(name).ok())
}

/// [`typed_lock_path`] with the environment lookup passed in, for tests.
fn typed_lock_path_with(
    raw: &str,
    env: impl Fn(&str) -> Option<String>,
) -> Result<String, &'static str> {
    let text = unquote_path(raw);
    if text.is_empty() {
        return Err("fileLock.error.emptyPath");
    }
    // A URL's `%20` escapes are decoded, so its `%` are no variable names.
    let text = file_url_path(text).unwrap_or_else(|| expand_env_vars(text, env));
    let path = collapse_backslashes(&text.replace('/', "\\"));
    // `D:` alone, `D:folder` and `folder\file` depend on a current directory.
    if !std::path::Path::new(&path).is_absolute() {
        return Err("fileLock.error.relativePath");
    }
    Ok(path)
}

/// The text inside any layers of quotes and spaces. A full path never starts
/// with a quote, so a leading quote always goes. Paired curly quotes use
/// different opening and closing characters.
fn unquote_path(raw: &str) -> &str {
    let mut text = raw.trim();
    loop {
        let Some(first) = text.chars().next() else {
            return text;
        };
        let close = match first {
            '"' | '\'' => first,
            '“' => '”',
            '‘' => '’',
            '「' => '」',
            _ => {
                let Some(rest) = text.strip_suffix(['"', '\'', '”', '’', '」']) else {
                    return text;
                };
                text = rest.trim();
                continue;
            }
        };
        let Some(rest) = text.strip_prefix(first) else {
            return text;
        };
        let rest = rest.strip_suffix(close).unwrap_or(rest);
        let inner = rest;
        text = inner.trim();
    }
}

/// The Windows path of a `file:` URL (`file:///C:/My%20Files`,
/// `file://server/share`), or `None` for other text.
fn file_url_path(text: &str) -> Option<String> {
    if !text.get(..5)?.eq_ignore_ascii_case("file:") {
        return None;
    }
    let path = url::Url::parse(text).ok()?.to_file_path().ok()?;
    path.into_os_string().into_string().ok()
}

/// `%NAME%` replaced by the variable's value; unknown names and lone `%`
/// stay as typed, since `%` is allowed in names.
fn expand_env_vars(text: &str, env: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) if end > 0 => match env(&after[..end]) {
                Some(value) => {
                    out.push_str(&value);
                    rest = &after[end + 1..];
                }
                None => {
                    // The closing `%` may open the next name.
                    out.push('%');
                    out.push_str(&after[..end]);
                    rest = &after[end..];
                }
            },
            _ => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Runs of backslashes as one, keeping the two that open a network or
/// device path (`\\server\share`, `\\?\C:\`).
fn collapse_backslashes(path: &str) -> String {
    let lead = path.len() - path.trim_start_matches('\\').len();
    let mut out = String::from(if lead >= 2 { "\\\\" } else { &path[..lead] });
    for ch in path[lead..].chars() {
        if !(ch == '\\' && out.ends_with('\\')) {
            out.push(ch);
        }
    }
    out
}

/// The lockers "End all" ends, and how many it leaves to their own buttons:
/// the desktop's Explorer (restarted instead), services and critical system
/// processes (ending them can stop Windows or other programs), processes whose
/// start time is unknown (they cannot be ended safely), and Argus itself.
fn bulk_end_targets<'a>(
    lockers: &'a [Locker],
    shell: Option<&Identity>,
    own_pid: u32,
) -> (Vec<&'a Locker>, usize) {
    let mut targets: Vec<&Locker> = Vec::new();
    let mut skipped = 0;
    for locker in lockers {
        if targets
            .iter()
            .any(|t| t.pid == locker.pid && t.create_time == locker.create_time)
        {
            continue;
        }
        let action = locker_action(locker, shell, false);
        if action.restart
            || action.disabled
            || locker.pid == own_pid
            || matches!(locker.kind.as_ref(), "service" | "critical")
        {
            skipped += 1;
        } else {
            targets.push(locker);
        }
    }
    (targets, skipped)
}

impl Desktop {
    pub(in crate::frontend) fn accept_dropped_files(
        &mut self,
        paths: &ExternalPaths,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let paths = paths
            .paths()
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        cx.stop_propagation();
        self.accept_file_paths(paths, window, cx);
    }

    pub(in crate::frontend) fn accept_file_paths(
        &mut self,
        paths: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if paths.is_empty() {
            return;
        }
        match self.overlay.modal.as_ref().map(|modal| modal.kind) {
            Some(ModalKind::FileLock) => self.search_lockers(paths, window, cx),
            None => self.open_dialog("filelock", json!({"paths":paths}), window, cx),
            _ => {}
        }
    }

    /// The dialog's path box (`lockPath`): Enter checks what it holds.
    pub(super) fn init_filelock_dialog(
        &mut self,
        args: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let paths = values(&args["paths"]);
        let initial = match paths {
            [one] => one.as_str().unwrap_or(""),
            _ => "",
        };
        self.form("lockPath", initial, window, cx);
        if let Some(input) = self.overlay.forms.get("lockPath").cloned() {
            self.overlay.input_subscriptions.push(cx.subscribe_in(
                &input,
                window,
                |this, _, event, window, cx| {
                    if let InputEvent::PressEnter { .. } = event {
                        this.check_typed_path(window, cx);
                    }
                },
            ));
        }
    }

    /// Checks the path in the dialog's box, or says what is wrong with it.
    fn check_typed_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(raw) = self
            .overlay
            .forms
            .get("lockPath")
            .map(|input| input.read(cx).value().to_string())
        else {
            return;
        };
        match typed_lock_path(&raw) {
            Ok(path) => self.search_lockers(vec![path], window, cx),
            Err(key) => {
                if let Some(modal) = &mut self.overlay.modal
                    && modal.kind == ModalKind::FileLock
                {
                    modal.error = Some(label(key));
                }
                window.refresh();
            }
        }
    }

    /// Checks the chosen paths for lockers.
    pub(in crate::frontend) fn search_lockers(
        &mut self,
        paths: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if paths.is_empty() {
            return;
        }
        if let Some(modal) = &mut self.overlay.modal
            && modal.kind == ModalKind::FileLock
        {
            modal.args["paths"] = json!(paths);
            modal.error = None;
            // The box shows the path being checked, however it was chosen.
            let shown = match paths.as_slice() {
                [one] => one.clone(),
                _ => String::new(),
            };
            if let Some(input) = self.overlay.forms.get("lockPath")
                && input.read(cx).value() != shown.as_str()
            {
                input.update(cx, |state, cx| state.set_value(shown, window, cx));
            }
        }
        self.overlay.lock_searches += 1;
        self.held.forget(&Answer::Lockers);
        self.request_lockers(paths, window, cx);
        // The desktop's own Explorer is offered a restart instead of an end.
        self.request(
            crate::app_command::AppCommand::DesktopShell,
            Some(Answer::DesktopShell),
            crate::app_command::RequestMeta::default(),
            window,
            cx,
        );
        window.refresh();
    }

    fn request_lockers(&mut self, paths: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.request(
            crate::app_command::AppCommand::FindLockers { paths },
            Some(Answer::Lockers),
            crate::app_command::RequestMeta {
                generation: Some(self.overlay.lock_searches),
                ..Default::default()
            },
            window,
            cx,
        );
    }

    pub(in crate::frontend) fn accept_locker_reply(
        &mut self,
        sent: Option<u64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let paths = self
            .overlay
            .modal
            .iter()
            .chain(self.overlay.below.iter().rev())
            .find(|modal| modal.kind == ModalKind::FileLock)
            .map_or(&[][..], |modal| values(&modal.args["paths"]));
        match locker_reply(paths, sent, self.overlay.lock_searches) {
            LockerReply::Keep => true,
            LockerReply::Retry(paths) => {
                self.request_lockers(paths, window, cx);
                false
            }
            LockerReply::Discard => false,
        }
    }

    /// Checks the file-lock dialog's paths again, while it is open.
    pub(super) fn recheck_lockers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(paths) = self
            .overlay
            .modal
            .as_ref()
            .filter(|m| m.kind == ModalKind::FileLock)
            .map(|m| m.args["paths"].clone())
        {
            let paths = values(&paths)
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
            self.search_lockers(paths, window, cx);
        }
    }

    /// "Who is using this file?": the chosen paths or a
    /// drop zone, the pickers, then the search, its error or its result.
    pub(super) fn filelock_dialog(
        &mut self,
        dialog: Dialog,
        modal: &Modal,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Dialog {
        let p = self.nav.palette;
        let id = modal.id;
        let paths = values(&modal.args["paths"])
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let searching = self.awaits(&Answer::Lockers);
        // `.lock-result`: kept 48 px high so the dialog does not jump while
        // the search starts and ends.
        let mut result = div().mt(px(16.)).min_h(px(48.)).flex().flex_col();
        if searching {
            result = result
                .child(div().text_color(p.muted).child(label("fileLock.checking")))
                .child(div().mt(px(10.)).child(self.progress_bar(None, cx)));
        } else if let Some(error) = modal.error.clone() {
            // `.setting-error`
            result = result.child(
                div()
                    .mt(px(4.))
                    .text_size(theme::font(12.))
                    .text_color(p.danger)
                    .child(error),
            );
        } else if self.held.lockers.came() {
            // An answer that says nothing reads as a report of nothing found.
            let nothing = LockReport::default();
            let report = self.held.lockers.get().unwrap_or(&nothing);
            result = result.child(self.lock_report(report, cx));
        }
        let has_paths = !paths.is_empty();
        // A path typed or pasted in, checked with Enter or the button.
        let typed = self.overlay.forms.get("lockPath").cloned().map(|input| {
            div()
                .mt(px(16.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    self.text_field(
                        &input,
                        widgets::input(&input),
                        Field::Boxed,
                        label("fileLock.pathPlaceholder").into(),
                        true,
                        window,
                        cx,
                    )
                    .flex_1()
                    .min_w_0(),
                )
                .child(
                    self.btn(
                        format!("modal-{id}-check"),
                        label("fileLock.check"),
                        None,
                        Tone::Accent,
                    )
                    .inert(searching)
                    .child(layout::anchor_probe("lock-check", self.nav.anchors.clone()))
                    .on_click(cx.listener(|this, _, window, cx| this.check_typed_path(window, cx))),
                )
        });
        // `.lock-pick`
        let picker = div()
            .flex()
            .gap(px(8.))
            .child(
                self.btn(
                    format!("modal-{id}-file"),
                    label("fileLock.pickFile"),
                    None,
                    Tone::Plain,
                )
                .on_click(
                    cx.listener(|this, _, window, cx| this.pick_lock_path(false, window, cx)),
                ),
            )
            .child(
                self.btn(
                    format!("modal-{id}-folder"),
                    label("fileLock.pickFolder"),
                    Some("FolderIcon"),
                    Tone::Plain,
                )
                .on_click(cx.listener(|this, _, window, cx| this.pick_lock_path(true, window, cx))),
            )
            .when(has_paths, |d| {
                let again = paths.clone();
                d.child(
                    self.btn(
                        format!("modal-{id}-recheck"),
                        label("fileLock.recheck"),
                        None,
                        Tone::Ghost,
                    )
                    .inert(searching)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.search_lockers(again.clone(), window, cx)
                    })),
                )
            });
        // `.lock-paths`: a card per path (name over full path), or the drop zone.
        let chosen = div()
            .mt(px(16.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .when(!has_paths, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .px(px(16.))
                        .py(px(14.))
                        .rounded(px(6.))
                        .border_1()
                        .border_dashed()
                        .border_color(p.stroke_strong)
                        .text_color(p.muted)
                        .child(icon("LockIcon", p.muted).size(px(20.)).flex_shrink_0())
                        .child(label("fileLock.dropZone")),
                )
            })
            .children(paths.iter().map(|path| {
                let name = path
                    .rsplit(['\\', '/'])
                    .find(|part| !part.is_empty())
                    .unwrap_or(path)
                    .to_owned();
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.layer)
                    .child(
                        div()
                            .truncate()
                            .font_weight(theme::LABEL_WEIGHT)
                            .child(name),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(theme::font(12.))
                            .text_color(p.faint)
                            .child(path.clone()),
                    )
            }))
            .child(picker);
        dialog
            .child(
                self.dialog_body(id)
                    .id(("filelock-drop", id))
                    .on_drop(cx.listener(Self::accept_dropped_files))
                    .child(
                        div()
                            .pt(px(22.))
                            .pl(px(24.))
                            // The body keeps its scrollbar's gutter (`scrollbar-gutter: stable`).
                            .pr(px(24. + scrollbar::SIZE))
                            .pb(px(20.))
                            .flex()
                            .flex_col()
                            .line_height(relative(1.4))
                            .child(
                                self.dialog_title(modal.title.clone())
                                    .line_height(relative(1.4)),
                            )
                            .when(has_paths, |d| {
                                d.child(
                                    div()
                                        .mt(px(10.))
                                        .text_color(p.muted)
                                        .child(modal.body.clone()),
                                )
                            })
                            .children(typed)
                            .child(chosen)
                            .child(result),
                    ),
            )
            .footer(
                self.measure(id, 1).child(
                    self.dialog_footer()
                        .line_height(relative(1.4))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(theme::font(12.))
                                .text_color(p.faint)
                                .child(label("fileLock.footerHint")),
                        )
                        .child(
                            self.btn(
                                format!("modal-{id}-close"),
                                label("common.close"),
                                None,
                                Tone::Plain,
                            )
                            .min_w(px(96.))
                            .track_focus(&self.primary_focus(id, cx))
                            .on_click(
                                cx.listener(|this, _, window, cx| this.close_overlay(window, cx)),
                            ),
                        ),
                ),
            )
    }

    /// A finished search (`.lock-report`): how many processes use the paths,
    /// a card for each, and a boxed note per remark on what was checked.
    pub(super) fn lock_report(&self, report: &LockReport, cx: &mut Context<Self>) -> AnyElement {
        let p = self.nav.palette;
        let lockers = &report.lockers;
        let shell = self.held.desktop_shell.get();
        let (targets, skipped) = bulk_end_targets(lockers, shell, std::process::id());
        let members = targets
            .iter()
            .map(|locker| json!({"pid": locker.pid, "createTime": locker.create_time.raw()}))
            .collect::<Vec<_>>();
        let names = targets
            .iter()
            .map(|locker| self.locker_name(locker))
            .collect::<Vec<_>>();
        // "End all" when there is more than one to end; one has its own button.
        let offer_all = targets.len() > 1;
        let end_all = offer_all.then(|| {
            self.btn_small_glyph(
                "lockers-end-all",
                label("actions.endAll"),
                "EndIcon",
                14.,
                Tone::Danger,
            )
            .flex_shrink_0()
            .child(layout::anchor_probe(
                "lockers-end-all",
                self.nav.anchors.clone(),
            ))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.end_all_lockers(members.clone(), names.clone(), window, cx)
            }))
        });
        let mut column =
            div().relative().flex().flex_col().child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_1().min_w_0().text_color(p.muted).child(
                        if lockers.is_empty() {
                            label("fileLock.none")
                        } else {
                            theme::counted("fileLock.found", lockers.len() as u64, &[])
                        },
                    ))
                    .children(end_all),
            );
        if !lockers.is_empty() {
            let restarting = self.overlay.busy.contains("explorer");
            let scroll = scrollbar::fresh_handle("lockers", self.overlay.lock_searches);
            // `.locker-list`: scrolls past 260 px and keeps its gutter.
            column = column.child(
                div()
                    .id("lockers")
                    .track_scroll(&scroll)
                    .mt(px(8.))
                    .max_h(px(260.))
                    .overflow_y_scroll()
                    .pr(px(scrollbar::SIZE))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .children(lockers.iter().enumerate().map(|(index, locker)| {
                        self.locker_row(index, locker, shell, restarting, cx)
                    }))
                    .child(scrollbar::scrollbar("lockers-scrollbar", &scroll, p.dark)),
            );
        }
        let note = |content: String| {
            div()
                .mt(px(14.))
                .px(px(10.))
                .py(px(8.))
                .rounded(px(6.))
                .bg(p.hover)
                .text_size(theme::font(12.))
                .text_color(p.muted)
                .child(content)
        };
        if offer_all && skipped > 0 {
            column = column.child(note(label("fileLock.endAll.skipped")));
        }
        if let Some(handles) = &report.handles {
            let detail = if handles.available {
                theme::counted(
                    if handles.via_service {
                        "fileLock.handles.service"
                    } else {
                        "fileLock.handles.local"
                    },
                    handles.checked as u64,
                    &[],
                )
            } else {
                label("fileLock.handles.unfinished")
            };
            column = column.child(note(theme::counted(
                "fileLock.checked",
                report.files_checked as u64,
                &[("handles", &detail)],
            )));
            if handles.denied_processes > 0
                || handles.skipped > 0
                || handles.timeouts > 0
                || handles.truncated
            {
                column = column.child(note(tr!(
                    "fileLock.incomplete",
                    denied = handles.denied_processes,
                    skipped = handles.skipped,
                    timeouts = handles.timeouts,
                    limit = if handles.truncated {
                        label("fileLock.limitReached")
                    } else {
                        String::new()
                    }
                )));
            }
            let service_asked = handles
                .error
                .as_ref()
                .is_some_and(argus_core::handles::HandleFailure::involves_service);
            // When the service was asked and failed, the error below names it.
            if !handles.via_service && !service_asked && !handles.elevated {
                column = column.child(note(label("fileLock.serviceHint")));
            }
            if let Some(error) = &handles.error {
                column = column.child(note(crate::errors::format_handle_failure(error)));
            }
        }
        if let Some(error) = &report.restart_error {
            column = column.child(note(crate::errors::format_restart_manager_error(error)));
        }
        if report.unchecked > 0 {
            column = column.child(note(theme::counted(
                "fileLock.unchecked",
                report.unchecked as u64,
                &[],
            )));
        }
        if report.truncated {
            column = column.child(note(theme::counted(
                "fileLock.truncated",
                (report.files_checked + report.unchecked) as u64,
                &[],
            )));
        }
        // Each result rises into place (`fade-up`, 250 ms).
        if cx.reduce_motion() {
            column.into_any_element()
        } else {
            column
                .with_animation(
                    ("lock-report", self.overlay.lock_searches),
                    Animation::new(Duration::from_millis(250)).with_easing(theme::ease_out),
                    |column, delta| column.opacity(delta).top(px((1. - delta) * 6.)),
                )
                .into_any_element()
        }
    }

    /// One process using the paths (`.locker`): its icon, name, executable and
    /// PID, the handle's path, its kind and handle count, then "show process"
    /// and End, or Restart for the desktop's own Explorer.
    pub(super) fn locker_row(
        &self,
        index: usize,
        locker: &Locker,
        shell: Option<&Identity>,
        restarting: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.nav.palette;
        let (pid, create_time) = (locker.pid, locker.create_time);
        let process = self.snapshot.as_ref().and_then(|s| {
            s.processes
                .iter()
                .find(|q| q.pid == pid && q.create_time == create_time)
        });
        let action = locker_action(locker, shell, restarting);
        let kind = locker.kind.as_ref();
        let handles = locker.handle_count;
        let app = locker.app_name.clone();
        let description = process
            .and_then(|q| q.description.as_deref())
            .filter(|d| !d.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| app.clone());
        let exe = process
            .map(|q| q.name.to_string())
            .unwrap_or_else(|| app.clone());
        // The interface's source has an ideographic space here, but its JSX
        // compiler turns it into a plain one, which is what it shows.
        let mut identity = format!("{exe} PID {pid}");
        if let Some(service) = locker.service.as_deref().filter(|name| !name.is_empty()) {
            identity.push(' ');
            identity.push_str(&tr!("fileLock.service", name = service));
        }
        // ProcIcon: its own icon, else the app glyph, or the kernel one when
        // there is no path (a process the snapshot does not know has none).
        let glyph = match process.as_ref().filter(|q| q.icon.is_some()) {
            Some(process) => self.process_icon(Some(process), 16., cx),
            None => icon(
                if process.as_ref().is_none_or(|q| q.path.is_none()) {
                    "KernelIcon"
                } else {
                    "AppIcon"
                },
                p.glyph,
            )
            .size(px(16.))
            .flex_shrink_0()
            .into_any_element(),
        };
        // `.tag`
        let tag = |content: String| {
            div()
                .flex_shrink_0()
                .px(px(6.))
                .border_1()
                .border_color(p.stroke_strong)
                .rounded_full()
                .text_size(theme::font(11.))
                .line_height(px(16.))
                .text_color(p.muted)
                .whitespace_nowrap()
                .child(content)
        };
        let ending = locker.clone();
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(10.))
            .py(px(8.))
            .border_1()
            .border_color(p.stroke)
            .rounded(px(6.))
            .child(glyph)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .child(div().child(description))
                    .child(
                        div()
                            .text_size(theme::font(12.))
                            .text_color(p.faint)
                            .child(identity),
                    )
                    .when_some(
                        locker
                            .handle_path
                            .as_deref()
                            .filter(|path| !path.is_empty()),
                        |d, path| {
                            d.child(
                                div()
                                    .text_size(theme::font(12.))
                                    .text_color(p.faint)
                                    .child(path.to_owned()),
                            )
                        },
                    ),
            )
            .when(
                matches!(kind, "service" | "explorer" | "console" | "critical"),
                |d| d.child(tag(label(&format!("fileLock.kind.{kind}")))),
            )
            .when(handles > 0, |d| {
                d.child(tag(theme::counted(
                    "fileLock.handleCount",
                    handles as u64,
                    &[],
                )))
            })
            .child(
                self.btn_small_glyph(
                    format!("locker-go-{index}"),
                    "",
                    "GoToIcon",
                    14.,
                    Tone::Ghost,
                )
                .accessibility_label(label("fileLock.showProcess"))
                .tooltip(|window, cx| widgets::tooltip(label("fileLock.showProcess"), window, cx))
                .inert(process.is_none())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.reveal_process_payload(
                        json!({"pid": pid, "createTime": create_time}),
                        window,
                        cx,
                    );
                })),
            )
            .child(
                self.btn_small_glyph(
                    format!("locker-end-{index}"),
                    label(action.text),
                    action.glyph,
                    14.,
                    if action.danger {
                        Tone::Danger
                    } else {
                        Tone::Plain
                    },
                )
                .inert(action.disabled)
                .on_click(cx.listener(move |this, _, window, cx| {
                    if action.restart {
                        // Confirmed, the restart checks the paths again.
                        let shell = json!({"pid": pid, "createTime": create_time, "locker": true});
                        this.open_dialog("restartExplorer", shell, window, cx);
                    } else {
                        this.end_locker(&ending, window, cx);
                    }
                })),
            )
    }

    pub(super) fn pick_lock_path(
        &mut self,
        folder: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.options.fixture.is_some() {
            return;
        }
        self.request(
            crate::app_command::AppCommand::PickPath { folder, task: None },
            None,
            crate::app_command::RequestMeta::default(),
            window,
            cx,
        );
    }

    /// A locker's executable name as the process list shows it, else the
    /// name Windows gave for it.
    fn locker_name(&self, locker: &Locker) -> String {
        self.snapshot
            .as_ref()
            .and_then(|s| {
                s.processes
                    .iter()
                    .find(|q| q.pid == locker.pid && q.create_time == locker.create_time)
            })
            .map(|q| q.name.to_string())
            .unwrap_or_else(|| locker.app_name.clone())
    }

    /// Ends every locker "End all" covers (`bulk_end_targets`) after asking,
    /// then checks again.
    fn end_all_lockers(
        &mut self,
        members: Vec<Value>,
        names: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let count = members.len();
        let named = crate::frontend::picks::named(names.iter().map(String::as_str));
        let args = json!({"members": members, "name": named, "picked": count});
        self.ask(
            tr!("fileLock.endAll.title", count = count),
            tr!("actions.selection.end.body", names = named),
            label("actions.endAll"),
            true,
            move |this, window, cx| {
                this.process_batch_with(
                    "end",
                    &args,
                    crate::app_command::RequestMeta {
                        locker: true,
                        ..Default::default()
                    },
                    window,
                    cx,
                );
            },
            window,
            cx,
        );
    }

    /// Ends a locker after asking, then checks again.
    pub(super) fn end_locker(
        &mut self,
        locker: &Locker,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pid = locker.pid;
        let name = self.locker_name(locker);
        let create = locker.create_time.raw();
        let label_name = name.clone();
        self.ask(
            tr!("actions.end.title", name = name),
            tr!("actions.end.body", pid = pid),
            label("common.endProcess"),
            true,
            move |this, window, cx| {
                this.overlay.locker_end_name = Some(label_name.clone());
                // A fixture never ends anything; a test control (`resolve`)
                // answers in its place.
                if this.options.fixture.is_some() {
                    return;
                }
                this.request(
                    crate::app_command::AppCommand::KillProcess {
                        pid,
                        create_time: create,
                        force: false,
                    },
                    None,
                    crate::app_command::RequestMeta {
                        target_name: Some(label_name.clone()),
                        locker: true,
                        ..Default::default()
                    },
                    window,
                    cx,
                );
            },
            window,
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    // Named imports keep the glob-imported GPUI `test` macro out of scope.
    use super::{
        Identity, Locker, LockerReply, bulk_end_targets, locker_action, locker_reply,
        typed_lock_path, typed_lock_path_with,
    };
    use argus_core::ProcessBirthMs;
    use serde_json::json;

    fn shell() -> Identity {
        Identity {
            pid: 8844,
            create_time: ProcessBirthMs(1792249514645),
        }
    }

    #[test]
    fn previous_drop_requeries_only_the_paths_still_open() {
        let current = [json!("B.txt"), json!("C.txt")];
        assert_eq!(
            locker_reply(&current, Some(1), 3),
            LockerReply::Retry(vec!["B.txt".into(), "C.txt".into()])
        );
        assert_eq!(locker_reply(&current, Some(3), 3), LockerReply::Keep);
        assert_eq!(locker_reply(&[], Some(3), 3), LockerReply::Discard);
    }

    fn locker(pid: u32, create_time: i64) -> Locker {
        Locker {
            pid,
            create_time: ProcessBirthMs(create_time),
            ..Default::default()
        }
    }

    #[test]
    fn the_desktop_shell_is_restarted_instead_of_ended() {
        let shell = shell();
        let explorer = locker(8844, 1792249514645);
        let action = locker_action(&explorer, Some(&shell), false);
        assert!(action.restart);
        assert_eq!(action.text, "tasks.explorer.restart");
        assert_eq!(action.glyph, "RestartIcon");
        assert!(!action.danger && !action.disabled);
        // While a restart runs the button says so and waits.
        let restarting = locker_action(&explorer, Some(&shell), true);
        assert_eq!(restarting.text, "tasks.explorer.restarting");
        assert!(restarting.disabled);
    }

    #[test]
    fn other_lockers_and_other_explorers_are_ended() {
        let shell = shell();
        // Another Explorer process (a separate window process), or the same PID reused.
        for other in [locker(9100, 1792249514645), locker(8844, 1792249600000)] {
            let action = locker_action(&other, Some(&shell), true);
            assert!(!action.restart);
            assert_eq!(action.text, "fileLock.end");
            assert_eq!(action.glyph, "EndIcon");
            assert!(action.danger && !action.disabled);
        }
        // Without a known shell (none found, or not asked yet) nothing is spared
        // here; the host still refuses to end the desktop's Explorer.
        let explorer = locker(8844, 1792249514645);
        assert!(!locker_action(&explorer, None, false).restart);
        // A process whose start time is unknown cannot be ended safely.
        assert!(locker_action(&locker(4, 0), Some(&shell), false).disabled);
    }

    #[test]
    fn typed_paths_accept_copy_as_path_and_forward_slashes() {
        assert_eq!(
            typed_lock_path("  \"D:\\Projects\\demo\"  ").as_deref(),
            Ok("D:\\Projects\\demo")
        );
        assert_eq!(
            typed_lock_path("D:/Projects/demo/").as_deref(),
            Ok("D:\\Projects\\demo\\")
        );
        assert_eq!(
            typed_lock_path("\\\\server\\share\\folder").as_deref(),
            Ok("\\\\server\\share\\folder")
        );
    }

    #[test]
    fn typed_paths_accept_common_quote_styles_and_doubled_backslashes() {
        for input in [
            "'D:\\Projects\\demo'",
            "“D:\\Projects\\demo”",
            "‘D:\\Projects\\demo’",
            "「D:\\Projects\\demo」",
            "'D:\\Projects\\demo",
            "D:\\Projects\\demo'",
            "\"D:\\Projects\\demo",
        ] {
            assert_eq!(
                typed_lock_path(input).as_deref(),
                Ok("D:\\Projects\\demo"),
                "input {input:?}"
            );
        }
        assert_eq!(
            typed_lock_path("D:\\\\Projects\\\\demo").as_deref(),
            Ok("D:\\Projects\\demo")
        );
        assert_eq!(
            typed_lock_path("\\\\\\\\server\\\\share\\\\folder").as_deref(),
            Ok("\\\\server\\share\\folder")
        );
    }

    #[test]
    fn typed_paths_decode_file_urls_and_expand_environment_variables() {
        assert_eq!(
            typed_lock_path("file:///D:/Projects/My%20Files/demo.txt").as_deref(),
            Ok("D:\\Projects\\My Files\\demo.txt")
        );
        assert_eq!(
            typed_lock_path_with("%TEST_ROOT%/demo.txt", |name| {
                (name == "TEST_ROOT").then(|| "D:\\Projects".to_owned())
            })
            .as_deref(),
            Ok("D:\\Projects\\demo.txt")
        );
        assert_eq!(
            typed_lock_path_with("%MISSING%/demo.txt", |_| None),
            Err("fileLock.error.relativePath")
        );
    }

    #[test]
    fn typed_paths_reject_empty_and_relative_input() {
        for empty in ["", "   ", "\"\"", "\" \"", "''", "“”", "\""] {
            assert_eq!(typed_lock_path(empty), Err("fileLock.error.emptyPath"));
        }
        for relative in ["demo", "Projects\\demo", "D:", "D:demo"] {
            assert_eq!(
                typed_lock_path(relative),
                Err("fileLock.error.relativePath")
            );
        }
    }

    fn kind(mut locker: Locker, kind: &'static str) -> Locker {
        locker.kind = kind.into();
        locker
    }

    #[test]
    fn end_all_spares_the_shell_services_critical_and_itself() {
        let shell = shell();
        let lockers = [
            kind(locker(100, 10), "window"),
            kind(locker(8844, 1792249514645), "explorer"),
            kind(locker(200, 20), "service"),
            kind(locker(300, 30), "critical"),
            kind(locker(400, 0), "other"),
            kind(locker(500, 50), "other"),
            kind(locker(600, 60), "console"),
            // The same process reported twice is ended once.
            kind(locker(100, 10), "window"),
        ];
        let (targets, skipped) = bulk_end_targets(&lockers, Some(&shell), 500);
        let pids = targets.iter().map(|l| l.pid).collect::<Vec<_>>();
        assert_eq!(pids, [100, 600]);
        assert_eq!(skipped, 5);
    }
}
