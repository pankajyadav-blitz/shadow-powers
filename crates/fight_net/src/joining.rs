use crate::handshake::GuestHandshake;
use crate::net_game::{JoinFailure, is_due};
use crate::packet::{
    Announcement, Cookie, Greeting, Hello, Introduction, LobbyMessage, Message, Refusal, Reply,
    SealedPacket, decode_message, encode, encode_message,
};
use crate::secret_channel::SecretChannel;
use crate::team_word::JoinKey;
use crate::version::GameVersion;
use std::net::SocketAddr;
use std::time::Duration;

const ASK_INTERVAL: Duration = Duration::from_millis(50);
const GIVEN_UP_AFTER: Duration = Duration::from_secs(6);
/// The friend elsewhere has to hear of us first, and notices can get lost.
const FAR_GIVEN_UP_AFTER: Duration = Duration::from_secs(90);
const STARTED_AGAIN_AFTER: Duration = Duration::from_secs(3);

/// How to get to an open game.
#[derive(Clone, Debug, PartialEq)]
pub struct HostRoute {
    /// Only one of them has to work.
    pub(crate) addresses: Vec<SocketAddr>,
    /// Zero when only the address is known.
    pub(crate) host_key: u64,
    pub(crate) needs_word: bool,
    /// From the first address.
    pub(crate) cookie: Option<Cookie>,
    pub(crate) is_from_notice: bool,
}

impl From<SocketAddr> for HostRoute {
    fn from(address: SocketAddr) -> Self {
        Self {
            addresses: vec![address],
            host_key: 0,
            needs_word: false,
            cookie: None,
            is_from_notice: false,
        }
    }
}

struct Doorstep {
    host: SocketAddr,
    host_key: u64,
    needs_word: bool,
    cookie: Cookie,
    since: Option<Duration>,
    step: Step,
}

enum Step {
    Asking(Box<GuestHandshake>),
    Finishing {
        finish: Vec<u8>,
        channel: Box<SecretChannel>,
    },
}

/// The guest's side of getting into a room: knock, shake hands, and wait for the welcome.
pub struct Joining {
    route: HostRoute,
    join_key: Option<JoinKey>,
    introduction: Introduction,
    attempt: u64,
    began: Option<Duration>,
    last_asked: Option<Duration>,
    doorstep: Option<Doorstep>,
    /// The host may have given us the last seat without us hearing the welcome.
    may_have_seat: bool,
}

pub struct Joined {
    pub host: SocketAddr,
    pub channel: SecretChannel,
    pub needs_word: bool,
}

impl Joining {
    pub fn new(
        route: HostRoute,
        join_key: Option<JoinKey>,
        introduction: Introduction,
        attempt: u64,
    ) -> Self {
        let mut joining = Self {
            join_key,
            introduction,
            attempt,
            began: None,
            last_asked: None,
            doorstep: None,
            may_have_seat: false,
            route,
        };
        if let (Some(cookie), Some(host)) = (joining.route.cookie, joining.route.addresses.first())
        {
            let (host, host_key, needs_word) =
                (*host, joining.route.host_key, joining.route.needs_word);
            joining.step_up(host, host_key, needs_word, cookie);
        }
        joining
    }

    pub fn is_from_afar(&self) -> bool {
        self.route.is_from_notice || self.route.addresses.iter().all(SocketAddr::is_ipv6)
    }

    fn step_up(&mut self, host: SocketAddr, host_key: u64, needs_word: bool, cookie: Cookie) {
        let join_key = self.join_key.as_ref().filter(|_| needs_word);
        if needs_word && join_key.is_none() {
            return;
        }
        self.doorstep = GuestHandshake::begin(host_key, join_key).map(|handshake| Doorstep {
            host,
            host_key,
            needs_word,
            cookie,
            since: None,
            step: Step::Asking(Box::new(handshake)),
        });
    }

    /// What to send now, or why there is no point in going on.
    pub fn keep_asking(
        &mut self,
        now: Duration,
    ) -> Result<Vec<(SocketAddr, Vec<u8>)>, JoinFailure> {
        let began = *self.began.get_or_insert(now);
        let patience = if self.is_from_afar() {
            FAR_GIVEN_UP_AFTER
        } else {
            GIVEN_UP_AFTER
        };
        if now.saturating_sub(began) >= patience {
            return Err(JoinFailure::HostNotFound);
        }
        if !is_due(self.last_asked, now, ASK_INTERVAL) {
            return Ok(Vec::new());
        }
        self.last_asked = Some(now);
        self.doorstep.take_if(|doorstep| {
            now.saturating_sub(*doorstep.since.get_or_insert(now)) >= STARTED_AGAIN_AFTER
        });
        let Some(doorstep) = &self.doorstep else {
            let knock = encode(&Greeting::Knock);
            let addresses = self.route.addresses.iter();
            return Ok(addresses.map(|address| (*address, knock.clone())).collect());
        };
        let greeting = match &doorstep.step {
            Step::Asking(handshake) => Greeting::Hello(Hello {
                attempt: self.attempt,
                cookie: doorstep.cookie,
                opening: handshake.opening,
            }),
            Step::Finishing { finish, channel } => Greeting::Finish {
                connection: channel.connection(),
                sealed: finish.clone(),
            },
        };
        Ok(vec![(doorstep.host, encode(&greeting))])
    }

    pub fn hear_other_version(&self, from: SocketAddr, theirs: GameVersion) -> Option<JoinFailure> {
        let is_host = self.doorstep.is_none()
            && self.route.addresses.contains(&from)
            && !self.route.is_from_notice;
        is_host.then(|| JoinFailure::OtherVersion {
            ours: GameVersion::current(),
            theirs,
        })
    }

    pub fn hear(&mut self, from: SocketAddr, greeting: Greeting) -> Option<JoinFailure> {
        let is_at_doorstep = self.doorstep.as_ref().map(|doorstep| doorstep.host == from);
        match (greeting, is_at_doorstep) {
            (Greeting::Announcement(announcement), None) => {
                return self.hear_announcement(from, &announcement);
            }
            (Greeting::Announcement(announcement), Some(true)) => {
                if let Some(doorstep) = &mut self.doorstep
                    && doorstep.host_key == announcement.host_key
                {
                    doorstep.cookie = announcement.cookie;
                }
            }
            (Greeting::Reply(reply), Some(true)) if reply.attempt == self.attempt => {
                self.hear_reply(&reply);
            }
            (Greeting::Refused { attempt, reason }, Some(true)) if attempt == self.attempt => {
                return Some(match reason {
                    Refusal::IsFull => JoinFailure::HostIsFull,
                    Refusal::WrongTeamWord => JoinFailure::WrongTeamWord,
                });
            }
            _ => {}
        }
        None
    }

    fn hear_announcement(
        &mut self,
        from: SocketAddr,
        announcement: &Announcement,
    ) -> Option<JoinFailure> {
        let is_wanted = self.route.addresses.contains(&from)
            && (self.route.host_key == 0 || self.route.host_key == announcement.host_key);
        // Nobody may talk a guest out of the team word once the list has shown that it is needed.
        if !is_wanted || (self.route.needs_word && !announcement.needs_word) {
            return None;
        }
        if announcement.needs_word && self.join_key.is_none() {
            return Some(JoinFailure::TeamWordNeeded);
        }
        if !announcement.is_open && !self.may_have_seat {
            return Some(JoinFailure::HostIsFull);
        }
        self.step_up(
            from,
            announcement.host_key,
            announcement.needs_word,
            announcement.cookie,
        );
        self.last_asked = None;
        None
    }

    fn hear_reply(&mut self, reply: &Reply) {
        let Some(mut doorstep) = self.doorstep.take() else {
            return;
        };
        let Step::Asking(mut handshake) = doorstep.step else {
            self.doorstep = Some(doorstep);
            return;
        };
        if !handshake.is_answered_by(&reply.sealed) {
            doorstep.step = Step::Asking(handshake);
            self.doorstep = Some(doorstep);
            return;
        }
        self.last_asked = None;
        if let Some((finish, channel)) = handshake.finish(reply.connection, &self.introduction) {
            doorstep.step = Step::Finishing {
                finish,
                channel: Box::new(channel),
            };
            self.may_have_seat = true;
            self.doorstep = Some(doorstep);
        }
    }

    pub fn open_welcome(
        &mut self,
        from: SocketAddr,
        packet: &SealedPacket,
    ) -> Option<(u32, LobbyMessage)> {
        let doorstep = self.doorstep.as_mut().filter(|step| step.host == from)?;
        let Step::Finishing { channel, .. } = &mut doorstep.step else {
            return None;
        };
        match decode_message(&channel.open(packet)?)? {
            Message::Welcome { person, lobby } => Some((person, lobby)),
            _ => None,
        }
    }

    pub fn say_goodbye(&mut self) -> Option<(SocketAddr, Vec<u8>)> {
        let doorstep = self.doorstep.as_mut()?;
        let Step::Finishing { channel, .. } = &mut doorstep.step else {
            return None;
        };
        Some((
            doorstep.host,
            channel.seal(&encode_message(&Message::Leave))?,
        ))
    }

    pub fn into_joined(self) -> Option<Joined> {
        let doorstep = self.doorstep?;
        let Step::Finishing { channel, .. } = doorstep.step else {
            return None;
        };
        Some(Joined {
            host: doorstep.host,
            channel: *channel,
            needs_word: doorstep.needs_word,
        })
    }
}
