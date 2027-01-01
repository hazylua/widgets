#[cfg(windows)]
pub fn is_light() -> bool {
    const THEME: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(THEME)
        .and_then(|theme| theme.get_value::<u32, _>("SystemUsesLightTheme"))
        .is_ok_and(|value| value != 0)
}

#[cfg(target_os = "linux")]
pub fn is_light() -> bool {
    true
}

#[cfg(windows)]
pub fn has_tray() -> bool {
    true
}

// https://www.freedesktop.org/wiki/Specifications/StatusNotifierItem/StatusNotifierWatcher/
#[cfg(target_os = "linux")]
pub fn has_tray() -> bool {
    has_tray_host().unwrap_or_default()
}

#[cfg(target_os = "linux")]
fn has_tray_host() -> zbus::Result<bool> {
    let session = zbus::blocking::Connection::session()?;
    let watcher = "org.kde.StatusNotifierWatcher".try_into()?;
    Ok(zbus::blocking::fdo::DBusProxy::new(&session)?.name_has_owner(watcher)?)
}
