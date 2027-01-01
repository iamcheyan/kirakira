//! Quick controls share controller, touch and accessibility actions.
use super::*;
use crate::launcher::pages::Access;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Home,
    Companion,
    Brightness,
    Screens,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileAction {
    Wifi,
    Bluetooth,
    Swap,
    Switch,
    Blank,
    Screenshot,
    Sleep,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Tile(TileAction),
    Volume(i32),
    Brightness(i32),
    Mute,
    Link,
    Screens,
    Access,
    ManageAccess,
    ScreenBrightness { secondary: bool, percent: i32 },
}

#[derive(Clone, Debug)]
pub struct Controls {
    pub actions: Vec<TileAction>,
    pub index: usize,
    pub companion: bool,
    pub screens: bool,
}
pub fn sheet(h: &Home, source: Source) -> Sheet {
    let mut controls = Controls {
        actions: Vec::with_capacity(6),
        index: usize::from(source == Source::Brightness),
        companion: matches!(source, Source::Companion | Source::Brightness),
        screens: source == Source::Screens,
    };
    controls.sync(h);
    Sheet::new(
        if controls.screens {
            "Screen brightness"
        } else {
            "Quick controls"
        },
        Body::Quick(controls),
        vec![],
    )
}
pub fn tile(a: TileAction, h: &Home) -> (&'static str, &'static str, String, bool) {
    use TileAction::*;
    match a {
        Wifi => (
            "wifi-high-bold",
            "Wi-Fi",
            h.hw.network.label().into(),
            h.hw.network.access == crate::device::Access::Online,
        ),
        Bluetooth => (
            "link-bold",
            "Bluetooth",
            h.hw.bluetooth.clone().unwrap_or_else(|| "Settings".into()),
            h.hw.bluetooth.is_some(),
        ),
        Swap => (
            "swap",
            "Swap screens",
            if h.swapped() { "Swapped" } else { "Default" }.into(),
            h.swapped(),
        ),
        Switch => (
            "monitor-play-duotone",
            "Second screen",
            if h.dual { "On" } else { "Off" }.into(),
            h.dual,
        ),
        Blank => (
            "moon-stars-duotone",
            "Blank screen",
            "Tap to wake".into(),
            false,
        ),
        Screenshot => (
            "image-square-bold",
            "Screenshot",
            "Capture screen".into(),
            false,
        ),
        Sleep => (
            "moon-stars-duotone",
            "Sleep",
            "Turn screen off".into(),
            false,
        ),
    }
}
pub fn is_toggle(a: TileAction) -> bool {
    matches!(a, TileAction::Swap | TileAction::Switch)
}
pub fn is_disclosure(a: TileAction) -> bool {
    matches!(a, TileAction::Wifi | TileAction::Bluetooth)
}
fn run(action: Action) -> ResultAction {
    ResultAction::Command(Command::Quick(action), String::new())
}
impl Controls {
    pub fn cols(&self) -> usize {
        if self.actions.len() <= 4 { 2 } else { 3 }
    }
    pub fn sync(&mut self, h: &Home) {
        if self.screens {
            self.index = self
                .index
                .min(usize::from(h.hw.secondary_brightness.is_some()));
            return;
        }
        use TileAction::*;
        // Displays and accessibility access can change while this sheet is open.
        let selected = self
            .index
            .checked_sub(2)
            .and_then(|i| self.actions.get(i))
            .copied();
        self.actions.clear();
        self.actions.extend([Wifi, Bluetooth]);
        if self.companion {
            self.actions.push(Blank);
        } else {
            if h.dual {
                self.actions.push(Swap);
            }
            if h.info.physical {
                self.actions.push(Switch);
            }
        }
        if h.info.access == Access::Ready {
            self.actions.extend([Screenshot, Sleep]);
        }
        if self.index >= 2 {
            self.index = self
                .actions
                .iter()
                .position(|&a| Some(a) == selected)
                .map_or(0, |i| i + 2);
        }
    }
    pub fn rows(&self) -> usize {
        self.actions.len().div_ceil(self.cols())
    }
    fn movement(&mut self, k: Key) {
        let cols = self.cols();
        let i = self.index;
        let row = if i < 2 { i } else { (i - 2) / cols + 2 };
        let col = i.saturating_sub(2) % cols;
        let next = if k.vertical() {
            wrap_step(row, k.delta(), self.rows() + 2)
        } else {
            row
        };
        self.index = if next < 2 {
            next
        } else {
            let start = (next - 2) * cols;
            let size = (self.actions.len() - start).min(cols);
            let x = if k.vertical() {
                col.min(size - 1)
            } else {
                wrap_step(col, k.delta(), size)
            };
            start + x + 2
        };
    }
    fn screen_step(&self, h: &Home, percent: i32) -> ResultAction {
        if self.index == 0 && !h.hw.write_settings {
            return run(Action::Access);
        }
        if self.index == 1 && h.info.access != Access::Ready {
            return run(Action::ManageAccess);
        }
        if self.index == 1 && h.hw.secondary_brightness.is_none() {
            return ResultAction::Ignored;
        }
        run(Action::ScreenBrightness {
            secondary: self.index == 1,
            percent: percent.clamp(crate::device::Hardware::MIN_BRIGHTNESS, 100),
        })
    }
    fn screen_level(&self, h: &Home) -> i32 {
        if self.index == 1 {
            h.hw.secondary_brightness.unwrap_or(0)
        } else {
            h.hw.brightness
        }
    }
    fn step(&self, h: &Home, delta: i32) -> ResultAction {
        if self.screens {
            return self.screen_step(h, self.screen_level(h) + 5 * delta);
        }
        if self.index == 0 {
            run(Action::Volume(
                (h.hw.volume + delta).clamp(0, h.hw.max_volume.max(0)),
            ))
        } else {
            run(Action::Brightness(
                (h.hw.brightness + 5 * delta).clamp(crate::device::Hardware::MIN_BRIGHTNESS, 100),
            ))
        }
    }
    pub fn key(&mut self, h: &mut Home, k: Key) -> ResultAction {
        if self.screens {
            self.sync(h);
            if k == Key::Confirm {
                return match self.index {
                    0 if !h.hw.write_settings => run(Action::Access),
                    1 if h.info.access != Access::Ready => run(Action::ManageAccess),
                    _ => ResultAction::Changed,
                };
            }
            if k.arrow() {
                if k.vertical() {
                    let count = 1 + usize::from(h.hw.secondary_brightness.is_some());
                    self.index = wrap_step(self.index, k.delta(), count);
                    h.sound(Cue::Focus, k.delta());
                } else {
                    return self.step(h, k.delta());
                }
            }
            return ResultAction::Changed;
        }
        let was_tile = self.index >= 2;
        self.sync(h);
        // A disappearing tile must not redirect input to the volume slider.
        if was_tile && self.index < 2 {
            return ResultAction::Changed;
        }
        if k == Key::Confirm {
            return run(match self.index {
                0 => Action::Mute,
                1 if h.dual && !self.companion => Action::Screens,
                1 => Action::Link,
                i => match self.actions.get(i - 2) {
                    Some(&tile) => Action::Tile(tile),
                    None => return ResultAction::Ignored,
                },
            });
        }
        if k.arrow() {
            if !k.vertical() && self.index < 2 {
                return self.step(h, k.delta());
            }
            self.movement(k);
            h.sound(Cue::Focus, k.delta());
        }
        ResultAction::Changed
    }
    pub fn hit(&mut self, h: &mut Home, hit: Hit, g: Gesture) -> ResultAction {
        if self.screens {
            return match hit {
                Hit::Slider(i) if i < 1 + usize::from(h.hw.secondary_brightness.is_some()) => {
                    self.index = i;
                    match g {
                        Gesture::Set(p) => self.screen_step(h, p),
                        Gesture::Adjust(d) | Gesture::Page(d) => self.step(h, d),
                        _ => ResultAction::Changed,
                    }
                }
                Hit::Action(0) if !h.hw.write_settings => {
                    self.index = 0;
                    run(Action::Access)
                }
                Hit::Action(1)
                    if h.hw.secondary_brightness.is_some() && h.info.access != Access::Ready =>
                {
                    self.index = 1;
                    run(Action::ManageAccess)
                }
                _ => ResultAction::Ignored,
            };
        }
        match hit {
            Hit::Slider(i) if i < 2 => {
                self.index = i;
                match g {
                    Gesture::Set(p) => {
                        return run(if i == 0 {
                            Action::Volume(h.hw.volume_index(p))
                        } else {
                            Action::Brightness(
                                p.clamp(crate::device::Hardware::MIN_BRIGHTNESS, 100),
                            )
                        });
                    }
                    Gesture::Adjust(d) | Gesture::Page(d) => return self.step(h, d),
                    _ => return ResultAction::Changed,
                }
            }
            Hit::Action(i) if i < self.actions.len() + 2 => self.index = i,
            _ => return ResultAction::Ignored,
        }
        if g == Gesture::Preview {
            ResultAction::Changed
        } else {
            self.key(h, Key::Confirm)
        }
    }
}
