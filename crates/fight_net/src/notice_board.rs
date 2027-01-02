use serde_json::Value;
use std::io::{BufRead, BufReader, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, SyncSender, TrySendError, channel, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use ureq::tls::TlsConfig;

const SERVICE: &str = "https://ntfy.sh";
const ANSWERED_WITHIN: Duration = Duration::from_secs(10);
/// A connection that died silently is replaced after this long.
const LISTENED_AT_ONCE: Duration = Duration::from_secs(600);
const PAUSE_AFTER_TROUBLE: Duration = Duration::from_secs(3);
const NOTICE_BYTES_MAXIMUM: usize = 4096;
/// A notice and what the service writes around it.
const LINE_BYTES_MAXIMUM: u64 = 16_384;
const UNREAD_NOTICES_MAXIMUM: usize = 256;

/// A place on the internet where everybody who knows its name can leave and read short notices.
pub trait NoticeBoard {
    fn post(&mut self, notice: String);
    fn read(&mut self) -> Option<String>;
    fn is_reachable(&self) -> bool;
}

pub struct InternetBoard {
    outbox: Sender<String>,
    /// Only ever read by its owner; the lock lets the whole board be shared between threads.
    inbox: Mutex<Receiver<String>>,
    is_reachable: Arc<AtomicBool>,
    is_left: Arc<AtomicBool>,
}

impl InternetBoard {
    pub fn open(topic: &str) -> Self {
        Self::open_at(SERVICE, topic)
    }

    pub fn open_at(service: &str, topic: &str) -> Self {
        let (outbox, to_post) = channel();
        let (heard, inbox) = sync_channel(UNREAD_NOTICES_MAXIMUM);
        let is_reachable = Arc::new(AtomicBool::new(false));
        let is_left = Arc::new(AtomicBool::new(false));
        let address = format!("{service}/{topic}");
        thread::spawn({
            let address = address.clone();
            move || post_notices(&address, &to_post)
        });
        thread::spawn({
            let (is_reachable, is_left) = (is_reachable.clone(), is_left.clone());
            move || {
                while !is_left.load(Ordering::Relaxed) {
                    let has_listened = listen(&address, &heard, &is_reachable, &is_left);
                    is_reachable.store(false, Ordering::Relaxed);
                    if has_listened.is_none() {
                        thread::sleep(PAUSE_AFTER_TROUBLE);
                    }
                }
            }
        });
        Self {
            outbox,
            inbox: Mutex::new(inbox),
            is_reachable,
            is_left,
        }
    }
}

impl NoticeBoard for InternetBoard {
    fn post(&mut self, notice: String) {
        let _ = self.outbox.send(notice);
    }

    fn read(&mut self) -> Option<String> {
        self.inbox.get_mut().ok()?.try_recv().ok()
    }

    fn is_reachable(&self) -> bool {
        self.is_reachable.load(Ordering::Relaxed)
    }
}

impl Drop for InternetBoard {
    fn drop(&mut self) {
        self.is_left.store(true, Ordering::Relaxed);
    }
}

// The suggested library needs a large C build on every system, and the notices are encrypted already.
#[expect(deprecated)]
pub(crate) fn agent() -> ureq::Agent {
    let encryption = TlsConfig::builder()
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .build();
    ureq::Agent::config_builder()
        .tls_config(encryption)
        .timeout_connect(Some(ANSWERED_WITHIN))
        .timeout_recv_response(Some(ANSWERED_WITHIN))
        .timeout_recv_body(Some(LISTENED_AT_ONCE))
        .build()
        .into()
}

fn post_notices(address: &str, to_post: &Receiver<String>) {
    let agent = agent();
    for notice in to_post {
        // Notices are repeated, so a lost one does no harm. The service does not keep them.
        let _ = agent.post(address).header("Cache", "no").send(notice);
    }
}

fn listen(
    address: &str,
    heard: &SyncSender<String>,
    is_reachable: &AtomicBool,
    is_left: &AtomicBool,
) -> Option<()> {
    let response = agent().get(format!("{address}/json")).call().ok()?;
    let mut stream = BufReader::new(response.into_body().into_reader());
    let mut line = Vec::new();
    while !is_left.load(Ordering::Relaxed) {
        line.clear();
        let mut bounded = stream.by_ref().take(LINE_BYTES_MAXIMUM);
        if bounded.read_until(b'\n', &mut line).ok()? == 0 {
            break;
        }
        let event: Value = serde_json::from_slice(&line).ok()?;
        is_reachable.store(true, Ordering::Relaxed);
        if let Some(notice) = event["message"]
            .as_str()
            .filter(|notice| notice.len() <= NOTICE_BYTES_MAXIMUM)
            && let Err(TrySendError::Disconnected(_)) = heard.try_send(notice.to_owned())
        {
            break;
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net_game::random_seed;
    use std::time::Instant;

    #[test]
    #[ignore = "needs the internet"]
    fn a_notice_reaches_everybody_on_the_public_board() {
        let topic = format!("rise-of-fighters-test-{:016x}", random_seed());
        let mut boards = [InternetBoard::open(&topic), InternetBoard::open(&topic)];
        let started = Instant::now();
        let wait = |is_done: &mut dyn FnMut() -> bool| {
            while !is_done() {
                assert!(started.elapsed() < Duration::from_secs(25), "no answer");
                thread::sleep(Duration::from_millis(20));
            }
            started.elapsed()
        };
        let connected = wait(&mut || boards.iter().all(NoticeBoard::is_reachable));
        boards[0].post("first".into());
        let arrived = wait(&mut || boards[1].read().as_deref() == Some("first"));
        println!("connected after {connected:?}, read after {arrived:?}");
    }
}
