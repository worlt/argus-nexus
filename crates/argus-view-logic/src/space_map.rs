//! Area-preserving treemap for ranked lists and bounded directory detail.
#[derive(Clone, Copy, Default, Debug)]
pub struct Tile {
    pub rank: Option<usize>,
    pub size: u64,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub fn layout(ranked: impl Iterator<Item = u64>, total: u64, width: f32, height: f32) -> Vec<Tile> {
    if total == 0 || width < 1. || height < 1. {
        return Vec::new();
    }
    let mut tiles = Vec::new();
    let mut left = total;
    for (i, value) in ranked.take(48).enumerate() {
        if value == 0 || value as f64 / total as f64 * ((width * height) as f64) < 600. {
            break;
        }
        let size = left.min(value);
        tiles.push(Tile {
            rank: Some(i),
            size,
            ..Default::default()
        });
        left -= size;
        if left == 0 {
            break;
        }
    }
    if left > 0 {
        tiles.push(Tile {
            size: left,
            ..Default::default()
        })
    }
    split(&mut tiles, 0., 0., width, height);
    tiles
}
/// Both inputs are bounded by the worker. Keep the rank of each named item
/// when mixing it with anonymous groups. Never stop at a small directory.
pub fn directory(
    ranked: impl Iterator<Item = u64>,
    groups: &[u64],
    total: u64,
    width: f32,
    height: f32,
    budget: usize,
) -> Vec<Tile> {
    if total == 0 || width < 1. || height < 1. || budget == 0 {
        return Vec::new();
    }
    let area = f64::from(width * height);
    let slots = budget.min(((area / 120.) as usize).max(1));
    let mut left = total;
    let mut tiles = Vec::new();
    let mut small = [0u64; 16];
    for (rank, value) in ranked.enumerate() {
        let size = left.min(value);
        if size == 0 {
            continue;
        }
        left -= size;
        if tiles.len() < slots && size as f64 * area >= 110. * total as f64 {
            tiles.push(Tile {
                rank: Some(rank),
                size,
                ..Default::default()
            });
        } else {
            small[rank % 16] += size;
        }
    }
    for (i, &size) in groups.iter().enumerate() {
        let size = size.min(left);
        left -= size;
        small[i % 16] += size;
    }
    small[0] += left;
    let rest = small.iter().sum::<u64>();
    if rest > 0 {
        let group_slots = ((area * rest as f64 / total as f64 / 640.) as usize)
            .clamp(1, 16.min((slots / 2).max(1)));
        while tiles.len() + group_slots > slots {
            let last = tiles.pop().unwrap();
            small[tiles.len() % 16] += last.size;
        }
        for i in group_slots..16 {
            small[i % group_slots] += small[i];
        }
        tiles.extend(
            small[..group_slots]
                .iter()
                .filter(|&&n| n != 0)
                .map(|&size| Tile {
                    size,
                    ..Default::default()
                }),
        );
    }
    tiles.sort_by_key(|tile| std::cmp::Reverse(tile.size));
    split(&mut tiles, 0., 0., width, height);
    tiles
}

/// Allocate the next level across all eligible siblings before recursing.
/// The input follows descending area order, with zero for a collapsed cell.
pub fn child_budgets(areas: &[u64], budget: usize) -> Vec<usize> {
    let mut available = budget;
    let mut remaining = areas.iter().map(|&n| n as f64).sum::<f64>();
    let mut reserved = areas.iter().filter(|&&n| n > 0).count().min(budget);
    areas
        .iter()
        .map(|&area| {
            if area == 0 || reserved == 0 {
                return 0;
            }
            reserved -= 1;
            let n = ((available as f64 * area as f64 / remaining).round() as usize)
                .clamp(1, available - reserved);
            remaining -= area as f64;
            available -= n;
            n
        })
        .collect()
}

// Squarified treemap. Extend a strip while doing so improves the aspect
// ratio of its worst rectangle, then continue along the shorter side.
fn split(mut rows: &mut [Tile], mut x: f32, mut y: f32, mut w: f32, mut h: f32) {
    let mut remaining = rows.iter().map(|t| t.size as f64).sum::<f64>();
    while !rows.is_empty() {
        let vertical = w >= h;
        let (long, short) = if vertical { (w, h) } else { (h, w) };
        let scale = remaining * f64::from(short) / f64::from(long);
        let largest = rows[0].size as f64;
        let mut sum = 0.;
        let mut count = 0;
        let mut worst = f64::INFINITY;
        for tile in rows.iter() {
            let next = sum + tile.size as f64;
            let ratio = next * next / scale;
            let score = (largest / ratio).max(ratio / tile.size as f64);
            if score > worst {
                break;
            }
            count += 1;
            sum = next;
            worst = score;
        }
        let last = count == rows.len();
        let strip = if last {
            long
        } else {
            long * (sum / remaining) as f32
        };
        let (line, tail) = rows.split_at_mut(count);
        let mut offset = 0.;
        for (i, tile) in line.iter_mut().enumerate() {
            let length = if i + 1 == count {
                short - offset
            } else {
                short * (tile.size as f64 / sum) as f32
            };
            (tile.x, tile.y, tile.w, tile.h) = if vertical {
                (x, y + offset, strip, length)
            } else {
                (x + offset, y, length, strip)
            };
            offset += length;
        }
        if vertical {
            x += strip;
            w -= strip;
        } else {
            y += strip;
            h -= strip;
        }
        remaining -= sum;
        rows = tail;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sizes_and_areas() {
        let t = layout([5000, 3000, 1900, 99, 1].into_iter(), 10000, 300., 150.);
        assert_eq!(t.len(), 4);
        assert!(t[3].rank.is_none());
        for tile in t {
            assert!((tile.w * tile.h - 4.5 * tile.size as f32).abs() < 0.1);
            assert!(tile.x + tile.w <= 300.01 && tile.y + tile.h <= 150.01)
        }
    }
    #[test]
    fn late_large_files_and_folded_bytes_fill_the_surface() {
        for (w, h) in [(760., 260.), (230., 390.), (120., 60.)] {
            let t = directory(
                [0, 1, 9000, 999].into_iter(),
                &[2000, 1000],
                13000,
                w,
                h,
                64,
            );
            assert_eq!(t[0].rank, Some(2));
            assert_eq!(t.iter().map(|v| v.size).sum::<u64>(), 13000);
            for (i, a) in t.iter().enumerate() {
                assert!((a.w * a.h - w * h * a.size as f32 / 13000.).abs() < 0.1);
                assert!(a.x + a.w <= w + 0.01 && a.y + a.h <= h + 0.01);
                for b in &t[..i] {
                    assert!(
                        a.x + a.w <= b.x + 0.01
                            || b.x + b.w <= a.x + 0.01
                            || a.y + a.h <= b.y + 0.01
                            || b.y + b.h <= a.y + 0.01
                    );
                }
            }
        }
    }
    #[test]
    fn dense_first_folder_cannot_take_the_other_folders_detail() {
        assert_eq!(child_budgets(&[10; 6], 60), [10; 6]);
        assert_eq!(child_budgets(&[1000, 0, 1, 1], 12), [10, 0, 1, 1]);
        assert_eq!(child_budgets(&[5, 4, 3, 0], 2), [1, 1, 0, 0]);
        assert_eq!(child_budgets(&[0], 2), [0]);
    }
    #[test]
    fn many_tiny_files_still_produce_multiple_real_groups() {
        for budget in [1, 12, 80, 256] {
            let t = directory(
                std::iter::repeat_n(1, 1024),
                &[65536; 16],
                1049600,
                720.,
                300.,
                budget,
            );
            assert!(t.len() <= budget && t.len() >= (budget / 2).clamp(1, 16));
            assert_eq!(t.iter().map(|t| t.size).sum::<u64>(), 1049600);
        }
    }
    #[test]
    fn empty_and_huge() {
        assert!(layout(std::iter::empty(), 0, 200., 200.).is_empty());
        assert_eq!(
            layout(std::iter::repeat_n(1, 1_000_000), 1_000_000, 500., 500.).len(),
            1
        );
    }
}
