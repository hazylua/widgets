use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use eframe::egui::Context;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::icon;
use crate::messages::message;

const SHOW: &str = "show";
const PLAY_OR_PAUSE: &str = "play-or-pause";
const QUIT: &str = "quit";
const ICON_SIZE: u32 = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Show,
    PlayOrPause,
    Quit,
}

pub struct Tray {
    _icon: TrayIcon,
    play_or_pause: MenuItem,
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
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()?;
        let (sender, requests) = mpsc::channel();
        Ok(Self { _icon: icon, play_or_pause, requests, sender })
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
