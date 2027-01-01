use super::*;
use crate::{
    input::grid::Grid,
    library::browser::{Browser, Location, Pickup, Placement, Tab},
    library::{prefs::Prefs, shelf::HOME},
    testing::{example, screen},
    ui::{Density, Layout, Panel},
};

fn horizontal(from: usize, count: usize, cols: usize, capacity: usize, direction: i32) -> usize {
    let pages: Vec<_> = (0..count).collect();
    let pages: Vec<_> = pages.chunks(capacity).collect();
    let page = from / capacity;
    let row = (from % capacity) / cols;
    let next = from.wrapping_add_signed(direction as isize);
    if next < count && next / cols == from / cols {
        return next;
    }
    let target = (page as i32 + direction).clamp(0, pages.len() as i32 - 1) as usize;
    if target == page {
        return from;
    }
    let rows = pages[target].chunks(cols);
    let dst = rows.clone().nth(row).or_else(|| rows.last()).unwrap();
    if direction < 0 {
        *dst.last().unwrap()
    } else {
        dst[0]
    }
}
fn vertical(from: usize, count: usize, cols: usize, direction: i32) -> usize {
    let row = from / cols;
    let wanted = row.wrapping_add_signed(direction as isize);
    if wanted >= count.div_ceil(cols) {
        return from;
    }
    (wanted * cols + from % cols).min(count - 1)
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    Left,
    Right,
    Up,
    Down,
    Previous,
    Next,
    Begin,
    Commit,
    Resize,
    Density,
    Cancel,
    Reload,
}

fn operation() -> impl Strategy<Value = Op> {
    prop_oneof![
        Just(Op::Left),
        Just(Op::Right),
        Just(Op::Up),
        Just(Op::Down),
        Just(Op::Previous),
        Just(Op::Next),
        Just(Op::Begin),
        Just(Op::Commit),
        Just(Op::Resize),
        Just(Op::Density),
        Just(Op::Cancel),
        Just(Op::Reload),
    ]
}

fn replay(count: usize, history: Vec<Op>) {
    let mut p = Prefs::default();
    let mut b = Browser::new(&mut p);
    let data = example(1, count, 0);
    let mut committed = data.games.iter().map(|e| e.key.clone()).collect::<Vec<_>>();
    b.edit_shelf(|s| {
        for key in &committed {
            s.add(HOME, key);
        }
    });
    // This fixture has only loose game shortcuts. Keep the automatic folder hidden.
    if b.shelf().show_new() {
        b.edit_shelf(|s| s.toggle_auto_add());
    }
    b.install(data, &mut p, false);
    assert!(b.edit_shelf(|s| s.remove(HOME, crate::library::shelf::SETTINGS)));
    p.save_shelf(b.shelf());
    let mut cursor = 0usize;
    let mut origin = None;
    let mut shape = 0;
    let mut density = Density::Medium;
    let mut key = None;
    for op in history {
        if op == Op::Resize {
            shape = (shape + 1) % 3;
        }
        if op == Op::Density {
            density = density.next(1);
        }
        let (width, height) = match shape {
            0 => (1280, 960),
            1 => (1920, 1080),
            _ => (2560, 1440),
        };
        let panel = Panel::new(screen(width, height), false);
        b.resize(Layout::library(panel, &b, density).grid);
        let cols = b.grid().columns as usize;
        let capacity = cols * b.grid().rows as usize;
        let dir = if matches!(op, Op::Left | Op::Up | Op::Previous) {
            -1
        } else {
            1
        };
        match op {
            Op::Left | Op::Right | Op::Up | Op::Down => {
                let delta = if matches!(op, Op::Left | Op::Right) {
                    dir
                } else {
                    dir * cols as i32
                };
                let predicted = b.predict(delta).unwrap().key.clone();
                cursor = if matches!(op, Op::Left | Op::Right) {
                    horizontal(cursor, count, cols, capacity, dir)
                } else {
                    vertical(cursor, count, cols, dir)
                };
                b.step(delta);
                assert_eq!(b.selected().unwrap().key, predicted);
            }
            Op::Previous | Op::Next => {
                cursor = (((cursor / capacity) as i32 + dir)
                    .clamp(0, count.div_ceil(capacity) as i32 - 1)
                    as usize
                    * capacity
                    + cursor % capacity)
                    .min(count - 1);
                b.page(dir);
            }
            Op::Begin if origin.is_none() => {
                b.begin_move(Pickup::Selected);
                origin = Some(cursor);
                key = Some(committed[cursor].clone());
            }
            Op::Commit | Op::Cancel if origin.is_some() => {
                let from = origin.take().unwrap();
                if op == Op::Commit {
                    let e = committed.remove(from);
                    committed.insert(cursor, e);
                } else {
                    cursor = from;
                }
                b.place(
                    &mut p,
                    if op == Op::Commit {
                        Placement::Here
                    } else {
                        Placement::Cancel
                    },
                );
                key = None;
            }
            Op::Reload if origin.is_none() => {
                b = Browser::new(&mut p);
                b.install(example(1, count, 0), &mut p, false);
                b.focus(&committed[cursor]);
                b.resize(Layout::library(panel, &b, density).grid);
            }
            _ => {}
        }
        let mut visible = committed.clone();
        if let Some(from) = origin {
            visible.remove(from);
            visible.insert(cursor, key.clone().unwrap());
        }
        assert_eq!(b.items(), visible);
        assert_eq!(b.moving(), origin.is_some());
        assert_eq!(b.cursor(), cursor);
        assert_eq!(b.start(), cursor / capacity * capacity);
        assert_eq!(b.pages(), count.div_ceil(capacity));
        assert_eq!(
            b.bottom_row(),
            cursor / cols == (count.min(b.start() + capacity) - 1) / cols
        );
        assert_eq!(
            b.shelf()
                .row(HOME)
                .iter()
                .filter(|s| **s != "sys0")
                .collect::<Vec<_>>(),
            committed.iter().collect::<Vec<_>>()
        );
    }
}
proptest! {
    #![proptest_config(super::cases())]

    #[test]
    fn navigation_never_loses_an_item(actions in prop::collection::vec(-5i32..=5, 1..80)) {
        let mut prefs = Prefs::default();
        let mut b = Browser::new(&mut prefs);
        b.install(example(3, 3, 1), &mut prefs, false);
        b.visit(Location::Tab(Tab::All));
        b.resize(Grid {
            columns: 3,
            rows: 2,
        });
        for i in actions {
            if i.abs() > 3 {
                b.page(i);
            } else {
                b.step(i);
            }
            prop_assert!(
                b.selected().is_some()
                    && b.cursor() >= b.start()
                    && b.cursor() < b.start() + b.capacity()
            );
        }
    }

    #[test]
    fn focus_and_move_history(
        count in 1usize..82,
        history in prop::collection::vec(operation(), 1..=55)
    ) {
        replay(count, history);
    }

    #[test]
    fn folder_edges_keep_the_current_list(
        count in 1usize..17,
        forward in any::<bool>(),
    ) {
        let mut prefs = Prefs::default();
        let mut b = Browser::new(&mut prefs);
        b.install(example(2, count, 0), &mut prefs, false);
        b.visit(Location::Tab(Tab::Folder("sys0".into())));
        b.resize(Grid { columns: 3, rows: 3 });
        let edge = if forward { b.items_count() - 1 } else { 0 };
        b.go(edge);
        let key = b.selected().unwrap().key.clone();
        let dir = if forward { 1 } else { -1 };
        prop_assert_eq!(&b.predict(dir).unwrap().key, &key);
        b.step(dir);
        prop_assert_eq!(b.tab().as_key(), "sys0");
        prop_assert_eq!(b.cursor(), edge);
    }

    #[test]
    fn pages_keep_the_nearest_occupied_row(
        count in 1usize..240,
        cols in 2usize..13,
        rows in 1usize..6,
        start in 0usize..240,
        forward in any::<bool>()
    ) {
        let from = start % count;
        let grid = Grid {
            columns: cols as i32,
            rows: rows as i32,
        };
        let dir = if forward { 1 } else { -1 };
        let actual = grid.destination(from as i32, count as i32, dir).unwrap_or(from as i32);
        prop_assert_eq!(
            actual,
            horizontal(from, count, cols, cols * rows, dir) as i32
        );
    }
}
