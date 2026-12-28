//! One geometry and hit surface for the live preview and directory browser.
//! Paint siblings in depth order so a leaf never bubbles a click to a folder.
use super::super::preview_tip::{Hit, preview_surface};
use super::*;
use space_map::Tile;

const HEADER: f32 = 19.;
const PAD: f32 = 3.;
const MAX_DEPTH: usize = 8;

struct Map<'a, 'cx> {
    desktop: &'a Desktop,
    cx: &'a Context<'cx, Desktop>,
    index: &'a Index,
    preview: bool,
    depth: usize,
    focus: Vec<u32>,
    blocks: Vec<AnyElement>,
    hits: Vec<Hit>,
}

impl Desktop {
    pub(super) fn directory_map(
        &self,
        s: &State,
        index: &Index,
        width: f32,
        height: f32,
        cx: &Context<Self>,
    ) -> AnyElement {
        let preview = s.report.is_none();
        let depth = if preview {
            s.preview_depth
        } else if s.flat_view {
            1
        } else {
            4
        };
        let mut focus = Vec::new();
        if !preview && let Some(mut id) = s.selection() {
            while id != s.dir && focus.len() < MAX_DEPTH {
                focus.push(id);
                id = index.nodes[id as usize].parent;
            }
        }
        let mut map = Map {
            desktop: self,
            cx,
            index,
            preview,
            depth,
            focus,
            blocks: Vec::new(),
            hits: Vec::new(),
        };
        let area = Tile {
            w: width,
            h: height,
            ..Default::default()
        };
        let budget = if preview {
            (16 << depth.saturating_sub(1)).min(192)
        } else {
            320
        };
        map.branch(s.dir, area, 1, None, budget);
        let surface = div()
            .relative()
            .w(px(width))
            .h(px(height))
            .flex_shrink_0()
            .overflow_hidden()
            .rounded(px(6.))
            .bg(self.nav.palette.chart_surface)
            .children(map.blocks);
        if preview {
            preview_surface(surface, s, index, map.hits, self.nav.palette, cx)
        } else {
            surface.into_any_element()
        }
    }
}

impl Map<'_, '_> {
    fn branch(&mut self, parent: u32, area: Tile, level: usize, row: Option<usize>, budget: usize) {
        let (ids, groups) = self.index.detail(parent);
        let tiles = space_map::directory(
            ids.iter()
                .map(|id| self.index.nodes[*id as usize].allocated),
            groups,
            self.index.nodes[parent as usize].allocated,
            area.w,
            area.h,
            budget.min(96),
        );
        let weights = tiles
            .iter()
            .map(|tile| {
                let Some(rank) = tile.rank else { return 0 };
                let id = ids[rank];
                let focused = self.depth > 1 && self.focus.contains(&id);
                if self.index.nodes[id as usize].dir
                    && (level < self.depth || (focused && level < MAX_DEPTH))
                    && tile.w >= if focused { 46. } else { 72. }
                    && tile.h >= if focused { 39. } else { 55. }
                    && (!self.index.children(id).is_empty() || !self.index.detail(id).1.is_empty())
                {
                    tile.size
                } else {
                    0
                }
            })
            .collect::<Vec<_>>();
        let budgets = space_map::child_budgets(&weights, budget - tiles.len());
        for (k, mut tile) in tiles.into_iter().enumerate() {
            tile.x += area.x;
            tile.y += area.y;
            let id = tile.rank.map(|i| ids[i]);
            if self.preview {
                self.hits.push(Hit::new(tile, id, parent));
            }
            let top = row.or(tile.rank);
            let block = self.block(tile, id, top, k, budgets[k] > 0);
            self.blocks.push(block);
            let Some(id) = id.filter(|_| budgets[k] > 0) else {
                continue;
            };
            let inner = Tile {
                x: tile.x + PAD,
                y: tile.y + HEADER,
                w: tile.w - 2. * PAD - 1.,
                h: tile.h - HEADER - PAD - 1.,
                ..Default::default()
            };
            self.branch(id, inner, level + 1, top, budgets[k]);
        }
    }

    fn block(
        &self,
        tile: Tile,
        id: Option<u32>,
        row: Option<usize>,
        k: usize,
        expanded: bool,
    ) -> AnyElement {
        let p = self.desktop.nav.palette;
        let name = id.map(|id| self.index.name(id));
        let dir = id.is_some_and(|id| self.index.nodes[id as usize].dir);
        let selected = id.is_some() && id.as_ref() == self.focus.first();
        // Keep a folder's tint through changes in rank during a scan.
        let tint = if self.preview {
            name.map(|s| {
                s.bytes()
                    .fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize))
            })
        } else {
            tile.rank
        };
        let color = hue(p, tint.unwrap_or(k + 2));
        let fill = if expanded {
            0.19
        } else if dir {
            0.32
        } else {
            0.45
        };
        let stroke = if selected {
            p.ink
        } else {
            color.opacity(if expanded { 0.85 } else { 0.58 })
        };
        let mut block = div()
            .absolute()
            .left(px(tile.x))
            .top(px(tile.y))
            .w(px((tile.w - 1.).max(0.)))
            .h(px((tile.h - 1.).max(0.)))
            .overflow_hidden()
            .rounded(px(if expanded { 4. } else { 2. }))
            .bg(theme::mix(p.chart_surface, color, fill))
            .border_1()
            .border_color(stroke)
            .when(selected, |d| d.border_2())
            .text_size(theme::font(11.))
            .text_color(p.ink);
        if tile.w > 42. && tile.h > 18. {
            let label = name.map(str::to_owned).unwrap_or_else(|| word("other"));
            let bytes = size(tile.size);
            if expanded {
                let caption = if tile.w > 118. {
                    format!("{label}  ·  {bytes}")
                } else {
                    label
                };
                block = block.child(
                    div()
                        .px(px(4.))
                        .line_height(px(16.))
                        .truncate()
                        .child(caption),
                );
            } else if id.is_some() || tile.w > 94. {
                block = block
                    .flex()
                    .flex_col()
                    .justify_center()
                    .px(px(4.))
                    .child(div().line_height(px(15.)).truncate().child(label))
                    .when(tile.h > 36. && tile.w > 66., |d| {
                        d.child(div().line_height(px(15.)).truncate().child(bytes))
                    });
            }
        }
        if self.preview {
            if self.desktop.options.test {
                let key = id.map_or_else(
                    || format!("space-group-{}", self.blocks.len()),
                    |i| format!("space-preview-{i}"),
                );
                block = block.child(crate::frontend::layout::anchor_probe(
                    key,
                    self.desktop.nav.anchors.clone(),
                ));
            }
            return block.into_any_element();
        }
        let Some((id, (row, rank))) = id.zip(row.zip(tile.rank)) else {
            let tip = format!("{}  {}", word("other"), size(tile.size));
            return block
                .id(("space-group", self.blocks.len()))
                .occlude()
                .tooltip(move |w, cx| widgets::tooltip(tip.clone(), w, cx))
                .into_any_element();
        };
        let logical = self.index.nodes[id as usize].logical;
        let tip = format!(
            "{}\n{}  {}\n{}  {}",
            self.index.path(id).display(),
            word("allocated"),
            size(tile.size),
            word("logical"),
            size(logical)
        );
        block
            .id(("space-node", id as usize))
            .occlude()
            .cursor_pointer()
            .when(self.desktop.options.test, |d| {
                d.child(crate::frontend::layout::anchor_probe(
                    format!("space-node-{id}"),
                    self.desktop.nav.anchors.clone(),
                ))
            })
            .hover(move |d| {
                d.bg(theme::mix(p.chart_surface, color, fill + 0.1))
                    .border_color(p.ink)
            })
            .tooltip(move |w, cx| widgets::tooltip(tip.clone(), w, cx))
            .on_click(self.cx.listener(move |this, event: &ClickEvent, _, cx| {
                if let Some(s) = &mut this.perf.space {
                    s.pick_tile(row, rank, id, event.click_count() >= 2);
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .into_any_element()
    }
}
