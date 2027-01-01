use crate::discovery::FoundHost;
use crate::far_friend::is_reachable_from_afar;
use crate::neighbourhood::{GAME_PORT, is_meeting_address};
use crate::net_game::{NetGame, is_due, random_seed};
use crate::notice_board::NoticeBoard;
use crate::packet::{Announcement, Greeting, Meeting, Received, decode, encode};
use crate::socket::PacketSocket;
use crate::team_word::TeamSecret;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::time::Duration;

const ADDRESS_BYTES: usize = 16;
const SEARCHING: u8 = b'S';
const HOSTING: u8 = b'H';
const LEAVING: u8 = b'L';
const SEARCH_INTERVAL: Duration = Duration::from_secs(60);
/// The public board takes 250 notices a day from one home.
const PATIENT_SEARCH_INTERVAL: Duration = Duration::from_secs(300);
const QUICK_SEARCHES: u32 = 10;
const JOIN_INTERVAL: Duration = Duration::from_secs(12);
const ANSWER_INTERVAL: Duration = Duration::from_secs(2);
/// Two searches can go unanswered before a host is forgotten.
const SEARCHES_MISSED: u32 = 2;
const ANSWER_PATIENCE: Duration = Duration::from_secs(10);
const HOSTS_LISTED_MAXIMUM: usize = 16;

/// Lets friends with the same team word find each other, in the same building and from any Wi-Fi.
pub struct MeetingPoint<B: NoticeBoard> {
    secret: TeamSecret,
    board: B,
    sender: u64,
    own_addresses: Vec<SocketAddr>,
    hosts: Vec<(u64, FoundHost)>,
    last_posted: Option<Duration>,
    searches_posted: u32,
    is_answer_owed: bool,
    posted_announcement: Option<Announcement>,
}

struct Notice {
    kind: u8,
    sender: u64,
    addresses: Vec<SocketAddr>,
    content: NoticeContent,
}

enum NoticeContent {
    OtherVersion,
    Meeting(Option<Announcement>),
}

impl<B: NoticeBoard> MeetingPoint<B> {
    pub fn on_board(
        secret: &TeamSecret,
        own_addresses: Vec<SocketAddr>,
        open_board: impl FnOnce(&str) -> B,
    ) -> Self {
        Self {
            board: open_board(&secret.topic),
            secret: secret.clone(),
            sender: random_seed(),
            own_addresses,
            hosts: Vec::new(),
            last_posted: None,
            searches_posted: 0,
            is_answer_owed: false,
            posted_announcement: None,
        }
    }

    pub fn is_reachable(&self) -> bool {
        self.board.is_reachable()
    }

    fn post(&mut self, kind: u8, announcement: Option<Announcement>) {
        let far_address = self
            .own_addresses
            .iter()
            .find_map(|address| match address.ip() {
                IpAddr::V6(ip) => Some(ip),
                IpAddr::V4(_) => None,
            })
            .unwrap_or(Ipv6Addr::UNSPECIFIED);
        let meeting = encode(&Greeting::Meeting(Meeting {
            sender: self.sender,
            addresses: self.own_addresses.clone(),
            announcement,
        }));
        // Older versions read the far address from this place and then see that the rest is not for them.
        let notice = [&[kind], far_address.octets().as_slice(), &meeting].concat();
        self.board.post(self.secret.seal(&notice));
    }

    fn read(&mut self) -> Option<Notice> {
        loop {
            let text = self.board.read()?;
            let notice = self.secret.open(&text);
            if let Some(notice) = notice.as_deref().and_then(read_notice)
                && notice.sender != self.sender
                && (notice.kind == LEAVING || !notice.addresses.is_empty())
            {
                return Some(notice);
            }
        }
    }

    /// Invites every friend who is looking for a game.
    pub fn host(&mut self, now: Duration, game: &mut NetGame<impl PacketSocket>) {
        while let Some(notice) = self.read() {
            if notice.kind == SEARCHING {
                game.invite(&notice.addresses);
                self.is_answer_owed = true;
            }
        }
        let announcement = game.announcement();
        let has_news = self.posted_announcement.as_ref() != Some(&announcement);
        if (has_news || self.is_answer_owed) && is_due(self.last_posted, now, ANSWER_INTERVAL) {
            self.last_posted = Some(now);
            self.is_answer_owed = false;
            self.posted_announcement = Some(announcement.clone());
            self.post(HOSTING, Some(announcement));
        }
    }

    fn search_interval(&self) -> Duration {
        if self.searches_posted < QUICK_SEARCHES {
            SEARCH_INTERVAL
        } else {
            PATIENT_SEARCH_INTERVAL
        }
    }

    pub fn search(&mut self, now: Duration) -> impl Iterator<Item = &FoundHost> {
        self.ask_for_games(now, self.search_interval());
        while let Some(notice) = self.read() {
            self.hosts
                .retain(|(sender, _)| notice.kind == SEARCHING || *sender != notice.sender);
            if notice.kind == HOSTING
                && self.hosts.len() < HOSTS_LISTED_MAXIMUM
                && let Some(found) = found_host(now, &notice)
            {
                self.hosts.push((notice.sender, found));
            }
        }
        let forgotten_after = self.search_interval() * SEARCHES_MISSED + ANSWER_PATIENCE;
        self.hosts
            .retain(|(_, host)| now.saturating_sub(host.last_heard) < forgotten_after);
        self.hosts.iter().map(|(_, host)| host)
    }

    /// The host only lets in whom it has heard of, and one notice can get lost.
    pub fn keep_asking_to_join(&mut self, now: Duration) {
        self.ask_for_games(now, JOIN_INTERVAL);
        while self.read().is_some() {}
    }

    fn ask_for_games(&mut self, now: Duration, interval: Duration) {
        if is_due(self.last_posted, now, interval) {
            self.last_posted = Some(now);
            self.searches_posted += 1;
            self.post(SEARCHING, None);
        }
    }
}

impl<B: NoticeBoard> Drop for MeetingPoint<B> {
    fn drop(&mut self) {
        if self.posted_announcement.is_some() {
            self.post(LEAVING, None);
        }
    }
}

fn read_notice(notice: &[u8]) -> Option<Notice> {
    let (kind, rest) = notice.split_first()?;
    let (far_address, rest) = rest.split_first_chunk::<ADDRESS_BYTES>()?;
    let far_address = Ipv6Addr::from(*far_address);
    match decode(rest) {
        Received::Greeting(Greeting::Meeting(mut meeting)) => {
            meeting.addresses.retain(is_meeting_address);
            Some(Notice {
                kind: *kind,
                sender: meeting.sender,
                addresses: meeting.addresses,
                content: NoticeContent::Meeting(meeting.announcement),
            })
        }
        received if is_reachable_from_afar(far_address) => {
            let is_older_notice =
                rest.is_empty() || matches!(received, Received::OtherVersion { .. });
            is_older_notice.then(|| Notice {
                kind: *kind,
                sender: far_address.to_bits() as u64,
                addresses: vec![SocketAddr::from((far_address, GAME_PORT))],
                content: NoticeContent::OtherVersion,
            })
        }
        _ => None,
    }
}

fn found_host(now: Duration, notice: &Notice) -> Option<FoundHost> {
    let address = *notice.addresses.first()?;
    match &notice.content {
        NoticeContent::OtherVersion => Some(FoundHost::of_other_version(address, now)),
        NoticeContent::Meeting(announcement) => {
            let mut found = FoundHost::announced(announcement.clone()?, address, now);
            found.route.addresses.clone_from(&notice.addresses);
            found.route.cookie = None;
            found.route.is_from_notice = true;
            Some(found)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAR: Ipv6Addr = Ipv6Addr::new(0x2402, 1, 0, 0, 0, 0, 0, 9);

    fn notice_of_an_older_version(kind: u8, rest: &[u8]) -> Vec<u8> {
        [&[kind], FAR.octets().as_slice(), rest].concat()
    }

    #[test]
    fn friends_with_an_older_version_are_noticed() {
        let mut old_packet = encode(&Greeting::Knock);
        old_packet.truncate(old_packet.len() - 4);
        old_packet[4] = 5;
        let checksum = old_packet.iter().fold(0x811C_9DC5u32, |checksum, byte| {
            (checksum ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
        });
        old_packet.extend(checksum.to_le_bytes());
        for (kind, rest) in [(SEARCHING, [].as_slice()), (HOSTING, &old_packet)] {
            let notice = read_notice(&notice_of_an_older_version(kind, rest)).unwrap();
            assert_eq!(notice.addresses, [SocketAddr::from((FAR, GAME_PORT))]);
            let found = found_host(Duration::ZERO, &notice).unwrap();
            assert!(!found.is_same_version);
        }
    }

    #[test]
    fn only_addresses_where_friends_can_be_are_taken_from_notices() {
        let odd_places = [
            ([127, 0, 0, 1], GAME_PORT),
            ([8, 8, 8, 8], GAME_PORT),
            ([192, 168, 1, 1], 53),
            ([255, 255, 255, 255], GAME_PORT),
        ];
        let friend = SocketAddr::from(([192, 168, 1, 9], GAME_PORT));
        let mut addresses: Vec<SocketAddr> = odd_places.map(SocketAddr::from).to_vec();
        addresses.push(friend);
        let meeting = encode(&Greeting::Meeting(Meeting {
            sender: 1,
            addresses,
            announcement: None,
        }));
        let notice = [&[SEARCHING], [0; 16].as_slice(), &meeting].concat();
        assert_eq!(read_notice(&notice).unwrap().addresses, [friend]);
        for length in 0..notice.len() {
            assert!(read_notice(&notice[..length]).is_none());
        }
    }
}
