mod package;
mod release;
mod replace;

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use anyhow::{Context as _, ensure};
use sha2::{Digest as _, Sha256};
use ureq::Agent;

use crate::messages::message;
use package::{Package, Restart};
pub use release::{Release, Version};

const RELEASES: &str = "https://api.github.com/repos/hazylua/widgets/releases?per_page=100";
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
const ANSWER_PATIENCE: Duration = Duration::from_secs(30);
const DOWNLOAD_PATIENCE: Duration = Duration::from_secs(30 * 60);
const LONGEST_ANSWER: u64 = 8 << 20;
const LONGEST_PACKAGE: u64 = 256 << 20;
const CHUNK: usize = 64 * 1024;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Unknown,
    Checking,
    Newest,
    NotChecked(String),
    Available(Release),
    Downloading(Release, f32),
    Installing(Release),
    NotUpdated(Release, String),
}

impl State {
    pub fn offered(&self) -> Option<&Release> {
        match self {
            State::Available(release) | State::NotUpdated(release, _) => Some(release),
            _ => None,
        }
    }
}

enum Command {
    Check,
    CheckQuietly,
    Update { release: Release, is_playing: bool },
}

pub struct Updates {
    commands: Sender<Command>,
    shared: Arc<Shared>,
}

struct Shared {
    state: Mutex<State>,
    is_automatic: AtomicBool,
    repaint: Box<dyn Fn() + Send + Sync>,
}

struct Updater {
    shared: Arc<Shared>,
    agent: Agent,
    package: Package,
    releases: String,
    current: Version,
}

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub fn is_newer_than(earlier: &str) -> bool {
    Version::parse(current_version()) > Version::parse(earlier)
}

pub fn log(folder: &Path) -> PathBuf {
    folder.join("update.log")
}

impl Updates {
    pub fn start(
        folder: &Path,
        is_automatic: bool,
        repaint: impl Fn() + Send + Sync + 'static,
    ) -> anyhow::Result<Self> {
        let shared = Arc::new(Shared::new(is_automatic, repaint));
        let updater = Updater {
            shared: Arc::clone(&shared),
            agent: agent(),
            package: Package::for_this_program(folder)?,
            releases: RELEASES.to_owned(),
            current: Version::parse(current_version()).context(current_version())?,
        };
        let (commands, received) = mpsc::channel();
        thread::Builder::new().name("updates".to_owned()).spawn(move || updater.run(&received))?;
        Ok(Self { commands, shared })
    }

    pub fn state(&self) -> State {
        self.shared.state().clone()
    }

    pub fn set_automatic(&self, is_automatic: bool) {
        let was_automatic = self.shared.is_automatic.swap(is_automatic, Ordering::Relaxed);
        if is_automatic && !was_automatic {
            self.send(Command::CheckQuietly);
        }
    }

    pub fn check(&self) {
        self.shared.set(State::Checking);
        self.send(Command::Check);
    }

    pub fn update(&self, is_playing: bool) {
        let Some(release) = self.state().offered().cloned() else { return };
        self.shared.set(State::Downloading(release.clone(), 0.0));
        self.send(Command::Update { release, is_playing });
    }

    fn send(&self, command: Command) {
        if self.commands.send(command).is_err() {
            eprintln!("the updates thread has ended");
        }
    }
}

impl Shared {
    fn new(is_automatic: bool, repaint: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            state: Mutex::default(),
            is_automatic: AtomicBool::new(is_automatic),
            repaint: Box::new(repaint),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, state: State) {
        *self.state() = state;
        (self.repaint)();
    }
}

impl Updater {
    fn run(&self, commands: &Receiver<Command>) {
        self.package.delete_downloads();
        self.check_if_wanted();
        loop {
            match commands.recv_timeout(DAY) {
                Ok(Command::Check) => {
                    let state =
                        self.check().unwrap_or_else(|error| State::NotChecked(error.to_string()));
                    self.shared.set(state);
                }
                Ok(Command::CheckQuietly) | Err(RecvTimeoutError::Timeout) => {
                    self.check_if_wanted();
                }
                Ok(Command::Update { release, is_playing }) => {
                    if let Err(error) = self.update(&release, is_playing) {
                        self.shared.set(State::NotUpdated(release, error.to_string()));
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn check_if_wanted(&self) {
        if !self.shared.is_automatic.load(Ordering::Relaxed) {
            return;
        }
        match self.check() {
            Ok(state) => self.shared.set(state),
            Err(error) => eprintln!("can't check for updates: {error}"),
        }
    }

    fn check(&self) -> anyhow::Result<State> {
        let mut answer = self.agent.get(&self.releases).call()?;
        let answer = answer.body_mut().with_config().limit(LONGEST_ANSWER).read_to_vec()?;
        let newest = release::newest(&answer).context(message!("update.unknownAnswer"))?;
        Ok(match newest {
            Some(release) if release.version > self.current => State::Available(release),
            _ => State::Newest,
        })
    }

    fn update(&self, release: &Release, is_playing: bool) -> anyhow::Result<()> {
        let file = self.download(release)?;
        self.shared.set(State::Installing(release.clone()));
        self.package.install(&file, release, Restart { is_playing })
    }

    fn download(&self, release: &Release) -> anyhow::Result<PathBuf> {
        let mut answer = self.agent.get(&release.url).call()?;
        let length = answer.body().content_length().unwrap_or(LONGEST_PACKAGE);
        let mut body = answer.body_mut().with_config().limit(LONGEST_PACKAGE).reader();
        let mut package = Vec::new();
        let mut chunk = vec![0; CHUNK];
        loop {
            let read = body.read(&mut chunk)?;
            if read == 0 {
                break;
            }
            package.extend_from_slice(&chunk[..read]);
            let done = package.len() as f32 / length.max(1) as f32;
            self.shared.set(State::Downloading(release.clone(), done));
        }
        ensure!(Sha256::digest(&package)[..] == release.sha256, message!("update.damaged"));
        self.package.save(&release.package_name(), &package)
    }
}

fn agent() -> Agent {
    use ureq::tls::{RootCerts, TlsConfig};

    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let tls = TlsConfig::builder()
        .root_certs(RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(provider)
        .build();
    Agent::config_builder()
        .tls_config(tls)
        .user_agent(concat!("brown-noise-widget/", env!("CARGO_PKG_VERSION")))
        .timeout_resolve(Some(ANSWER_PATIENCE))
        .timeout_connect(Some(ANSWER_PATIENCE))
        .timeout_recv_response(Some(ANSWER_PATIENCE))
        .timeout_recv_body(Some(DOWNLOAD_PATIENCE))
        .build()
        .into()
}

#[cfg(test)]
mod tests;
