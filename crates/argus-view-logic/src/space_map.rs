//! Binary treemap of a descending, visible ranking. Merge tiny cells before
//! laying them out so the cost is independent of a directory's population.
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
fn split(rows: &mut [Tile], x: f32, y: f32, w: f32, h: f32) {
    if let [cell] = rows {
        cell.x = x;
        cell.y = y;
        cell.w = w;
        cell.h = h;
        return;
    }
    let total = rows.iter().map(|t| t.size as f64).sum::<f64>();
    let mut sum = rows[0].size as f64;
    let mut mid = 1;
    while mid + 1 < rows.len() && (sum + rows[mid].size as f64 / 2.) < total / 2. {
        sum += rows[mid].size as f64;
        mid += 1;
    }
    let ratio = (sum / total) as f32;
    let (a, b) = rows.split_at_mut(mid);
    if w >= h {
        let cut = w * ratio;
        split(a, x, y, cut, h);
        split(b, x + cut, y, w - cut, h)
    } else {
        let cut = h * ratio;
        split(a, x, y, w, cut);
        split(b, x, y + cut, w, h - cut)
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
    fn empty_and_huge() {
        assert!(layout(std::iter::empty(), 0, 200., 200.).is_empty());
        assert_eq!(
            layout(std::iter::repeat_n(1, 1_000_000), 1_000_000, 500., 500.).len(),
            1
        );
    }
}
