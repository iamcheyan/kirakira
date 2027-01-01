use super::*;
impl Browser {
    pub fn shift_tray(&mut self, prefs: &mut Prefs, delta: i32) {
        if let Some(tray) = self.nav.shift_tray(delta) {
            self.view.shelf.reorder(TRAY, tray);
            self.save_shelf(prefs);
        }
    }
    fn displaced_system(&self, old: &str) -> String {
        // A removed card can leave both games and hidden system folders in the tray.
        self.store
            .index
            .get(old)
            .map_or_else(
                || {
                    if !self.view.shelf.visible(old) {
                        old
                    } else if old.starts_with(crate::library::shelf::APP_PREFIX) {
                        ""
                    } else {
                        old.split_once('/').map_or("", |(id, _)| id)
                    }
                },
                Entry::system_id,
            )
            .to_owned()
    }
    pub(super) fn replace_tray(&mut self, old: &str, key: &str) -> bool {
        let mut order = self.view.shelf.row(TRAY).to_vec();
        let Some(slot) = order.iter_mut().find(|id| id.as_str() == old) else {
            return false;
        };
        let Some(item) = self.store.index.get(key) else {
            return false;
        };
        *slot = key.to_owned();
        let system = self.displaced_system(old);
        self.view.shelf.relocate(old, &system, HOME);
        self.view.shelf.relocate(key, item.system_id(), TRAY);
        self.view.shelf.reorder(TRAY, &order);
        true
    }
    pub(super) fn relocate(&mut self, key: &str, to: &str) {
        let Some(item) = self.store.index.get(key) else {
            return;
        };
        self.view.shelf.relocate(key, item.system_id(), to);
        self.finish_move(to == HOME);
    }
    pub(super) fn can_drag(&self, item: &Entry) -> bool {
        !item.is_setup() && (!item.folder() || (self.sortable() && self.items_count() > 1))
    }
    pub(super) fn destination_folder(&self, id: &str) -> bool {
        id != SETTINGS
            && (self.view.shelf.visible(id) || self.view.shelf.contains(TRAY, id))
            && self.entry(id).is_some_and(Entry::folder)
    }
    /// Stage a tile on the visible grid without editing the saved shelf.
    pub(super) fn preview_home(&mut self) {
        let items = self.view.resolve(&self.store, HOME);
        self.preview_source = Some(self.tab().clone());
        self.nav.preview_home(items, &self.store);
    }
    pub(super) fn finish_move(&mut self, save: bool) {
        if let Some(row) = self.nav.end_drag(save && self.sortable()) {
            self.view.shelf.reorder(row.tab.as_key(), &row.items);
            if self.view.shelf.custom(row.tab.as_key()) {
                let id = row.tab.as_key().to_owned();
                self.refresh_folder(&id);
            }
        }
    }
    fn destination(&self, delta: i32) -> usize {
        self.grid()
            .destination(self.cursor() as i32, self.items().len() as i32, delta)
            .map_or(self.cursor(), |index| index as usize)
    }
    pub fn predict(&self, delta: i32) -> Option<&Entry> {
        if self.moving() {
            return self.selected();
        }
        self.entry_at(self.items(), self.destination(delta))
    }
    pub fn step(&mut self, delta: i32) {
        if self.items().is_empty() {
            return;
        }
        self.go(self.destination(delta));
    }
}
