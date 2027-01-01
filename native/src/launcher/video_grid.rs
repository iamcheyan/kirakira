//! Shared geometry and navigation for the video library.
use super::layout::{Panel, Rect};
use crate::input::Key;

#[derive(Debug, Clone, Copy)]
pub struct VideoGrid {
    pub columns: usize,
    pub rows: usize,
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub column_gap: f32,
    pub row_gap: f32,
}

impl VideoGrid {
    /// Title and details below each thumbnail.
    const CAPTION: f32 = 100.;
    /// Shared by the grid, its footer and the preview on the other screen.
    pub fn margin(p: Panel) -> f32 {
        p.inset + p.pick(72., 48.)
    }
    pub fn new(p: Panel) -> Self {
        let columns = if p.w >= 1550. { 4 } else { 3 };
        let margin = Self::margin(p);
        let column_gap = p.pick(32., 24.);
        let row_gap = 64.;
        let body_top = p.header_height() + 20.;
        let available = p.h - 112. - body_top;
        let max_width = ((available - row_gap) / 2. - Self::CAPTION) * 16. / 9.;
        let width = ((p.w - margin * 2. - column_gap * (columns - 1) as f32) / columns as f32)
            .min(max_width);
        let height = width * 9. / 16. + Self::CAPTION;
        let rows = 2;
        let spare = (available - rows as f32 * height - row_gap).max(0.);
        let top = body_top + spare * 0.4;
        let left = (p.w - width * columns as f32 - column_gap * (columns - 1) as f32) / 2.;
        Self {
            columns,
            rows,
            left,
            top,
            width,
            height,
            column_gap,
            row_gap,
        }
    }
    pub fn capacity(self) -> usize {
        self.columns * self.rows
    }
    pub fn pages(self, count: usize) -> usize {
        count.div_ceil(self.capacity()).max(1)
    }
    pub fn rect(self, slot: usize) -> Rect {
        let x = self.left + (slot % self.columns) as f32 * (self.width + self.column_gap);
        let y = self.top + (slot / self.columns) as f32 * (self.height + self.row_gap);
        Rect::new(x, y, x + self.width, y + self.height)
    }
    /// None means focus should move to the header.
    pub fn step(self, index: usize, count: usize, key: Key) -> Option<usize> {
        if count == 0 {
            return None;
        }
        let index = index.min(count - 1);
        let col = index % self.columns;
        match key {
            Key::Up if index < self.columns => None,
            Key::Up => Some(index - self.columns),
            Key::Down if (index / self.columns + 1) * self.columns < count => {
                Some((index + self.columns).min(count - 1))
            }
            Key::Left if col > 0 => Some(index - 1),
            Key::Right if col + 1 < self.columns && index + 1 < count => Some(index + 1),
            _ => Some(index),
        }
    }
    pub fn page_target(self, index: usize, count: usize, delta: i32) -> usize {
        if count == 0 {
            return 0;
        }
        let page = index.min(count - 1) / self.capacity();
        let target =
            (page as i64 + i64::from(delta)).clamp(0, self.pages(count) as i64 - 1) as usize;
        (target * self.capacity() + index % self.capacity()).min(count - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn directions_and_pages_are_bounded() {
        let g = VideoGrid::new(Panel::default());
        let n = g.capacity() + 2;
        assert_eq!(g.step(0, n, Key::Up), None);
        assert_eq!(g.step(0, n, Key::Right), Some(1));
        assert_eq!(g.step(1, n, Key::Left), Some(0));
        assert_eq!(g.step(0, n, Key::Down), Some(g.columns));
        assert_eq!(g.step(g.columns, n, Key::Up), Some(0));
        assert_eq!(g.step(n - 1, n, Key::Down), Some(n - 1));
        assert!(g.rect(g.capacity() - 1).b < Panel::default().h - 100.);
        assert_eq!(g.page_target(0, n, 1), g.capacity());
        assert_eq!(g.page_target(g.capacity(), n, 1), g.capacity());
        assert_eq!(g.page_target(g.capacity(), n, -1), 0);
    }
}
