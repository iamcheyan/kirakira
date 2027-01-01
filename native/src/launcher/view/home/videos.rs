//! The video library. The grid and the preview share margins and materials.
use super::*;
use crate::launcher::{language::translate, video_grid::VideoGrid};
use crate::library::videos::Video;

fn details(video: &Video) -> String {
    if video.size == 0 {
        return "Empty file".into();
    }
    match video.definition_label() {
        Some(definition) => format!("{}  ·  {definition}", video.size_label()),
        None => video.size_label(),
    }
}

fn play_mark(d: &mut Draw, x: f32, y: f32, size: f32, color: Color) {
    use Point::*;
    let (w, h) = (size * 0.42, size * 0.5);
    // The centroid, not the bounding box, looks centered.
    let x = x + size * 0.07;
    d.path(
        &[
            Move(x - w, y - h * 0.8),
            Quad(x - w, y - h * 1.1, x - w * 0.68, y - h * 0.95),
            Line(x + w * 0.9, y - h * 0.16),
            Quad(x + w * 1.15, y, x + w * 0.9, y + h * 0.16),
            Line(x - w * 0.68, y + h * 0.95),
            Quad(x - w, y + h * 1.1, x - w, y + h * 0.8),
            Close,
        ],
        Ink::Solid(color),
    );
}

/// A tinted card for videos without a picture. The title picks the tint, so a
/// video keeps its color when the order changes.
fn placeholder(d: &mut Draw, r: Rect, radius: f32, title: &str) {
    let p = d.p;
    let hash = title.bytes().fold(0x811c_9dc5_u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    });
    let hue = p.toolbar[1 + (hash >> 8) as usize % 5];
    d.gradient(
        r,
        radius,
        &p.pick(
            [mix(WHITE, hue, 0.34), mix(WHITE, hue, 0.56)],
            [mix(p.tile, hue, 0.40), mix(p.canvas, hue, 0.17)],
        ),
    );
    d.save();
    d.clip(r, radius);
    for (size, opacity) in [(1.15, 20), (0.78, 24), (0.44, 30)] {
        d.circle(
            r.r - r.h() * 0.06,
            r.b + r.h() * 0.02,
            r.h() * size,
            alpha(p.pick(WHITE, hue), opacity * p.pick(3, 1)),
        );
    }
    d.restore();
    let disc = (r.h() * 0.17).min(64.);
    d.circle(r.x(), r.y(), disc, alpha(WHITE, p.pick(150, 36)));
    d.ring(r.x(), r.y(), disc, alpha(WHITE, p.pick(220, 84)), 2.);
    let ink = p.pick(mix(hue, BLACK, 0.3), WHITE);
    play_mark(d, r.x(), r.y(), disc * 0.78, ink);
}

fn picture(d: &mut Draw, video: &Video, r: Rect, radius: f32, large: bool) {
    for (spread, opacity) in [(12., 14), (7., 20), (3., 30)] {
        d.round(
            r.inset(-spread).offset(0., 7.),
            radius + spread,
            alpha(BLACK, d.p.pick(opacity / 2, opacity)),
        );
    }
    let small = Image::Video(video.path.clone(), video.size, video.modified);
    let preview = Image::VideoPreview(video.path.clone(), video.size, video.modified);
    if !(large && d.cover(&preview, r, radius)) && !d.cover(&small, r, radius) {
        if video.size == 0 || d.painter.failed(&small) {
            placeholder(d, r, radius, &video.title());
        } else {
            d.round(r, radius, mix(d.p.canvas, d.p.tile, 0.5));
        }
    }
    d.edge(
        r.inset(0.75),
        radius,
        d.p.pick(alpha(BLACK, 22), alpha(WHITE, 30)),
        1.5,
    );
}

pub(super) fn list(d: &mut Draw, h: &Home) {
    let p = d.panel;
    let grid = VideoGrid::new(p);
    let count = h.videos.len();
    if count == 0 {
        d.fit(
            "No videos yet",
            (p.w * 0.5, p.h * 0.45),
            TextStyle::bold(48., d.p.ink, Align::Center),
            p.w - 80.,
        );
        d.fit(
            "Open the menu to choose your video folder.",
            (p.w * 0.5, p.h * 0.45 + 62.),
            TextStyle::bold(31., d.p.muted, Align::Center),
            p.w - 80.,
        );
        return;
    }
    let current = h.video_cursor.min(count - 1) / grid.capacity();
    let pages = grid.pages(count);
    let pager = &h.focus.pager;
    let moving = pager.offset != 0. || pager.crossed != 0;
    let page = if moving {
        (current as i32 + pager.crossed).clamp(0, pages as i32 - 1) as usize
    } else {
        current
    };
    d.save();
    d.clip(Rect::new(0., grid.top - 32., p.w, p.h - 104.), 0.);
    let offset = if moving { pager.offset } else { 0. };
    draw_page(d, h, grid, page, offset, !moving);
    if moving {
        let direction = if pager.offset > 0. { -1 } else { 1 };
        let adjacent = page as i32 + direction;
        if (0..pages as i32).contains(&adjacent) {
            let dx = pager.offset + direction as f32 * h.page_width();
            draw_page(d, h, grid, adjacent as usize, dx, false);
        }
        d.animate();
    }
    d.restore();
    footer(d, h, grid, current, pages);
}

fn footer(d: &mut Draw, h: &Home, grid: VideoGrid, page: usize, pages: usize) {
    let p = d.panel;
    let y = h.layout().page_dots_y();
    let mut left = grid.left;
    if pages > 1 {
        let n = pages.min(7) as f32;
        d.page_dots(left + 11. + (n - 1.) * 18., y, page, pages);
        left += n * 36. + 14.;
    }
    d.label(
        &format!("{} / {}", h.video_cursor + 1, h.videos.len()),
        (left, y + 8.),
        TextStyle::bold(24., d.p.muted, Align::Left),
    );
    let style = ButtonStyle::read(h);
    let mut right = p.w - grid.left;
    for (button, label) in [
        (Button::Cancel, "Back"),
        (Button::Y, "Manage"),
        (Button::X, "Watched"),
        (Button::Confirm, "Play"),
    ] {
        right = style.text_hint(d, button, label, right, y);
    }
}

fn draw_page(d: &mut Draw, h: &Home, grid: VideoGrid, page: usize, dx: f32, interactive: bool) {
    let first = page * grid.capacity();
    let p = d.p;
    for (slot, video) in h
        .videos
        .iter()
        .enumerate()
        .skip(first)
        .take(grid.capacity())
    {
        let card = grid.rect(slot - first).offset(dx, 0.);
        let focused = h.grid_focus() && h.video_cursor == slot;
        let radius = 18.;
        let mut thumb = Rect::new(card.l, card.t, card.r, card.t + card.w() * 9. / 16.);
        if h.focus.pressed == Hit::Video(slot) {
            thumb = thumb.enlarge(0.98);
        }
        picture(d, video, thumb, radius, false);
        let watched = h.video_watched(&video.path);
        if watched {
            d.round(thumb, radius, alpha(BLACK, 96));
            let (x, y) = (thumb.r - 32., thumb.b - 32.);
            d.circle(x, y, 19., p.accent);
            d.glyph("check-fat-duotone", x, y, 25., p.pick(WHITE, 0xff10201e));
        }
        if focused && d.show_focus {
            d.focus_ring(thumb.inset(-8.), radius + 8.);
        }
        let title = video.title();
        let line = d.ellipsis(&title, card.w() - 4., 28., Weight::Bold);
        d.label(
            &line,
            (card.l + 2., card.b - 48.),
            TextStyle::bold(
                28.,
                if watched && !focused { p.muted } else { p.ink },
                Align::Left,
            ),
        );
        d.label(
            &details(video),
            (card.l + 2., card.b - 12.),
            TextStyle::bold(23., p.muted, Align::Left),
        );
        if interactive {
            d.node(
                Node::new(Hit::Video(slot), card, title.clone())
                    .selected(focused)
                    .hold("Options"),
            );
        }
        if focused {
            let more = Rect::square(thumb.r - 34., thumb.t + 34., 40.);
            d.circle(more.x(), more.y(), 20., alpha(BLACK, 150));
            d.glyph("dots-three-bold", more.x(), more.y(), 26., WHITE);
            if interactive {
                d.node(Node::new(
                    Hit::VideoOptions(slot),
                    more.inset(-12.),
                    format!("Options for {title}"),
                ));
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Mark {
    Play,
    Glyph(&'static str),
}

fn action(d: &mut Draw, h: &Home, hit: Hit, r: Rect, label: &str, mark: Mark, primary: bool) {
    let p = d.p;
    let pressed = h.focus.pressed == hit;
    let radius = 24.;
    let ink = if primary {
        let fill = p.pick(p.focus, p.accent);
        d.round(r.offset(0., 5.), radius, alpha(BLACK, p.pick(26, 60)));
        d.round(
            r,
            radius,
            if pressed {
                mix(fill, BLACK, 0.16)
            } else {
                fill
            },
        );
        p.pick(WHITE, 0xff0e1f1d)
    } else {
        let lift = if pressed { 0.16 } else { 0. };
        d.round(r, radius, mix(mix(p.canvas, p.tile, 0.72), p.ink, lift));
        d.edge(r.inset(0.75), radius, alpha(p.ink, 30), 1.5);
        p.ink
    };
    let (size, icon, gap) = (29., 32., 14.);
    let width = d.width(label, size).min(r.w() - icon - gap - 40.);
    let left = r.x() - (icon + gap + width) * 0.5;
    match mark {
        Mark::Play => play_mark(d, left + icon * 0.5, r.y(), 27., ink),
        Mark::Glyph(name) => d.glyph(name, left + icon * 0.5, r.y(), icon, ink),
    }
    d.fit(
        label,
        (left + icon + gap, r.y() + size * 0.35),
        TextStyle::bold(size, ink, Align::Left),
        width + 1.,
    );
}

/// The selected video on the other display. Everything shares the picture's edges.
pub(super) fn preview(d: &mut Draw, h: &Home) {
    let panel = d.panel;
    let p = d.p;
    let Some(video) = h.videos.get(h.video_cursor) else {
        let y = panel.h * 0.45;
        d.glyph("monitor-play-duotone", panel.w * 0.5, y, 130., p.muted);
        d.fit(
            "No videos yet",
            (panel.w * 0.5, y + 124.),
            TextStyle::bold(42., p.ink, Align::Center),
            panel.w - 100.,
        );
        d.upper_status(h, None, false);
        return;
    };
    let top = panel.header_height() + 12.;
    let height = panel.h - top - 272.;
    // A slight crop lets the picture span the page on a 4:3 screen.
    let width = (panel.w - VideoGrid::margin(panel) * 2.).min(height * 2.1);
    let cover = Rect::new(
        (panel.w - width) * 0.5,
        top,
        (panel.w + width) * 0.5,
        top + height,
    );
    picture(d, video, cover, 26., true);

    d.fit(
        &video.title(),
        (cover.l + 2., cover.b + 60.),
        TextStyle::bold(38., p.ink, Align::Left),
        cover.w() - 4.,
    );
    let watched = h.video_watched(&video.path);
    let baseline = cover.b + 104.;
    d.label(
        &details(video),
        (cover.l + 2., baseline),
        TextStyle::bold(26., p.muted, Align::Left),
    );
    let status = translate(if watched { "Watched" } else { "Unwatched" }, d.language).to_owned();
    d.label(
        &status,
        (cover.r - 2., baseline),
        TextStyle::bold(
            26.,
            if watched { p.accent_ink } else { p.muted },
            Align::Right,
        ),
    );

    action_bar(
        d,
        h,
        "",
        Rect::new(cover.l, cover.b + 140., cover.r, cover.b + 224.),
        &[
            (Hit::VideoPreviewPlay, "Play", Mark::Play),
            (
                Hit::VideoPreviewWatched,
                if watched {
                    "Mark as unwatched"
                } else {
                    "Mark as watched"
                },
                Mark::Glyph("check-fat-duotone"),
            ),
            (
                Hit::VideoPreviewOptions,
                "Manage",
                Mark::Glyph("sliders-horizontal"),
            ),
        ],
    );
    d.upper_status(h, None, false);
}

/// The first action is primary and slightly wider than the others.
fn action_bar(d: &mut Draw, h: &Home, key: &str, r: Rect, items: &[(Hit, &str, Mark)]) {
    let gap = 16.;
    let unit = (r.w() - gap * (items.len() as f32 - 1.)) / (items.len() as f32 * 3. + 1.);
    let mut left = r.l;
    for (i, &(hit, label, mark)) in items.iter().enumerate() {
        let width = unit * if i == 0 { 4. } else { 3. };
        let button = Rect::new(left, r.t, left + width, r.b);
        action(d, h, hit, button, label, mark, i == 0);
        d.node(Node::new(hit, button, label).key(key));
        left = button.r + gap;
    }
}

/// Touch actions for the selected program, aligned with those for videos.
pub(super) fn program_actions(d: &mut Draw, h: &Home) {
    let Some(item) = h.b.highlighted() else {
        return;
    };
    let margin = VideoGrid::margin(d.panel);
    let r = Rect::new(
        margin,
        d.panel.h - 132.,
        d.panel.w - margin,
        d.panel.h - 48.,
    );
    let mut items = vec![(
        Hit::PreviewOpen,
        "Open",
        if item.folder() {
            Mark::Glyph("folder-open-fill")
        } else {
            Mark::Play
        },
    )];
    if !item.is_setup() {
        if !item.folder() {
            items.push(if item.favorite {
                (Hit::Favorite, "Unfavorite", Mark::Glyph("heart-fill"))
            } else {
                (Hit::Favorite, "Favorite", Mark::Glyph("heart"))
            });
        }
        items.push((
            Hit::PreviewOptions,
            "Options",
            Mark::Glyph("sliders-horizontal"),
        ));
    }
    action_bar(d, h, &item.key, r, &items);
}
