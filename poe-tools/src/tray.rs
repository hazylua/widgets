use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use eframe::egui::Context;
use eframe::icon_data::from_png_bytes;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use widget_shell::taskbar;

use crate::messages::message;

const SHOW: &str = "show";
const QUIT: &str = "quit";
const ON_LIGHT: &[u8] = include_bytes!("../icons/tray-on-light.png");
const ON_DARK: &[u8] = include_bytes!("../icons/tray-on-dark.png");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Show,
    Quit,
}

pub struct Tray {
    icon: TrayIcon,
    is_on_light: bool,
    requests: Receiver<Request>,
    sender: Sender<Request>,
}

impl Tray {
    pub fn show() -> anyhow::Result<Self> {
        let menu = Menu::with_items(&[
            &MenuItem::with_id(SHOW, message!("tray.show"), true, None),
            &PredefinedMenuItem::separator(),
            &MenuItem::with_id(QUIT, message!("tray.quit"), true, None),
        ])?;
        let is_on_light = taskbar::is_light();
        let icon = TrayIconBuilder::new()
            .with_tooltip(message!("window.title"))
            .with_icon(draw(is_on_light)?)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()?;
        let (sender, requests) = mpsc::channel();
        Ok(Self { icon, is_on_light, requests, sender })
    }

    pub fn match_taskbar(&mut self) {
        let is_light = taskbar::is_light();
        if is_light == self.is_on_light {
            return;
        }
        self.is_on_light = is_light;
        let changed = draw(is_light).and_then(|icon| Ok(self.icon.set_icon(Some(icon))?));
        if let Err(error) = changed {
            eprintln!("can't change the tray icon: {error}");
        }
    }

    pub fn wake(&self, ctx: &Context) {
        let (sender, window) = (self.sender.clone(), ctx.clone());
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            let request = match event.id().0.as_str() {
                SHOW => Request::Show,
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
}

fn draw(is_on_light: bool) -> anyhow::Result<Icon> {
    let icon = from_png_bytes(if is_on_light { ON_LIGHT } else { ON_DARK })?;
    Ok(Icon::from_rgba(icon.rgba, icon.width, icon.height)?)
}
