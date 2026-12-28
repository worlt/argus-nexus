//! Volatile analysis state is owned by this window only. Never retain a report
//! in a view closure, a snapshot, a pending GUI command or a preference.
use super::*;
use crate::space_scan::{Job, Reply, Request};
use argus_core::space::{Drive, Index};
use argus_service::space::{Grant, Mode};
use std::sync::mpsc::TryRecvError;
use widgets::Tone;
mod preview_tip;
mod render;
mod sample;
mod scan;
use scan::{Prompt, SKIP_REMINDER, Scan};
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Contents,
    Largest,
    Types,
}
#[derive(Default)]
pub(in crate::frontend) struct State {
    device: String,
    drives: Vec<Drive>,
    drive: usize,
    folder: Option<String>,
    job: Option<Job>,
    report: Option<Box<Index>>,
    preview: Option<Box<Index>>,
    preview_depth: usize,
    preview_epoch: u64,
    preview_tip: preview_tip::Pointer,
    fast_scan: bool,
    check_quick: bool,
    grant_error: Option<u32>,
    dir: u32,
    selected: Option<usize>,
    type_filter: Option<String>,
    filtered_files: Option<Vec<u32>>,
    tab: Tab,
    // List selection tracks the containing row, actions use the precise hit.
    map_node: Option<u32>,
    flat_view: bool,
    scroll: UniformListScrollHandle,
    elapsed: u64,
    error: Option<u32>,
    service: bool,
    prompt: Option<Prompt>,
    grants: Option<Vec<Grant>>,
    visible: bool,
    fixture_progress: Option<u64>,
    picking_folder: bool,
    pick_folder_task: Option<gpui_kit::gpui::Task<()>>,
}
impl State {
    fn start(&mut self, req: Request) {
        self.fast_scan = matches!(&req, Request::Fast(..));
        self.error = None;
        self.prompt = None;
        match Job::start(req) {
            Ok(job) => self.job = Some(job),
            Err(e) => {
                self.check_quick = false;
                self.error = Some(e)
            }
        }
    }
    fn reset(&mut self) {
        self.job = None;
        self.report = None;
        self.preview = None;
        self.preview_depth = 0;
        self.preview_tip = Default::default();
        self.fast_scan = false;
        self.prompt = None;
        self.error = None;
        self.check_quick = false;
        self.fixture_progress = None;
        self.dir = 0;
        self.tab = Tab::Contents;
        self.map_node = None;
        self.flat_view = false;
        self.selected = None;
        self.type_filter = None;
        self.filtered_files = None;
        self.elapsed = 0;
        self.scroll = UniformListScrollHandle::new();
        self.picking_folder = false;
        self.pick_folder_task = None;
    }
    fn target(&self) -> Option<Grant> {
        let d = self.drives.get(self.drive)?;
        Some(Grant {
            letter: d.letter,
            volume: d.ntfs.clone()?,
        })
    }
    fn granted(&self) -> bool {
        self.service
            && self
                .target()
                .is_some_and(|t| self.grants.iter().flatten().any(|g| g.volume == t.volume))
    }
    fn root(&self) -> Option<String> {
        self.folder.clone().or_else(|| {
            self.drives
                .get(self.drive)
                .map(|d| format!("{}:\\", d.letter))
        })
    }
    fn receive(&mut self, reply: Result<Reply, u32>) {
        let quick = std::mem::take(&mut self.check_quick);
        match reply {
            Err(e) if quick => {
                self.grants = Some(vec![]);
                self.service = false;
                self.grant_error = Some(e);
            }
            Err(e) => self.error = Some(e),
            Ok(Reply::Ready(drives, grants, service)) => {
                self.drives = drives;
                self.service = service && grants.is_ok();
                self.grant_error = grants.as_ref().err().copied();
                self.grants = Some(grants.unwrap_or_default());
            }
            Ok(Reply::Permissions(g, service)) => {
                self.service = service;
                self.grant_error = None;
                self.grants = Some(g);
            }
            Ok(Reply::Report(index, drive)) => {
                self.preview = None;
                self.preview_tip = Default::default();
                if let Some(latest) = drive
                    && self.folder.is_none()
                    && let Some(d) = self.drives.get_mut(self.drive)
                {
                    if d.letter != latest.letter || d.ntfs != latest.ntfs {
                        self.error = Some(1167);
                        *d = latest;
                        return;
                    }
                    *d = latest;
                }
                self.report = Some(index);
            }
        }
    }
    fn len(&self) -> usize {
        let Some(r) = &self.report else { return 0 };
        match self.tab {
            Tab::Contents => r.children(self.dir).len(),
            Tab::Largest => self.filtered_files.as_ref().map_or(r.files.len(), Vec::len),
            Tab::Types => r.types.len(),
        }
    }
    fn id(&self, rank: usize) -> Option<u32> {
        match self.tab {
            Tab::Contents => self.report.as_ref()?.children(self.dir).get(rank).copied(),
            Tab::Largest => match &self.filtered_files {
                Some(files) => files.get(rank).copied(),
                None => self.report.as_ref()?.files.get(rank).copied(),
            },
            Tab::Types => None,
        }
    }
    fn selection(&self) -> Option<u32> {
        self.map_node
            .or_else(|| self.selected.and_then(|i| self.id(i)))
    }
    fn pick_tile(&mut self, row: usize, rank: usize, id: u32, zoom: bool) {
        let Some(index) = &self.report else { return };
        let node = &index.nodes[id as usize];
        // The first click can reveal a child under the pointer. Honor the
        // folder that received the first click of the double-click.
        if zoom && self.map_node == Some(node.parent) {
            self.enter(node.parent);
        } else if zoom && node.dir {
            self.enter(id);
        } else if zoom && node.parent != self.dir {
            self.enter(node.parent);
            self.select(rank, false);
        } else {
            self.select(row, false);
            self.map_node = Some(id);
        }
    }
    fn update_preview(&mut self, preview: Box<Index>) {
        self.preview_epoch = self.preview_epoch.wrapping_add(1);
        if preview.nodes[0].allocated > 0 {
            self.preview_depth = (self.preview_depth + 1).min(5);
        }
        self.preview = Some(preview);
    }
    fn enter(&mut self, id: u32) {
        let Some(idx) = &self.report else { return };
        if !idx.nodes[id as usize].dir {
            return;
        }
        self.dir = id;
        self.map_node = None;
        self.tab = Tab::Contents;
        self.selected = None;
        self.scroll = UniformListScrollHandle::new();
    }
    fn select(&mut self, i: usize, enter: bool) {
        if i >= self.len() {
            return;
        }
        self.map_node = None;
        self.selected = Some(i);
        self.scroll.scroll_to_item(i, ScrollStrategy::Center);
        if enter && let Some(id) = self.id(i) {
            self.enter(id)
        }
    }
    fn filter_type(&mut self, rank: usize) {
        let Some(report) = &self.report else { return };
        let Some((extension, _, _)) = report.types.get(rank) else {
            return;
        };
        if extension == "…" {
            return;
        }
        let extension = extension.clone();
        let files = report
            .files
            .iter()
            .copied()
            .filter(|id| {
                argus_view_logic::space_filter::matches_extension(report.name(*id), &extension)
            })
            .collect();
        self.type_filter = Some(extension);
        self.filtered_files = Some(files);
        self.tab = Tab::Largest;
        self.selected = None;
        self.scroll = UniformListScrollHandle::new();
    }
    fn error_text(&self) -> Option<String> {
        if self.fast_scan && self.error == Some(13) {
            return Some(word("fastInvalid"));
        }
        self.error.or(self.grant_error).map(|code| {
            if code == 1223 {
                word("cancelled")
            } else {
                tr!("performance.space.failed", code = code)
            }
        })
    }
}
fn word(key: &str) -> String {
    label(&format!("performance.space.{key}"))
}
#[derive(Clone)]
enum Action {
    Pick,
    Refresh,
    Return,
    Drive(usize),
    Normal,
    Quick,
    Begin,
    Authorize(Mode),
    ToggleReminder,
    ToggleLimit,
    RestoreReminder,
    Cancel,
    Pause,
    Up,
    Root,
    Tab(Tab),
    ClearTypeFilter,
    ToggleInline,
    Copy,
    Locate,
    Lock,
    Revoke(Grant),
}
impl Desktop {
    pub(super) fn space_test_state(&self) -> Value {
        if self.options.fixture.is_none() {
            return Value::Null;
        }
        let Some(s) = &self.perf.space else {
            return Value::Null;
        };
        json!({"visible":s.visible, "rows":s.len(), "inside":s.dir!=0, "selected":s.selected,
        "previewNodes":s.preview.as_ref().map_or(0, |p| p.nodes.len()),
        "previewBytes":s.preview.as_ref().map_or(0, |p| p.nodes[0].allocated),
        "typeFilter":s.type_filter,
        "filteredRows":s.filtered_files.as_ref().map(Vec::len),
        "inlineView":!s.flat_view,"inlineExpanded":!s.flat_view && s.tab == Tab::Contents
            && s.selection().is_some_and(|id| s.report.as_ref().is_some_and(|r| r.nodes[id as usize].dir)),
        "selectedNode":s.selection(),
        "paused":s.job.as_ref().is_some_and(|j| j.paused()),
        "confirm":s.prompt.is_some(),"drives":s.drives.len(), "pickingFolder":s.picking_folder,
        "running":s.fixture_progress.is_some() || s.job.as_ref().is_some_and(|j| j.scanning),
        "files":s.fixture_progress.or_else(|| s.job.as_ref().map(|j| j.count())),
        "tab":match s.tab {Tab::Contents=>1,Tab::Largest=>2,Tab::Types=>3}})
    }

    pub(crate) fn space_test_progress(&mut self, files: u64, cx: &mut Context<Self>) {
        if self.options.fixture.is_none() {
            return;
        }
        let Some(s) = &mut self.perf.space else {
            return;
        };
        if s.fixture_progress.is_none_or(|old| files <= old) {
            s.reset();
        }
        s.fixture_progress = Some(files);
        s.update_preview(Box::new(sample::progress(
            s.root().unwrap_or_default(),
            files,
        )));
        cx.notify();
    }
    pub(in crate::frontend) fn leave_space(&mut self) {
        if let Some(s) = self.perf.space.as_mut().filter(|s| s.visible) {
            s.visible = false;
            s.preview_tip = Default::default();
            s.check_quick = false;
            s.prompt = None;
        }
    }
    pub(super) fn open_space(&mut self, device: Option<&Device>) {
        let Some(dev) =
            device.filter(|d| d.kind == "disk" && self.perf.disk_page == DiskPage::Space)
        else {
            self.leave_space();
            return;
        };
        if self
            .host
            .get_window("main")
            .is_some_and(|w| !w.is_visible().unwrap_or(false))
        {
            return;
        }
        let s = self.perf.space.get_or_insert_with(Default::default);
        if s.device != dev.id {
            if s.report.is_some() || s.job.as_ref().is_some_and(|j| j.scanning) {
                self.leave_space();
                return;
            }
            let Some(disk) = self
                .snapshot
                .as_ref()
                .and_then(|snap| snap.hardware.disks.get(dev.index))
            else {
                return;
            };
            let letters = disk
                .info
                .volumes
                .iter()
                .filter_map(|v| v.strip_suffix(':').and_then(|l| l.chars().next()))
                .collect();
            **s = State {
                device: dev.id.clone(),
                ..Default::default()
            };
            if self.options.fixture.is_some() {
                s.receive(Ok(sample::drives(letters)))
            } else if !self.options.test {
                s.start(Request::Inspect(letters))
            }
        }
        s.visible = true;
    }
    pub(in crate::frontend) fn space_tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = &mut self.perf.space else {
            return;
        };
        let Some(w) = self.host.get_window("main") else {
            return;
        };
        if !w.is_visible().unwrap_or(false) {
            return;
        }
        if s.fixture_progress.is_some() {
            return;
        }
        if let Some(preview) = s.job.as_ref().and_then(Job::take_preview) {
            s.update_preview(preview);
        }
        let Some(j) = &s.job else { return };
        if j.scanning && !j.paused() {
            s.elapsed = j.elapsed();
        }
        let result = match j.receiver.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Disconnected) => Err(31),
            Err(TryRecvError::Empty) => {
                if j.scanning
                    && !j.paused()
                    && s.visible
                    && self.nav.page == Page::Performance
                    && !w.is_minimized().unwrap_or(true)
                {
                    cx.notify()
                }
                return;
            }
        };
        s.job = None;
        if result.is_err() {
            s.preview_tip = Default::default();
        }
        let quick = s.check_quick;
        s.receive(result);
        if quick {
            s.request_scan(Scan::quick(s), &self.prefs, false);
        }
        if s.grants.is_none() && s.job.is_none() && !self.options.test {
            s.grants = Some(vec![]);
            let error = s.error;
            s.start(Request::Permissions);
            s.error = error;
        }
        if quick {
            self.show_space_prompt(window, cx);
        }
        cx.notify();
    }
    fn pick_space_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.perf.space.as_mut() else {
            return;
        };
        if s.job.is_some() || s.picking_folder {
            return;
        }
        s.picking_folder = true;
        let picker = rfd::AsyncFileDialog::new()
            .set_parent(window)
            .set_title(argus_core::tr!("host.pickFolder"))
            .pick_folder();
        s.pick_folder_task = Some(cx.spawn(async move |this, cx| {
            let path = picker
                .await
                .and_then(|path| path.path().to_str().map(str::to_owned));
            let _ = this.update(cx, |this, cx| {
                let Some(s) = this.perf.space.as_mut() else {
                    return;
                };
                s.picking_folder = false;
                s.pick_folder_task = None;
                if let Some(path) = path {
                    s.reset();
                    s.folder = Some(path);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
    fn space_action(&mut self, a: Action, window: &mut Window, cx: &mut Context<Self>) {
        let demo = self.options.fixture.is_some() || self.options.test;
        let Some(s) = &mut self.perf.space else {
            return;
        };
        if s.prompt.is_some() {
            if self.overlay.dialog_leaving.is_some() {
                return;
            }
            s.answer_prompt(a, &mut self.prefs, demo);
            if s.prompt.is_none() {
                self.close_overlay(window, cx);
            } else {
                window.refresh();
            }
            cx.notify();
            return;
        }
        if s.picking_folder && !matches!(a, Action::Cancel) {
            return;
        }
        if matches!(a, Action::Pick) {
            if !demo {
                self.pick_space_folder(window, cx);
            }
            return;
        }
        if s.job.is_some()
            && !matches!(
                a,
                Action::Pause | Action::Cancel | Action::Revoke(_) | Action::Return
            )
        {
            return;
        }
        let request = matches!(a, Action::Normal | Action::Quick);
        match a {
            Action::Return => {
                let device = s.device.clone();
                self.act(FrontendAction::Device(device), window, cx);
            }
            Action::Refresh => {
                if !demo {
                    s.start(Request::Permissions)
                }
            }
            Action::Pause => {
                if let Some(j) = &s.job {
                    j.pause(!j.paused())
                }
            }
            Action::Pick => unreachable!("folder picker is started before action dispatch"),
            Action::Drive(i) => {
                if s.drive == i && s.folder.is_none() {
                    return;
                }
                s.reset();
                s.drive = i;
                s.folder = None;
            }
            Action::Quick => {
                if demo {
                    s.request_scan(Scan::quick(s), &self.prefs, true);
                } else {
                    s.check_quick = true;
                    s.start(Request::Permissions);
                }
            }
            Action::Normal => s.request_scan(Scan::Ordinary, &self.prefs, demo),
            Action::RestoreReminder => self.prefs.set(SKIP_REMINDER, false),
            Action::Begin | Action::Authorize(_) | Action::ToggleReminder | Action::ToggleLimit => {
                return;
            }
            Action::Cancel => {
                if s.picking_folder {
                    s.pick_folder_task = None;
                    s.picking_folder = false;
                } else if s.check_quick {
                    s.check_quick = false;
                    s.job = None;
                } else {
                    s.reset()
                }
            }
            Action::Root => s.enter(0),
            Action::Up => {
                if let Some(r) = &s.report {
                    s.enter(r.nodes[s.dir as usize].parent)
                }
            }
            Action::Tab(tab) => {
                s.map_node = None;
                if tab != Tab::Largest {
                    s.type_filter = None;
                    s.filtered_files = None;
                }
                s.tab = tab;
                s.selected = None;
                s.scroll = UniformListScrollHandle::new();
            }
            Action::ClearTypeFilter => {
                s.type_filter = None;
                s.filtered_files = None;
                s.tab = Tab::Largest;
                s.selected = None;
                s.scroll = UniformListScrollHandle::new();
            }
            Action::ToggleInline => {
                s.flat_view = !s.flat_view;
                if s.map_node.is_some() && s.selection() != s.selected.and_then(|i| s.id(i)) {
                    s.selected = None;
                }
                s.map_node = None;
            }
            Action::Revoke(g) => {
                if !demo {
                    s.reset();
                    s.start(Request::Revoke(g))
                }
            }
            Action::Copy | Action::Locate | Action::Lock => {
                let Some(i) = s.selection() else {
                    return;
                };
                let Some(idx) = &s.report else { return };
                let path = idx.path(i).to_string_lossy().into_owned();
                if !demo {
                    match a {
                        Action::Copy => cx.write_to_clipboard(ClipboardItem::new_string(path)),
                        Action::Locate => self.request(
                            crate::app_command::AppCommand::RevealInExplorer { path },
                            None,
                            crate::app_command::RequestMeta::default(),
                            window,
                            cx,
                        ),
                        _ => self.accept_file_paths(vec![path], window, cx),
                    }
                }
            }
        }
        if request {
            self.show_space_prompt(window, cx);
        }
        cx.notify();
    }
    pub(in crate::frontend) fn space_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(s) = self.perf.space.as_mut().filter(|s| s.visible) else {
            return false;
        };
        if let Some(prompt) = &s.prompt {
            match key {
                "escape" => self.space_action(Action::Cancel, window, cx),
                "enter" if prompt.scan != Scan::NeedsGrant => {
                    self.space_action(Action::Begin, window, cx)
                }
                "space" => self.space_action(Action::ToggleReminder, window, cx),
                "f5" | "f6" | "enter" | "1" | "2" | "3" | "up" | "down" | "backspace" => (),
                _ => return false,
            }
            return true;
        }
        match key {
            "escape" if s.preview_tip.dismiss() => cx.notify(),
            "1" | "2" | "3" if s.report.is_some() => self.space_action(
                Action::Tab(match key {
                    "1" => Tab::Contents,
                    "2" => Tab::Largest,
                    _ => Tab::Types,
                }),
                window,
                cx,
            ),
            "f6" if s.job.is_none() && s.folder.is_none() && s.target().is_some() => {
                self.space_action(Action::Quick, window, cx)
            }
            "f5" if s.job.is_none() => self.space_action(Action::Normal, window, cx),
            "up" | "down" | "enter" if s.len() > 0 => {
                let i = s
                    .selected
                    .map(|i| match key {
                        "up" => i.saturating_sub(1),
                        "down" => (i + 1).min(s.len() - 1),
                        _ => i,
                    })
                    .unwrap_or(0);
                if key == "enter" && s.tab == Tab::Types {
                    s.filter_type(i);
                } else if key == "enter"
                    && let Some(id) = s.map_node
                {
                    s.enter(id);
                } else {
                    s.select(i, key == "enter");
                }
                cx.notify()
            }
            "backspace" if s.tab == Tab::Contents && s.dir != 0 => {
                self.space_action(Action::Up, window, cx)
            }
            "space" if s.job.as_ref().is_some_and(|j| j.scanning) => {
                self.space_action(Action::Pause, window, cx)
            }
            "escape" if s.job.is_some() || s.picking_folder => {
                self.space_action(Action::Cancel, window, cx)
            }
            _ => return false,
        }
        true
    }
}
