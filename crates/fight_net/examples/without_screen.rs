//! Plays over the real network without a picture, for tests in separate networks:
//! without_screen host|join <people> [team word] [address]
use fight_core::{Bot, BotLevel, FighterChoice, FighterName, Weapon};
use fight_net::{
    AdvanceOutcome, BattleMode, FoundHost, GAME_PORT, HostFinder, HostRoute, NetEvent, NetGame,
    NetStage, Occupant, PlayerProfile, TEAM_WORD_LENGTH_MINIMUM, TeamSecret, UdpPacketSocket,
};
use std::net::{IpAddr, SocketAddr};
use std::thread;
use std::time::{Duration, Instant};

const FRAME: Duration = Duration::from_millis(8);
const GIVEN_UP_AFTER: Duration = Duration::from_secs(60);
const FIGHT_SECONDS: u32 = 10;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let wishes: Vec<String> = std::env::args().skip(1).collect();
    let wish = |place: usize| wishes.get(place).map_or("", String::as_str);
    let people: usize = wish(1).parse()?;
    let secret =
        (wish(2).len() >= TEAM_WORD_LENGTH_MINIMUM).then(|| TeamSecret::from_word(wish(2)));
    let join_key = secret.as_ref().map(TeamSecret::join_key);
    let profile = PlayerProfile {
        name: wish(0).into(),
        choice: FighterChoice::new(FighterName::ALL[0], Weapon::ALL[0]),
    };
    let began = Instant::now();
    let game = if wish(0) == "host" {
        let mode = if people > 2 {
            BattleMode::Teams
        } else {
            BattleMode::Duel
        };
        NetGame::host_on_wifi(profile, 0, mode, None, join_key)?
    } else {
        let mut finder = HostFinder::open(None)?;
        let typed_address = wish(3).parse::<SocketAddr>().ok().or_else(|| {
            let address = wish(3).parse::<IpAddr>().ok()?;
            Some(SocketAddr::new(address, GAME_PORT))
        });
        let route = match typed_address {
            Some(address) => HostRoute::from(address),
            None => find_host(&mut finder, began)?.route(),
        };
        NetGame::join_on_wifi(Some(finder), None, route, profile, join_key)?
    };
    play(game, people, began)
}

fn find_host(finder: &mut HostFinder, began: Instant) -> Result<FoundHost, String> {
    while began.elapsed() < GIVEN_UP_AFTER {
        if let Some(host) = finder.poll(began.elapsed()).first() {
            println!(
                "found {} at {} after {:.2?}",
                host.name,
                host.address,
                began.elapsed()
            );
            return if host.is_same_version {
                Ok(host.clone())
            } else {
                Err("another version".into())
            };
        }
        thread::sleep(FRAME);
    }
    Err("no game found".into())
}

fn play(
    mut game: NetGame<UdpPacketSocket>,
    people: usize,
    began: Instant,
) -> Result<(), Box<dyn std::error::Error>> {
    let joining_since = Instant::now();
    println!("port {:?}", game.port());
    let mut bot = None;
    let mut next_tick = Duration::ZERO;
    while began.elapsed() < GIVEN_UP_AFTER * 2 {
        let now = began.elapsed();
        for event in game.poll(now) {
            match event {
                NetEvent::MatchStarted { local_player, .. } => {
                    bot = Some(Bot::new(local_player, BotLevel::Hard, 1));
                    next_tick = now;
                }
                NetEvent::LobbyChanged => println!("lobby after {:.2?}", joining_since.elapsed()),
                NetEvent::JoinFailed(failure) => return Err(format!("{failure:?}").into()),
                NetEvent::HostLeft | NetEvent::HostLost => return Ok(()),
                other => println!("{other:?}"),
            }
        }
        let present = game
            .seats()
            .iter()
            .filter(|seat| matches!(seat, Occupant::Person { .. }))
            .count();
        if game.stage() == NetStage::Lobby && present == people {
            game.set_ready(true);
        }
        while let (NetStage::Playing, Some(bot), true) = (game.stage(), &mut bot, now >= next_tick)
        {
            next_tick += game.tick_length();
            let Some(input) = game.current_match().map(|fight| bot.next_input(fight)) else {
                break;
            };
            if game.advance(now, input) == AdvanceOutcome::Advanced
                && let Some((tick, checksum)) = game.latest_checksum()
                && tick >= FIGHT_SECONDS * 60
            {
                println!(
                    "fought until tick {tick} ({checksum:016x}), {:?}",
                    game.status()
                );
                thread::sleep(FRAME * 20);
                game.leave(began.elapsed());
                return Ok(());
            }
        }
        thread::sleep(FRAME);
    }
    Err("nothing happened".into())
}
