//! One hit surface for the live map. A stationary pointer follows the new
//! geometry, while a tap keeps just the path and sizes that were touched.
use super::*;
use argus_view_logic::space_map::Tile;
use gpui_kit::gpui::Anchor;
use render::size;

#[derive(Default)]
pub(super) struct Pointer {
    bounds: Rc<Cell<Bounds<Pixels>>>,
    hover: Option<Point<Pixels>>,
    tap: Option<Tip>,
}

impl Pointer {
    pub(super) fn dismiss(&mut self) -> bool {
        self.tap.take().is_some()
    }
}

pub(super) struct Hit {
    bounds: Bounds<Pixels>,
    id: Option<u32>,
    parent: u32,
    allocated: u64,
}

impl Hit {
    pub(super) fn new(tile: Tile, id: Option<u32>, parent: u32) -> Self {
        Self {
            bounds: Bounds::new(
                point(px(tile.x), px(tile.y)),
                gpui_kit::gpui::size(px((tile.w - 1.).max(0.)), px((tile.h - 1.).max(0.))),
            ),
            id,
            parent,
            allocated: tile.size,
        }
    }

    fn tip(&self, index: &Index, at: Point<Pixels>) -> Tip {
        Tip {
            at,
            path: index
                .path(self.id.unwrap_or(self.parent))
                .display()
                .to_string(),
            allocated: self.allocated,
            logical: self.id.map(|id| index.nodes[id as usize].logical),
        }
    }
}

fn hit(hits: &[Hit], bounds: Bounds<Pixels>, at: Point<Pixels>) -> Option<usize> {
    let local = at - bounds.origin;
    hits.iter().rposition(|h| h.bounds.contains(&local))
}

struct Tip {
    at: Point<Pixels>,
    path: String,
    allocated: u64,
    logical: Option<u64>,
}

impl Tip {
    fn view(&self, p: Palette) -> AnyElement {
        let mut details = format!("{}  {}", word("allocated"), size(self.allocated));
        if let Some(logical) = self.logical {
            details.push_str(&format!("    {}  {}", word("logical"), size(logical)));
        } else {
            details = format!("{}  ·  {details}", word("other"));
        }
        deferred(
            anchored()
                .anchor(Anchor::BottomLeft)
                .position(self.at + point(px(12.), px(-16.)))
                .snap_to_window_with_margin(px(10.))
                .child(
                    div()
                        .max_w(px(380.))
                        .flex()
                        .flex_col()
                        .gap(px(5.))
                        .px(px(12.))
                        .py(px(9.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(p.stroke_strong)
                        .bg(widgets::solid(p.tip))
                        .text_color(p.ink)
                        .text_size(theme::font(13.))
                        .line_height(relative(1.4))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(self.path.clone()),
                        )
                        .child(
                            div()
                                .text_size(theme::font(12.))
                                .text_color(p.muted)
                                .child(details),
                        ),
                ),
        )
        .with_priority(1)
        .into_any_element()
    }
}

pub(super) fn preview_surface(
    surface: Div,
    s: &State,
    index: &Index,
    hits: Vec<Hit>,
    palette: Palette,
    cx: &Context<Desktop>,
) -> AnyElement {
    let pointer = &s.preview_tip;
    let bounds = pointer.bounds.clone();
    let hover = pointer.hover.and_then(|at| {
        let i = hit(&hits, bounds.get(), at)?;
        Some((&hits[i], at))
    });
    let mut surface = surface.id("space-preview").cursor_pointer();
    if let Some(tip) = &pointer.tap {
        surface = surface.child(tip.view(palette));
    } else if let Some((item, at)) = hover {
        let rect = item.bounds;
        surface = surface
            .child(
                div()
                    .absolute()
                    .left(rect.origin.x)
                    .top(rect.origin.y)
                    .w(rect.size.width)
                    .h(rect.size.height)
                    .rounded(px(3.))
                    .border_2()
                    .border_color(palette.ink),
            )
            .child(item.tip(index, at).view(palette));
    }
    let hits = Rc::new(hits);
    let hovered = hits.clone();
    let epoch = s.preview_epoch;
    surface
        .child(
            canvas(move |rect, _, _| bounds.set(rect), |_, _, _, _| {})
                .absolute()
                .inset_0(),
        )
        .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
            let Some(s) = &mut this.perf.space else {
                return;
            };
            let pointer = &mut s.preview_tip;
            let bounds = pointer.bounds.get();
            let old = pointer.hover.replace(event.position);
            if pointer.dismiss()
                || old.and_then(|at| hit(&hovered, bounds, at))
                    != hit(&hovered, bounds, event.position)
            {
                cx.notify();
            }
        }))
        .on_hover(cx.listener(|this, over: &bool, _, cx| {
            if !over
                && let Some(s) = &mut this.perf.space
                && s.preview_tip.hover.take().is_some()
            {
                cx.notify();
            }
        }))
        .on_mouse_down_out(cx.listener(|this, _, _, cx| {
            if let Some(s) = &mut this.perf.space
                && s.preview_tip.dismiss()
            {
                cx.notify();
            }
        }))
        .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
            let Some(s) = &mut this.perf.space else {
                return;
            };
            // A new snapshot may have arrived before its first paint.
            if s.preview_epoch != epoch {
                return;
            }
            let Some(index) = &s.preview else { return };
            let pointer = &mut s.preview_tip;
            let at = event.position();
            pointer.hover = None;
            let next = hit(&hits, pointer.bounds.get(), at).map(|i| hits[i].tip(index, at));
            pointer.tap = next.filter(|tip| {
                !pointer.tap.as_ref().is_some_and(|old| {
                    old.path == tip.path
                        && old.logical.is_some() == tip.logical.is_some()
                        && (tip.logical.is_some() || old.allocated == tip.allocated)
                })
            });
            cx.stop_propagation();
            cx.notify();
        }))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{Bounds, Hit, Tile, hit, point, px};
    use crate::frontend::pages::performance::space::sample;

    #[test]
    fn nested_preview_prefers_the_leaf_and_uses_the_folder_for_groups() {
        let index = sample::progress(r"C:\".into(), 128);
        let users = index
            .children(0)
            .iter()
            .copied()
            .find(|&id| index.name(id) == "Users")
            .unwrap();
        let folder = index.children(users)[0];
        let file = index.children(folder)[0];
        let hit_box = |y, id, parent| {
            Hit::new(
                Tile {
                    x: 0.,
                    y,
                    w: 100.,
                    h: 100. - y,
                    size: 1234,
                    rank: None,
                },
                id,
                parent,
            )
        };
        let mut hits = vec![
            hit_box(0., Some(folder), users),
            hit_box(20., Some(file), folder),
        ];
        let area = Bounds::new(
            point(px(80.), px(120.)),
            gpui_kit::gpui::size(px(100.), px(100.)),
        );
        let at = point(px(110.), px(163.));
        assert_eq!(hit(&hits, area, point(px(80.), px(124.))), Some(0));
        assert_eq!(hit(&hits, area, point(px(76.), px(134.))), None);
        let first = hits[hit(&hits, area, at).unwrap()].tip(&index, at);
        assert_eq!(first.path, index.path(file).display().to_string());
        assert_eq!(first.logical, Some(index.nodes[file as usize].logical));
        hits[1] = hit_box(20., None, folder);
        let group = hits[hit(&hits, area, at).unwrap()].tip(&index, at);
        assert_eq!(group.path, index.path(folder).display().to_string());
        assert_eq!(group.logical, None);
        assert_eq!(group.allocated, 1234);
        assert_ne!(first.path, group.path);
    }
}
