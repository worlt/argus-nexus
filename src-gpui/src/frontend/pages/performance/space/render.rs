use super::*;
use crate::frontend::units::{ByteUnit, ByteUnitExt};
use argus_view_logic::space_map;
use widgets::ButtonExt as _;
mod treemap;
fn row() -> Div {
    div().flex().flex_wrap().items_center().gap(px(6.))
}
pub(super) fn size(n: u64) -> String {
    ByteUnit::current().size(n as f64)
}
fn hue(p: Palette, i: usize) -> Hsla {
    let shades = [
        p.cpu,
        p.network,
        p.io,
        p.memory,
        p.gpu,
        p.cpu_lp,
        p.temperature,
        p.npu,
    ];
    shades[i % shades.len()]
}
impl State {
    fn data(&self, rank: usize) -> Option<(String, u64, u64)> {
        let r = self.report.as_ref()?;
        if self.tab == Tab::Types {
            let (ext, a, l) = r.types.get(rank)?;
            return Some((
                if ext.is_empty() {
                    word("noExtension")
                } else if ext == "…" {
                    word("other")
                } else {
                    format!(".{ext}")
                },
                *a,
                *l,
            ));
        }
        let id = self.id(rank)?;
        let n = &r.nodes[id as usize];
        let mut name = r.name(id).to_string();
        if n.dir {
            name.push('\\')
        }
        Some((name, n.allocated, n.logical))
    }
    fn tip(&self, i: usize) -> String {
        let Some((name, a, l)) = self.data(i) else {
            return String::new();
        };
        let path = self
            .id(i)
            .and_then(|id| {
                self.report
                    .as_ref()
                    .map(|r| r.path(id).display().to_string())
            })
            .unwrap_or(name);
        format!(
            "{path}\n{}  {}\n{}  {}",
            word("allocated"),
            size(a),
            word("logical"),
            size(l)
        )
    }
}
impl Desktop {
    fn space_button(
        &self,
        key: &str,
        action: Action,
        accent: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        self.btn_small(
            format!("space-{key}"),
            word(key),
            None,
            if accent { Tone::Accent } else { Tone::Plain },
        )
        .when(self.options.test, |b| {
            b.child(crate::frontend::layout::anchor_probe(
                format!("space-{key}"),
                self.nav.anchors.clone(),
            ))
        })
        .on_click(cx.listener(move |this, _, w, cx| this.space_action(action.clone(), w, cx)))
        .into_any_element()
    }
    pub(in crate::frontend) fn space_scan_dialog(
        &self,
        dialog: gpui_kit::component::dialog::Dialog,
        modal: &dialogs::Modal,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::component::dialog::Dialog {
        let id = modal.id;
        let Some((s, prompt)) = self
            .perf
            .space
            .as_ref()
            .and_then(|s| s.prompt.as_ref().map(|p| (s, p)))
        else {
            // A page/device change invalidated the pending scan.
            let owner = cx.entity().downgrade();
            window.defer(cx, move |window, cx| {
                let _ = owner.update(cx, |this, cx| {
                    if this.overlay.modal.as_ref().is_some_and(|m| m.id == id) {
                        this.close_overlay(window, cx);
                    }
                });
            });
            return dialog;
        };
        let p = self.nav.palette;
        let option = |key: &'static str, checked, action: Action| {
            div()
                .id(key)
                .relative()
                .flex()
                .items_center()
                .gap(px(8.))
                .py(px(5.))
                .cursor_pointer()
                .child(self.check_box(checked, false))
                .child(div().min_w_0().child(word(key)))
                .when(self.options.test, |d| {
                    d.child(crate::frontend::layout::anchor_probe(
                        format!("space-{key}"),
                        self.nav.anchors.clone(),
                    ))
                })
                .on_click(
                    cx.listener(move |this, _, w, cx| this.space_action(action.clone(), w, cx)),
                )
        };
        let button = |key: &'static str, action: Action, accent| {
            self.btn(
                format!("modal-{id}-{key}"),
                word(key),
                None,
                if accent { Tone::Accent } else { Tone::Plain },
            )
            .min_w(px(96.))
            .when(self.options.test, |b| {
                b.child(crate::frontend::layout::anchor_probe(
                    format!("space-{key}"),
                    self.nav.anchors.clone(),
                ))
            })
            .on_click(cx.listener(move |this, _, w, cx| {
                if this.overlay.modal.as_ref().is_some_and(|m| m.id == id) {
                    this.space_action(action.clone(), w, cx);
                }
            }))
        };
        let mut card = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .px(px(24.))
            .pt(px(22.))
            .pb(px(16.))
            .text_color(p.ink)
            .child(self.dialog_title(modal.title.clone()))
            .child(
                div()
                    .px(px(10.))
                    .py(px(7.))
                    .rounded(px(5.))
                    .bg(p.layer)
                    .border_1()
                    .border_color(p.stroke)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(s.root().unwrap_or_default()),
            );
        if prompt.remind {
            card = card.child(word("completeScanWarning"));
        }
        let mut choices = self.dialog_footer().flex_wrap();
        if prompt.scan == Scan::NeedsGrant {
            if !s.service {
                card = card.child(word("onceOnly"));
            }
            card = card.child(word(if s.service {
                "grantConsent"
            } else {
                "onceConsent"
            }));
            choices = choices.child(button("once", Action::Authorize(Mode::Once), true));
            if s.service {
                choices =
                    choices.child(button("remember", Action::Authorize(Mode::Remember), false));
            }
        } else {
            choices = choices.child(button(
                if prompt.limited {
                    "startScan"
                } else {
                    "completeScan"
                },
                Action::Begin,
                true,
            ));
        }
        if prompt.remind {
            let mut options = div().flex().flex_col().child(option(
                "limitOnce",
                prompt.limited,
                Action::ToggleLimit,
            ));
            if !prompt.limited {
                options =
                    options.child(option("skipReminder", prompt.skip, Action::ToggleReminder));
            }
            card = card.child(options);
        }
        // Keep focus off the grant buttons. Enter may start an ordinary
        // scan, but must never grant access to a volume.
        let body = self
            .dialog_body(id)
            .track_focus(&self.primary_focus(id, cx))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, w, cx| {
                let stroke = &event.keystroke;
                if !stroke.modifiers.control
                    && !stroke.modifiers.alt
                    && this.overlay.modal.as_ref().is_some_and(|m| m.id == id)
                    && this.space_key(stroke.key.as_str(), w, cx)
                {
                    cx.stop_propagation();
                }
            }))
            .child(card);
        dialog
            .child(body)
            .footer(self.measure(id, 1).child(choices.child(button(
                "cancel",
                Action::Cancel,
                false,
            ))))
    }
    pub(in crate::frontend) fn space_permissions(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let demo = self.options.test || self.options.fixture.is_some();
        let s = self.perf.space.get_or_insert_with(Default::default);
        if s.grants.is_none() && s.job.is_none() {
            s.grants = Some(vec![]);
            if !demo {
                s.start(Request::Permissions)
            }
        }
        let s = self.perf.space.as_ref().unwrap();
        let mut cards = vec![];
        if s.grants.iter().flatten().next().is_none() {
            let text = word(if s.service { "noGrants" } else { "onceOnly" });
            cards.push(self.setting(
                "spaceGrants",
                self.glyph("ShieldIcon"),
                word("grants"),
                Some(text.into_any_element()),
                s.error_text(),
                if s.job.is_none() {
                    vec![self.space_button("refresh", Action::Refresh, false, cx)]
                } else {
                    vec![]
                },
            ));
        }
        for (i, g) in s.grants.iter().flatten().enumerate() {
            let grant = g.clone();
            let button = self
                .btn_small(
                    format!("space-revoke-{i}"),
                    word("revoke"),
                    None,
                    Tone::Plain,
                )
                .inert(s.job.as_ref().is_some_and(|j| !j.scanning))
                .on_click(cx.listener(move |this, _, w, cx| {
                    this.space_action(Action::Revoke(grant.clone()), w, cx)
                }))
                .into_any_element();
            let text = format!(
                "{}:\\  ·  {}  ·  {:08X}",
                g.letter, g.volume.guid, g.volume.serial
            );
            cards.push(self.setting(
                &format!("spaceGrant{i}"),
                self.glyph("ShieldIcon"),
                word("grants"),
                Some(text.into_any_element()),
                s.error_text(),
                vec![button],
            ));
        }
        cards
    }
    pub(in crate::frontend::pages::performance) fn space_view(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let Some(s) = self.perf.space.as_ref() else {
            return div().into_any_element();
        };
        let p = self.nav.palette;
        let w = (self.detail_width(window) - 4.).max(120.);
        let mut body = div()
            .mt(px(14.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .text_size(theme::font(13.))
            .text_color(p.ink);
        let busy = s.fixture_progress.is_some() || s.job.is_some() || s.picking_folder;
        let running = s.fixture_progress.is_some() || s.job.as_ref().is_some_and(|j| j.scanning);
        let mut controls = row();
        let button = |k, a, on| self.space_button(k, a, on, cx);
        if !s.visible {
            return body
                .child(tr!(
                    "performance.space.otherDisk",
                    path = s.root().unwrap_or_default()
                ))
                .child(
                    row()
                        .child(button("return", Action::Return, true))
                        .child(button(
                            if running { "cancel" } else { "clear" },
                            Action::Cancel,
                            false,
                        )),
                )
                .into_any_element();
        }
        if let Some(error) = s.error_text() {
            body = body.child(div().text_color(p.danger).child(error));
        }
        if !busy {
            for (i, d) in s.drives.iter().enumerate() {
                let caption = format!("{}:  {}", d.letter, d.label);
                let active = i == s.drive && s.folder.is_none();
                controls =
                    controls.child(
                        self.btn_small(
                            format!("space-drive-{i}"),
                            caption,
                            None,
                            if active { Tone::Accent } else { Tone::Plain },
                        )
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.space_action(Action::Drive(i), w, cx)
                        })),
                    );
            }
            controls = controls.child(button("folder", Action::Pick, false));
            if s.root().is_some() {
                controls = controls.child(button(
                    "normal",
                    Action::Normal,
                    s.target().is_none() || s.folder.is_some(),
                ))
            }
            if s.folder.is_none() && s.target().is_some() {
                controls = controls.child(button("quick", Action::Quick, true))
            }
            if s.report.is_some() {
                controls = controls.child(button("clear", Action::Cancel, false))
            }
            if self.prefs.get(SKIP_REMINDER, false) {
                controls = controls.child(button("restoreReminder", Action::RestoreReminder, false))
            }
        }
        if running {
            let paused = s.job.as_ref().is_some_and(|j| j.paused());
            let files = s
                .fixture_progress
                .or_else(|| s.job.as_ref().map(|j| j.count()))
                .unwrap_or_default();
            controls = controls
                .child(word(if paused { "paused" } else { "scanning" }))
                .child(tr!(
                    "performance.space.progress",
                    n = files,
                    time = s.elapsed
                ))
                .child(button(
                    if paused { "resume" } else { "pause" },
                    Action::Pause,
                    true,
                ))
                .child(button("cancel", Action::Cancel, false));
        } else if s.picking_folder {
            controls = controls.child(format!("{}…", word("folder"))).child(button(
                "cancel",
                Action::Cancel,
                false,
            ));
        }
        body = body.child(controls);
        if let Some(path) = &s.folder {
            body = body.child(div().truncate().child(path.clone()));
        } else if let Some(d) = s.drives.get(s.drive) {
            let used = d.total.saturating_sub(d.free);
            let fraction = used as f32 / d.total.max(1) as f32;
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .text_color(p.muted)
                            .child(format!("{}  {}", word("used"), size(used)))
                            .child(format!("{}  {}", word("free"), size(d.free))),
                    )
                    .child(
                        div().h(px(6.)).rounded(px(3.)).bg(p.stroke).child(
                            div()
                                .h_full()
                                .w(relative(fraction))
                                .rounded(px(3.))
                                .bg(p.accent),
                        ),
                    ),
            );
        }
        if running {
            let height = self
                .perf_card_height(window)
                .map_or(300., |v| (f32::from(v) - 325.).clamp(200., 420.));
            let mut card = div().w(px(w)).flex().flex_col().gap(px(6.));
            if let Some(r) = s.preview.as_deref() {
                card = card.child(self.directory_map(s, r, w, height, cx));
            }
            body = body.child(
                card.child(
                    row()
                        .justify_between()
                        .text_size(theme::font(11.))
                        .text_color(p.muted)
                        .child(word("scanVisual"))
                        .when_some(s.preview.as_deref(), |d, r| {
                            d.child(size(r.nodes[0].allocated))
                        }),
                ),
            );
        }
        let Some(r) = &s.report else {
            if !busy {
                body = body.child(div().py(px(18.)).text_color(p.muted).child(word(
                    if s.root().is_none() {
                        "noDrive"
                    } else {
                        "ready"
                    },
                )))
            }
            return body.into_any_element();
        };
        let mut status = row()
            .text_color(p.muted)
            .text_size(theme::font(12.))
            .child(tr!(
                "performance.space.progress",
                n = r.file_count,
                time = s.elapsed
            ));
        if r.counts.skipped + r.counts.aliases > 0 {
            status = status.child(tr!(
                "performance.space.skipped",
                n = r.counts.skipped,
                links = r.counts.aliases
            ))
        }
        if s.folder.is_none()
            && let Some(d) = s.drives.get(s.drive)
        {
            status = status.child(format!(
                "·  {}  {}",
                word("unknown"),
                size(
                    d.total
                        .saturating_sub(d.free)
                        .saturating_sub(r.nodes[0].allocated)
                )
            ))
        }
        if r.counts.limited {
            status = status.child(div().text_color(p.danger).child(word("limited")))
        }
        body = body.child(status);
        let mut tabs = row();
        for (key, tab) in [
            ("folders", Tab::Contents),
            ("largest", Tab::Largest),
            ("types", Tab::Types),
        ] {
            tabs = tabs.child(button(key, Action::Tab(tab), s.tab == tab))
        }
        if s.tab == Tab::Contents {
            tabs = tabs.child(button("inlineView", Action::ToggleInline, !s.flat_view));
        }
        if s.tab == Tab::Contents && s.dir != 0 {
            tabs = tabs
                .child(button("home", Action::Root, false))
                .child(button("up", Action::Up, false))
        }
        body = body.child(tabs);
        if let Some(extension) = &s.type_filter {
            let name = if extension.is_empty() {
                word("noExtension")
            } else {
                format!(".{extension}")
            };
            body = body.child(
                row()
                    .items_center()
                    .child(div().text_color(p.muted).child(format!(
                        "{}  {name}  ·  {}",
                        word("typeFilter"),
                        word("filterScope")
                    )))
                    .child(button("clearFilter", Action::ClearTypeFilter, false)),
            );
        }
        if s.tab == Tab::Contents && s.dir != 0 {
            body = body.child(div().truncate().child(r.path(s.dir).display().to_string()))
        }
        if s.len() == 0 {
            return body.child(word("empty")).into_any_element();
        }
        let wide = w >= 560.;
        let map_width = if wide { (w * 0.66).min(w - 256.) } else { w };
        let height = if wide {
            self.perf_card_height(window)
                .map_or(260., |v| (f32::from(v) - 325.).clamp(185., 490.))
        } else {
            190.
        };
        let map = if s.tab == Tab::Contents {
            self.directory_map(s, r, map_width, height, cx)
        } else {
            self.space_tiles(s, map_width, height, cx)
        };
        let list = self.space_list(s, if wide { height } else { 230. }, wide, cx);
        body = body.child(
            div()
                .flex()
                .when(!wide, |d| d.flex_col())
                .gap(px(12.))
                .child(map)
                .child(list),
        );
        if let Some(id) = s.selection() {
            body = body
                .child(
                    div()
                        .truncate()
                        .text_color(p.muted)
                        .child(r.path(id).display().to_string()),
                )
                .child(
                    row()
                        .child(button("locate", Action::Locate, false))
                        .child(button("copy", Action::Copy, false))
                        .child(button("lock", Action::Lock, false)),
                );
        }
        body.into_any_element()
    }
    fn space_tiles(&self, s: &State, width: f32, height: f32, cx: &Context<Self>) -> AnyElement {
        let p = self.nav.palette;
        let r = s.report.as_ref().unwrap();
        let total = match s.tab {
            Tab::Contents => unreachable!("directories use the nested map"),
            Tab::Types => r.nodes[0].allocated,
            Tab::Largest => r
                .files
                .iter()
                .map(|i| r.nodes[*i as usize].allocated)
                .fold(0u64, u64::saturating_add),
        };
        let tiles = space_map::layout(
            (0..s.len()).map(|i| s.data(i).unwrap().1),
            total,
            width,
            height,
        );
        let mut map = div()
            .relative()
            .w(px(width))
            .h(px(height))
            .flex_shrink_0()
            .rounded(px(7.))
            .overflow_hidden()
            .bg(p.layer);
        for (k, tile) in tiles.iter().enumerate() {
            let i = tile.rank;
            let selected = i.is_some() && s.selected == i;
            let title = i
                .and_then(|i| s.data(i))
                .map(|v| v.0)
                .unwrap_or_else(|| word("other"));
            let tip = i
                .map(|rank| s.tip(rank))
                .unwrap_or_else(|| format!("{}  {}", word("other"), size(tile.size)));
            let color = if i.is_some() { hue(p, k) } else { p.faint };
            let filtering_types = s.tab == Tab::Types;
            let type_is_filterable = i.is_some_and(|rank| {
                r.types
                    .get(rank)
                    .is_some_and(|(extension, _, _)| extension != "…")
            });
            let block = div()
                .id(("space-tile", k))
                .absolute()
                .left(px(tile.x))
                .top(px(tile.y))
                .w(px((tile.w - 2.).max(0.)))
                .h(px((tile.h - 2.).max(0.)))
                .rounded(px(5.))
                .overflow_hidden()
                .bg(theme::mix(
                    p.layer,
                    color,
                    if selected { 0.52 } else { 0.28 },
                ))
                .border_1()
                .border_color(if selected {
                    p.accent
                } else {
                    color.opacity(0.36)
                })
                .hover(move |d| d.bg(theme::mix(p.layer, color, 0.43)))
                .tooltip(move |w, cx| widgets::tooltip(tip.clone(), w, cx))
                .when(tile.w > 42. && tile.h > 25., |d| {
                    d.flex()
                        .flex_col()
                        .justify_center()
                        .px(px(8.))
                        .child(div().truncate().child(title))
                        .when(tile.h > 45., |d| {
                            d.child(
                                div()
                                    .truncate()
                                    .text_size(theme::font(12.))
                                    .child(size(tile.size)),
                            )
                        })
                })
                .when_some(
                    i.filter(|_| !filtering_types || type_is_filterable),
                    |d, i| {
                        d.cursor_pointer().on_click(cx.listener(
                            move |this, event: &ClickEvent, _, cx| {
                                if let Some(s) = &mut this.perf.space {
                                    if filtering_types {
                                        s.filter_type(i);
                                    } else {
                                        s.select(i, event.click_count() >= 2);
                                    }
                                    cx.notify()
                                }
                            },
                        ))
                    },
                );
            map = map.child(block);
        }
        map.into_any_element()
    }
    fn space_list(&self, s: &State, height: f32, wide: bool, cx: &Context<Self>) -> AnyElement {
        let p = self.nav.palette;
        let owner = cx.entity().downgrade();
        let n = s.len();
        let list = uniform_list(
            "space-list",
            n,
            move |range: std::ops::Range<usize>, _: &mut Window, cx: &mut App| {
                let Some(view) = owner.upgrade() else {
                    return Vec::new();
                };
                let Some(s) = &view.read(cx).perf.space else {
                    return Vec::new();
                };
                range
                    .filter_map(|i| {
                        let (name, allocated, _) = s.data(i)?;
                        let tip = s.tip(i);
                        let active = s.selected == Some(i);
                        let filtering_types = s.tab == Tab::Types;
                        let type_is_filterable = !filtering_types
                            || s.report.as_ref().is_some_and(|r| {
                                r.types
                                    .get(i)
                                    .is_some_and(|(extension, _, _)| extension != "…")
                            });
                        let owner = owner.clone();
                        Some(
                            div()
                                .id(("space-row", i))
                                .flex()
                                .w_full()
                                .items_center()
                                .h(px(31.))
                                .rounded(px(5.))
                                .gap(px(7.))
                                .px(px(6.))
                                .when(type_is_filterable, |d| d.cursor_pointer())
                                .when(active, |d| d.bg(p.accent.opacity(0.18)))
                                .hover(move |d| d.bg(p.hover))
                                .tooltip(move |w, cx| widgets::tooltip(tip.clone(), w, cx))
                                .child(
                                    div()
                                        .size(px(9.))
                                        .flex_shrink_0()
                                        .rounded(px(2.))
                                        .bg(hue(p, i)),
                                )
                                .child(div().flex_1().min_w_0().truncate().child(name))
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .text_color(p.muted)
                                        .child(size(allocated)),
                                )
                                .on_click(move |event: &ClickEvent, _, cx| {
                                    let _ = owner.update(cx, |this, cx| {
                                        if let Some(s) = &mut this.perf.space {
                                            if filtering_types && type_is_filterable {
                                                s.filter_type(i);
                                                cx.notify()
                                            } else if !filtering_types {
                                                s.select(i, event.click_count() >= 2);
                                                cx.notify()
                                            }
                                        }
                                    });
                                })
                                .into_any_element(),
                        )
                    })
                    .collect::<Vec<_>>()
            },
        )
        .track_scroll(&s.scroll)
        .size_full();
        div()
            .h(px(height))
            .min_w_0()
            .when(wide, |d| d.flex_1())
            .child(list)
            .into_any_element()
    }
}
