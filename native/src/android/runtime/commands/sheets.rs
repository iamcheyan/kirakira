use crate::android::{runtime::Runtime, *};
use crate::{
    launcher::{
        home::Route,
        panels::{
            self, Submission,
            quick::{Action, TileAction},
        },
    },
    players::intent::Intent,
};
use std::sync::atomic::{AtomicU64, Ordering};
static BRIGHTNESS_REVISION: AtomicU64 = AtomicU64::new(0);
impl Runtime {
    pub(super) fn submit(&mut self, env: &mut Env) -> Result<()> {
        match self.forms.sheets.submit(&mut self.h) {
            Submission::Invalid => self.redraw(env),
            Submission::Login(login) => self.verify_login(env, login),
            Submission::Folder(result) => {
                self.pages.close();
                self.handle(env, result)
            }
            Submission::Path(path) => {
                self.check_folder(env, panels::Document::Screenshots, path, true)
            }
        }
    }
    pub fn request_write(&self, env: &mut Env) -> Result<()> {
        if !self.external(
            env,
            &Intent::uri(
                "android.settings.action.MANAGE_WRITE_SETTINGS",
                format!("package:{}", self.h.application),
            ),
            None,
        )? {
            self.message(
                env,
                "Allow KiraKira to change system settings for brightness control.",
            )?;
        }
        Ok(())
    }
    fn open_screen_brightness(&mut self, env: &mut Env) -> Result<()> {
        let display = self.rig.displays[1]
            .as_ref()
            .map(|d| d.id)
            .filter(|id| *id > 0);
        if display.is_none() {
            self.h.hw.secondary_brightness = None;
            return Ok(());
        }
        self.h.hw.secondary_brightness.get_or_insert(50);
        let (Some(display), Some(backend)) =
            (display, self.session.games.management.connection.clone())
        else {
            return Ok(());
        };
        let revision = BRIGHTNESS_REVISION.load(Ordering::Relaxed);
        let (id, main) = (self.host.id, self.host.main.clone());
        self.host.worker.post(env, move |env| {
            let level = backend.read_brightness(env, display);
            main.post(env, move |env| {
                Runtime::with(env, id, (), |env, rt| {
                    if let Some(level) = level
                        && BRIGHTNESS_REVISION.load(Ordering::Relaxed) == revision
                        && rt.rig.displays[1].as_ref().is_some_and(|d| d.id == display)
                    {
                        rt.h.hw.secondary_brightness = Some(level);
                        rt.changed(env)?;
                    }
                    Ok(())
                })
            })
        })
    }
    fn secondary_screen_brightness(&mut self, env: &mut Env, percent: i32) -> Result<()> {
        static WRITES: jobs::Serial = jobs::Serial::new();
        let Some(_) = self.h.hw.secondary_brightness else {
            return self.message(env, "Independent brightness is unavailable.");
        };
        let Some(backend) = self.session.games.management.connection.clone() else {
            self.message(env, "Connect Game management to adjust the second screen.")?;
            return self.check_management(env);
        };
        let Some(display) = self.rig.displays[1]
            .as_ref()
            .map(|d| d.id)
            .filter(|id| *id > 0)
        else {
            return self.message(env, "Second display is unavailable.");
        };
        let revision = BRIGHTNESS_REVISION.fetch_add(1, Ordering::Relaxed) + 1;
        self.h.hw.secondary_brightness = Some(percent);
        let (id, main) = (self.host.id, self.host.main.clone());
        self.host.main.delay(env, 140, move |env| {
            if BRIGHTNESS_REVISION.load(Ordering::Relaxed) != revision {
                return Ok(());
            }
            WRITES.post(env, move |env| {
                if BRIGHTNESS_REVISION.load(Ordering::Relaxed) != revision {
                    return Ok(());
                }
                let success = backend.secondary_brightness(env, display, percent);
                main.post(env, move |env| {
                    Runtime::with(env, id, (), |env, rt| {
                        if BRIGHTNESS_REVISION.load(Ordering::Relaxed) != revision {
                            return Ok(());
                        }
                        if !success {
                            rt.message(env, "Could not change second screen brightness. Check Game management access.")?;
                            rt.open_screen_brightness(env)?;
                        }
                        rt.changed(env)
                    })
                })
            })
        })
    }
    pub fn quick_action(&mut self, env: &mut Env, a: Action) -> Result<()> {
        use Action::*;
        use TileAction::*;
        match a {
            Screens => {
                self.open_screen_brightness(env)?;
                let sheet = panels::quick::sheet(&self.h, panels::quick::Source::Screens);
                self.forms.sheets.push(&mut self.h, sheet);
            }
            Access => self.request_write(env)?,
            ManageAccess => self.setup_management(env)?,
            ScreenBrightness { secondary, percent } => {
                if !secondary && !self.h.hw.write_settings {
                    return self.request_write(env);
                }
                let percent = percent.clamp(crate::device::Hardware::MIN_BRIGHTNESS, 100);
                if secondary {
                    self.secondary_screen_brightness(env, percent)?;
                } else {
                    let success = maybe(env, |e| {
                        hardware::brightness(e, &self.host.activity, percent)
                    })
                    .unwrap_or(false);
                    if success {
                        if self.rig.brightness_override.is_some() {
                            self.window_level(env, None)?;
                        }
                        self.h.hw.brightness = percent;
                    } else {
                        self.message(
                            env,
                            "This screen's brightness setting could not be changed.",
                        )?;
                    }
                }
            }
            Volume(_) | Mute => {
                let level = if let Volume(v) = a {
                    hardware::Volume::Set(v)
                } else {
                    hardware::Volume::ToggleMute
                };
                if maybe(env, |env| hardware::volume(env, &self.host.activity, level)).is_some() {
                    hardware::audio(env, &self.host.activity, &mut self.h.hw)?;
                } else {
                    self.message(env, "Can't adjust media volume on this device.")?;
                }
            }
            Brightness(n) if self.host.role == 1 => self.slide_light(env, n)?,
            Brightness(n) => {
                if maybe(env, |env| hardware::brightness(env, &self.host.activity, n))
                    .unwrap_or(false)
                {
                    if self.rig.brightness_override.is_some() {
                        self.window_level(env, None)?;
                    }
                    self.h.hw.write_settings = true;
                } else {
                    self.window_level(env, Some(n))?;
                }
                self.h.hw.brightness = n;
            }
            Link if self.host.role == 1 => self.link_light(env)?,
            Link => {
                if !self.h.hw.write_settings {
                    if self.h.dual {
                        self.h.prefs.set("linkBrightness", true);
                    }
                    self.request_write(env)?;
                } else if self.h.dual {
                    self.h
                        .prefs
                        .set("linkBrightness", !self.h.linked_brightness());
                } else {
                    self.open_first(env, &["android.settings.DISPLAY_SETTINGS"])?;
                }
            }
            Tile(Wifi) => self.open_first(
                env,
                &[
                    "android.settings.panel.action.INTERNET_CONNECTIVITY",
                    "android.settings.WIFI_SETTINGS",
                    "android.settings.SETTINGS",
                ],
            )?,
            Tile(Bluetooth) => self.open_first(
                env,
                &[
                    "android.settings.BLUETOOTH_SETTINGS",
                    "android.settings.WIRELESS_SETTINGS",
                    "android.settings.SETTINGS",
                ],
            )?,
            Tile(Swap) => {
                self.forms.sheets.pop();
                return self.route(env, Some(Route::Swap));
            }
            Tile(Switch) => {
                self.forms.sheets.pop();
                self.h
                    .prefs
                    .set("singleScreen", !self.h.prefs.flag("singleScreen", false));
                self.attach(env)?;
            }
            Tile(Blank) => {
                if let Some(c) = &mut self.session.companion {
                    self.forms.sheets.pop();
                    c.blank = true;
                }
            }
            Tile(Screenshot) => return self.system_key(env, management::Quick::Screenshot),
            Tile(Sleep) => return self.system_key(env, management::Quick::Sleep),
        }
        self.changed(env)
    }
}
