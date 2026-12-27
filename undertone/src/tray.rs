use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use eframe::egui::Context;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::icon;
use crate::messages::message;
use crate::update::Version;

const SHOW: &str = "show";
const PLAY_OR_PAUSE: &str = "play-or-pause";
const UPDATE: &str = "update";
const QUIT: &str = "quit";
const UPDATE_PLACE: usize = 2;
const ICON_SIZE: u32 = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Show,
    PlayOrPause,
    Update,
    Quit,
}

pub struct Tray {
    _icon: TrayIcon,
    menu: Menu,
    play_or_pause: MenuItem,
    update: MenuItem,
    offered: Option<Version>,
    requests: Receiver<Request>,
    sender: Sender<Request>,
}

impl Tray {
    pub fn show() -> anyhow::Result<Self> {
        let play_or_pause = MenuItem::with_id(PLAY_OR_PAUSE, message!("tray.pause"), true, None);
        let menu = Menu::with_items(&[
            &MenuItem::with_id(SHOW, message!("tray.show"), true, None),
            &play_or_pause,
            &PredefinedMenuItem::separator(),
            &MenuItem::with_id(QUIT, message!("tray.quit"), true, None),
        ])?;
        let pixels = Icon::from_rgba(icon::draw(ICON_SIZE), ICON_SIZE, ICON_SIZE)?;
        let icon = TrayIconBuilder::new()
            .with_tooltip(message!("window.title"))
            .with_icon(pixels)
            .with_menu(Box::new(menu.clone()))
            .with_menu_on_left_click(false)
            .build()?;
        let update = MenuItem::with_id(UPDATE, "", true, None);
        let (sender, requests) = mpsc::channel();
        Ok(Self { _icon: icon, menu, play_or_pause, update, offered: None, requests, sender })
    }

    #[cfg(windows)]
    pub fn is_visible(&self) -> bool {
        true
    }

    #[cfg(target_os = "linux")]
    pub fn is_visible(&self) -> bool {
        has_tray_host().unwrap_or_default()
    }

    pub fn wake(&self, ctx: &Context) {
        let (sender, window) = (self.sender.clone(), ctx.clone());
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            let request = match event.id().0.as_str() {
                SHOW => Request::Show,
                PLAY_OR_PAUSE => Request::PlayOrPause,
                UPDATE => Request::Update,
                QUIT => Request::Quit,
                _ => return,
            };
            let _window_closed = sender.send(request);
            window.request_repaint();
        })));
        let (sender, window) = (self.sender.clone(), ctx.clone());
        TrayIconEvent::set_event_handler(Some(move |event| {
            let is_click = matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            );
            if is_click {
                let _window_closed = sender.send(Request::Show);
                window.request_repaint();
            }
        }));
    }

    pub fn requests(&self) -> impl Iterator<Item = Request> {
        self.requests.try_iter()
    }

    pub fn offer_update(&mut self, version: Option<Version>) {
        if version == self.offered {
            return;
        }
        let changed = match (self.offered, version) {
            (Some(_), None) => self.menu.remove(&self.update),
            (None, Some(_)) => self.menu.insert(&self.update, UPDATE_PLACE),
            _ => Ok(()),
        };
        if let Err(error) = changed {
            eprintln!("can't change the tray menu: {error}");
        }
        if let Some(version) = version {
            self.update.set_text(message!("update.to", version = version));
        }
        self.offered = version;
    }

    pub fn set_playing(&self, is_playing: bool) {
        let label = if is_playing { message!("tray.pause") } else { message!("tray.play") };
        self.play_or_pause.set_text(label);
    }
}

// https://www.freedesktop.org/wiki/Specifications/StatusNotifierItem/StatusNotifierWatcher/
#[cfg(target_os = "linux")]
fn has_tray_host() -> zbus::Result<bool> {
    let session = zbus::blocking::Connection::session()?;
    let watcher = "org.kde.StatusNotifierWatcher".try_into()?;
    Ok(zbus::blocking::fdo::DBusProxy::new(&session)?.name_has_owner(watcher)?)
}
