use std::fmt::Write as _;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::{env, fs};

use super::*;

const PACKAGE: &[u8] = b"not really a program";

fn serve(answers: impl FnOnce(&str) -> Vec<(u16, Vec<u8>)>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let answers = answers(&address);
    thread::spawn(move || {
        for (status, body) in answers {
            let (mut stream, _) = listener.accept().unwrap();
            let _request = stream.read(&mut [0; 2048]).unwrap();
            let length = body.len();
            let head = format!("HTTP/1.1 {status} x\r\nContent-Length: {length}\r\n");
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(b"Connection: close\r\n\r\n").unwrap();
            stream.write_all(&body).unwrap();
        }
    });
    address
}

fn release(address: &str, version: &str) -> Vec<u8> {
    let mut digest = String::new();
    for byte in Sha256::digest(PACKAGE) {
        write!(digest, "{byte:02x}").unwrap();
    }
    let name = release::package_name(Version::parse(version).unwrap());
    format!(
        r#"[{{"tag_name": "brown-noise-v{version}", "draft": false, "prerelease": false,
        "assets": [{{"name": "{name}", "digest": "sha256:{digest}",
        "browser_download_url": "{address}/{name}"}}]}}]"#
    )
    .into_bytes()
}

fn updater(name: &str, answers: impl FnOnce(&str) -> Vec<(u16, Vec<u8>)>) -> (Updater, PathBuf) {
    let folder = env::temp_dir().join(format!("brown-noise-{name}-{}", std::process::id()));
    let updater = Updater {
        shared: Arc::new(Shared::new(true, || {})),
        agent: agent(),
        package: Package::new(&folder.join("program"), &folder),
        releases: serve(answers),
        current: Version::parse("0.3.0").unwrap(),
    };
    (updater, folder)
}

fn available(updater: &Updater) -> Release {
    updater.check().unwrap().offered().unwrap().clone()
}

#[test]
fn only_a_newer_release_is_an_update() {
    let (updater, _) = updater("newer", |address| {
        ["0.2.9", "0.3.0", "0.3.1"].map(|version| (200, release(address, version))).into()
    });
    assert_eq!(updater.check().unwrap(), State::Newest);
    assert_eq!(updater.check().unwrap(), State::Newest);
    assert_eq!(available(&updater).version.to_string(), "0.3.1");
}

#[test]
fn a_failed_check_in_the_background_shows_nothing() {
    let (updater, _) = updater("quiet", |_| vec![(403, Vec::new()), (200, b"<html>".to_vec())]);
    updater.check_if_wanted();
    updater.check_if_wanted();
    assert_eq!(*updater.shared.state(), State::Unknown);
}

#[test]
fn downloads_the_package_and_deletes_it_later() {
    let (updater, folder) = updater("download", |address| {
        vec![(200, release(address, "0.4.0")), (200, PACKAGE.to_vec())]
    });
    let file = updater.download(&available(&updater)).unwrap();
    assert_eq!(fs::read(&file).unwrap(), PACKAGE);
    updater.package.delete_downloads();
    assert!(!file.exists() && folder.exists());
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_changed_package_is_never_saved_and_can_be_tried_again() {
    let (updater, folder) = updater("damaged", |address| {
        vec![(200, release(address, "0.4.0")), (200, b"something else".to_vec())]
    });
    let release = available(&updater);
    updater.shared.is_automatic.store(false, Ordering::Relaxed);
    let (commands, received) = mpsc::channel();
    commands.send(Command::Update { release: release.clone(), is_playing: true }).unwrap();
    drop(commands);
    updater.run(&received);
    let state = updater.shared.state().clone();
    assert_eq!(state, State::NotUpdated(release, message!("update.damaged").to_owned()));
    assert!(state.offered().is_some() && !folder.exists());
}
