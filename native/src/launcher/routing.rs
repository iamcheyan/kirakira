//! Translate controller, touch and accessibility actions into launcher routes.
use super::{
    home::{Cue, Home, Route},
    interaction::{DockButton, Gesture, HeaderTool, Hit, StatusButton, SurfaceFocus},
};
use crate::{
    input::Key,
    library::{
        browser::{self, Empty},
        search, shelf,
    },
};

impl Home {
    fn dock_button(&mut self, button: DockButton) -> Option<Route> {
        if self.b.moving() {
            return None;
        }
        if button == DockButton::Apps {
            self.open_folder(browser::APPS);
            return None;
        }
        if !self.b.tray_keys().is_empty() || !self.b.has_options() {
            return None;
        }
        self.clear_focus();
        Some(Route::Move)
    }
    pub fn launch(&mut self) -> Option<Route> {
        if let Some(i) = self.focus.upper_status {
            return self.status(i);
        }
        if let SurfaceFocus::Tool(i) = self.b.surface() {
            return self.tool(i);
        }
        if let SurfaceFocus::Dock(button) = self.b.surface() {
            return self.dock_button(button);
        }
        if self.b.moving() {
            self.drop_item(true);
            return None;
        }
        if self.b.tab() == &browser::Tab::Videos {
            return self.videos_route(self.video_cursor);
        }
        let Some(e) = self.b.highlighted().filter(|e| !e.is_setup()) else {
            return match self.b.empty(self.hw.file_access, self.reading) {
                Some(Empty::Scanning) => {
                    self.sound(Cue::Bump, 0);
                    None
                }
                Some(Empty::Customize) => Some(Route::SystemFolders),
                Some(Empty::Access) => Some(Route::Access),
                Some(Empty::Choose) => Some(Route::Choose),
                Some(Empty::Rescan) => Some(Route::Scan),
                None if self.b.tab() == &browser::Tab::Search => Some(Route::Search),
                None => {
                    self.tab(if self.b.tab() == &browser::Tab::Apps {
                        shelf::HOME
                    } else {
                        browser::ALL
                    });
                    None
                }
            };
        };
        if let Some(section) = e.setting() {
            return Some(Route::Preference(section));
        }
        let key = e.key.clone();
        if e.folder() {
            self.open_folder(&key);
            None
        } else {
            Some(Route::Launch(key))
        }
    }
    fn tool(&mut self, i: HeaderTool) -> Option<Route> {
        // Keep focus while cycling grid sizes or sort orders.
        if i != HeaderTool::Quick
            && !(matches!(i, HeaderTool::Grid | HeaderTool::Sort)
                && self.b.surface() == SurfaceFocus::Tool(i))
        {
            self.clear_focus();
        }
        self.sound(Cue::Confirm, 0);
        match i {
            HeaderTool::Primary if self.b.tab() == &browser::Tab::Videos => {
                return Some(Route::VideoMenu);
            }
            HeaderTool::Primary if self.b.home() => return Some(Route::Menu),
            HeaderTool::Primary => return self.back(),
            HeaderTool::Grid => {
                self.set_density(self.density.next(1));
                return Some(Route::Density);
            }
            HeaderTool::Sort if self.b.system() => {
                let orders = browser::Order::ALL;
                let order = orders[(self.b.order() as usize + 1) % orders.len()];
                self.b.select_order(&mut self.prefs, order);
                self.refresh_layout();
            }
            HeaderTool::Quick => return Some(Route::Quick),
            HeaderTool::Sort => {}
            HeaderTool::Category => {
                let video = self.b.tab() != &browser::Tab::Videos;
                self.category(video);
            }
        }
        None
    }
    fn status(&mut self, i: StatusButton) -> Option<Route> {
        self.sound(Cue::Confirm, 0);
        match i {
            StatusButton::Home => {
                self.clear_focus();
                self.category(self.prefs.flag("homeVideos", false));
                None
            }
            StatusButton::Playing => Some(Route::Playing),
            StatusButton::Quick => Some(Route::Quick),
            StatusButton::Settings => {
                self.open_folder(shelf::SETTINGS);
                None
            }
        }
    }
    pub fn key(&mut self, k: Key, repeat: bool) -> Option<Route> {
        if !self.b.loaded() && k != Key::Confirm {
            return None;
        }
        if self.b.tab() == &browser::Tab::Videos && self.grid_focus() && k.arrow() {
            let grid = super::video_grid::VideoGrid::new(self.panel());
            match grid.step(self.video_cursor, self.videos.len(), k) {
                None => {
                    self.b
                        .focus_surface(SurfaceFocus::Tool(HeaderTool::Category));
                }
                Some(index) => self.video_cursor = index,
            }
            self.sound(Cue::Focus, k.delta());
            return None;
        }
        if self.b.tab() == &browser::Tab::Videos && self.grid_focus() && k == Key::Details {
            if let Some(video) = self.videos.get(self.video_cursor) {
                let path = video.path.clone();
                self.toggle_video_watched(&path);
                self.sound(Cue::Toggle, 0);
            }
            return None;
        }
        if self.b.tab() == &browser::Tab::Videos
            && self.grid_focus()
            && matches!(k, Key::Options | Key::Details)
        {
            return self
                .videos
                .get(self.video_cursor)
                .map(|v| Route::VideoOptions(v.path.clone()));
        }
        match k {
            k if k.arrow() => self.move_cursor(k, repeat),
            Key::Confirm => return self.launch(),
            Key::Cancel => return self.back(),
            Key::LeftTrigger | Key::RightTrigger if self.b.home() && !self.b.moving() => {
                let video = k == Key::RightTrigger;
                if (self.b.tab() == &browser::Tab::Videos) != video {
                    self.sound(Cue::Confirm, 0);
                    self.category(video);
                    self.clear_focus();
                }
            }
            Key::Previous | Key::Next | Key::LeftTrigger | Key::RightTrigger => {
                self.page(k.delta())
            }
            _ if self.b.moving() => return None,
            Key::Details | Key::Options if self.item_focus() => {
                return Some(if k == Key::Details {
                    Route::Details
                } else {
                    Route::Organize
                });
            }
            Key::Menu => return Some(Route::Menu),
            Key::Swap => return Some(Route::Swap),
            Key::Controls => return Some(Route::Quick),
            Key::Apps => return self.dock_button(DockButton::Apps),
            Key::Search => {
                self.clear_focus();
                self.sound(Cue::Confirm, 0);
                return Some(Route::Search);
            }
            Key::Character(c) => self.jump(Some(search::bucket(&c.to_string())), 0),
            _ => {}
        }
        None
    }
    fn activate_tile_or_tray(
        &mut self,
        i: usize,
        tray: bool,
        g: Gesture,
        accessibility: bool,
    ) -> Option<Route> {
        let key = if tray {
            self.b.tray_keys()
        } else {
            self.b.items()
        }
        .get(i)?
        .clone();
        if g == Gesture::Extra(0) {
            self.favorite(&key);
            return None;
        }
        let picked = self.grid_focus() && self.b.cursor() == i;
        self.clear_focus();
        if tray {
            self.b.focus_surface(SurfaceFocus::Tray(i));
        } else {
            self.b.go(i);
        }
        self.sound(Cue::Focus, 0);
        match g {
            Gesture::Hold => Some(Route::Organize),
            Gesture::Extra(_) => Some(Route::Details),
            Gesture::Tap if tray || picked || accessibility || self.b.moving() => self.launch(),
            _ => None,
        }
    }
    pub fn activate(&mut self, hit: Hit, g: Gesture, accessibility: bool) -> Option<Route> {
        if let Gesture::Page(delta) = g {
            self.page(delta);
            return None;
        }
        if self.b.moving()
            && !(g == Gesture::Tap
                && matches!(hit, Hit::Tile(_) | Hit::Action(0 | 1) | Hit::Page(_)))
        {
            return None;
        }
        match hit {
            Hit::Video(i) if g == Gesture::Hold => self
                .videos
                .get(i)
                .map(|v| Route::VideoOptions(v.path.clone())),
            Hit::Video(i) => {
                let picked = self.grid_focus() && self.video_cursor == i;
                if i >= self.videos.len() {
                    return None;
                }
                self.clear_focus();
                self.video_cursor = i;
                self.sound(Cue::Focus, 0);
                if picked || accessibility {
                    self.videos_route(i)
                } else {
                    None
                }
            }
            Hit::VideoOptions(i) => self
                .videos
                .get(i)
                .map(|v| Route::VideoOptions(v.path.clone())),
            Hit::PreviewOpen => {
                self.clear_focus();
                self.launch()
            }
            Hit::PreviewOptions => Some(Route::Organize),
            Hit::VideoPreviewPlay => self.videos_route(self.video_cursor),
            Hit::VideoPreviewWatched => {
                let path = self.videos.get(self.video_cursor)?.path.clone();
                self.toggle_video_watched(&path);
                self.sound(Cue::Toggle, 0);
                None
            }
            Hit::VideoPreviewOptions => self
                .videos
                .get(self.video_cursor)
                .map(|v| Route::VideoOptions(v.path.clone())),
            Hit::Category(video) => {
                self.category(video);
                None
            }
            Hit::Tool(HeaderTool::Primary)
                if g == Gesture::Extra(1) || self.b.home() && g == Gesture::Extra(0) =>
            {
                Some(Route::Quick)
            }
            Hit::Tool(HeaderTool::Primary) | Hit::Status(StatusButton::Home)
                if g == Gesture::Extra(0) =>
            {
                Some(Route::Menu)
            }
            Hit::Shade if self.b.folder() => self.tool(HeaderTool::Primary),
            Hit::Tool(i) => self.tool(i),
            Hit::Status(i) => self.status(i),
            Hit::Tile(i) => self.activate_tile_or_tray(i, false, g, accessibility),
            Hit::Tray(i) => self.activate_tile_or_tray(i, true, g, accessibility),
            Hit::Artwork if g == Gesture::Hold => {
                let item = self.b.highlighted()?;
                if self.layout().side() && self.b.side_cover_folder(item).is_some() {
                    return None;
                }
                let key = item.key.clone();
                self.b.toggle_logo(&key, &mut self.prefs)?;
                self.sound(Cue::Toggle, 0);
                None
            }
            Hit::Artwork => Some(Route::Details),
            Hit::Page(delta) => {
                self.page(delta);
                None
            }
            Hit::Favorite => {
                let key = self.b.highlighted()?.key.clone();
                self.favorite(&key);
                None
            }
            Hit::Empty => {
                self.clear_focus();
                self.launch()
            }
            Hit::Dock(button) => self.dock_button(button),
            Hit::Action(i) if self.b.moving() => {
                self.drop_item(i == 1);
                None
            }
            Hit::Jump(b) => {
                self.jump(Some(b), 0);
                None
            }
            _ => None,
        }
    }

    pub(super) fn category(&mut self, video: bool) {
        if !self.b.loaded() || self.b.moving() {
            return;
        }
        self.prefs.set("homeVideos", video);
        let target = if video {
            browser::Tab::Videos
        } else {
            browser::Tab::Home
        };
        if self.b.tab() != &target {
            if video {
                self.refresh_videos();
            }
            self.visit(crate::library::browser::Location::Tab(target));
        }
    }

    fn videos_route(&mut self, index: usize) -> Option<Route> {
        if let Some(video) = self.videos.get(index) {
            Some(Route::VideoPlay(video.path.clone()))
        } else {
            None
        }
    }
}
