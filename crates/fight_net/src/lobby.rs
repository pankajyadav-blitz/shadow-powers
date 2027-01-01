use fight_core::{BotLevel, FighterChoice, FighterName, PLAYERS_MAXIMUM, Weapon};

pub const HOST_PERSON: u32 = 0;
const HOST_SEAT: usize = 0;
const SEATS_BY_PREFERENCE: [usize; PLAYERS_MAXIMUM] = [1, 2, 3, HOST_SEAT];
const FIRST_COMPUTER_FIGHTERS: [(FighterName, Weapon); PLAYERS_MAXIMUM] = [
    (FighterName::Leo, Weapon::Sword),
    (FighterName::Mira, Weapon::Daggers),
    (FighterName::Kenji, Weapon::Staff),
    (FighterName::Brutus, Weapon::Hammer),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BattleMode {
    Duel,
    Teams,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Occupant {
    Empty,
    Person {
        name: String,
        choice: FighterChoice,
        is_ready: bool,
        is_host: bool,
        ping_ms: Option<u32>,
    },
    Computer {
        level: BotLevel,
        choice: FighterChoice,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub number: u32,
    pub name: String,
    pub choice: FighterChoice,
    pub is_ready: bool,
    pub ping_ms: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ComputerFighter {
    pub level: BotLevel,
    pub choice: FighterChoice,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Seat {
    pub person: Option<Person>,
    pub computer: ComputerFighter,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lobby {
    pub mode: BattleMode,
    pub arena: u8,
    pub seats: [Seat; PLAYERS_MAXIMUM],
}

impl BattleMode {
    pub fn seat_count(self) -> usize {
        match self {
            Self::Duel => 2,
            Self::Teams => PLAYERS_MAXIMUM,
        }
    }
}

impl Lobby {
    pub fn new(mode: BattleMode, arena: u8) -> Self {
        Self {
            mode,
            arena,
            seats: FIRST_COMPUTER_FIGHTERS.map(|(fighter, weapon)| Seat {
                person: None,
                computer: ComputerFighter {
                    level: BotLevel::Normal,
                    choice: FighterChoice::new(fighter, weapon),
                },
            }),
        }
    }

    pub fn hosted_by(host: Person, mode: BattleMode, arena: u8) -> Self {
        let mut lobby = Self::new(mode, arena);
        lobby.seats[HOST_SEAT].person = Some(host);
        lobby
    }

    pub fn open_seats(&self) -> &[Seat] {
        &self.seats[..self.mode.seat_count()]
    }

    pub fn people(&self) -> impl Iterator<Item = (usize, &Person)> {
        self.seats
            .iter()
            .enumerate()
            .filter_map(|(seat, taken)| Some((seat, taken.person.as_ref()?)))
    }

    pub fn person_mut(&mut self, number: u32) -> Option<&mut Person> {
        self.seats
            .iter_mut()
            .filter_map(|seat| seat.person.as_mut())
            .find(|person| person.number == number)
    }

    pub fn seat_of(&self, number: u32) -> Option<usize> {
        self.people()
            .find(|(_, person)| person.number == number)
            .map(|(seat, _)| seat)
    }

    pub fn has_free_seat(&self) -> bool {
        self.first_free_seat().is_some()
    }

    fn first_free_seat(&self) -> Option<usize> {
        SEATS_BY_PREFERENCE
            .into_iter()
            .find(|seat| self.is_free(*seat))
    }

    fn is_free(&self, seat: usize) -> bool {
        self.open_seats()
            .get(seat)
            .is_some_and(|seat| seat.person.is_none())
    }

    pub fn welcome(&mut self, newcomer: Person) -> Option<usize> {
        let seat = self.first_free_seat()?;
        self.seats[seat].person = Some(newcomer);
        Some(seat)
    }

    pub fn say_goodbye(&mut self, number: u32) -> Option<(usize, Person)> {
        let seat = self.seat_of(number)?;
        Some((seat, self.seats[seat].person.take()?))
    }

    pub fn move_person(&mut self, number: u32, wished_seat: usize) {
        if let Some(seat) = self.seat_of(number)
            && self.is_free(wished_seat)
        {
            self.seats[wished_seat].person = self.seats[seat].person.take();
        }
    }

    pub fn has_unready_person(&self, seat: usize) -> bool {
        self.open_seats()
            .get(seat)
            .and_then(|seat| seat.person.as_ref())
            .is_some_and(|person| !person.is_ready)
    }

    pub fn swap_with_person(&mut self, number: u32, wished_seat: usize) {
        if let Some(seat) = self.seat_of(number) {
            let other = self.seats[wished_seat].person.take();
            let mover = std::mem::replace(&mut self.seats[seat].person, other);
            self.seats[wished_seat].person = mover;
        }
    }

    pub fn change_mode(&mut self, mode: BattleMode) {
        if self.people().count() > mode.seat_count() {
            return;
        }
        self.mode = mode;
        for seat in mode.seat_count()..PLAYERS_MAXIMUM {
            if let Some(person) = self.seats[seat].person.take() {
                let is_host = person.number == HOST_PERSON;
                let new_seat = if is_host && self.is_free(HOST_SEAT) {
                    Some(HOST_SEAT)
                } else {
                    self.first_free_seat()
                };
                if let Some(new_seat) = new_seat {
                    self.seats[new_seat].person = Some(person);
                }
            }
        }
    }

    pub fn is_everybody_ready(&self) -> bool {
        self.people().count() >= 2 && self.people().all(|(_, person)| person.is_ready)
    }

    pub fn fighter_choices(&self) -> Vec<FighterChoice> {
        self.open_seats()
            .iter()
            .map(|seat| {
                seat.person
                    .as_ref()
                    .map_or(seat.computer.choice, |person| person.choice)
            })
            .collect()
    }

    pub fn names(&self) -> Vec<String> {
        self.open_seats()
            .iter()
            .map(|seat| {
                seat.person
                    .as_ref()
                    .map_or_else(String::new, |person| person.name.clone())
            })
            .collect()
    }

    pub fn occupants(&self) -> Vec<Occupant> {
        self.open_seats()
            .iter()
            .map(|seat| match (&seat.person, self.mode) {
                (Some(person), _) => Occupant::Person {
                    name: person.name.clone(),
                    choice: person.choice,
                    is_ready: person.is_ready,
                    is_host: person.number == HOST_PERSON,
                    ping_ms: person.ping_ms,
                },
                (None, BattleMode::Duel) => Occupant::Empty,
                (None, BattleMode::Teams) => Occupant::Computer {
                    level: seat.computer.level,
                    choice: seat.computer.choice,
                },
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(number: u32) -> Person {
        Person {
            number,
            name: format!("Person {number}"),
            choice: FighterChoice::new(FighterName::Kaal, Weapon::Spear),
            is_ready: true,
            ping_ms: None,
        }
    }

    fn seat_numbers(lobby: &Lobby) -> Vec<Option<u32>> {
        lobby
            .open_seats()
            .iter()
            .map(|seat| seat.person.as_ref().map(|person| person.number))
            .collect()
    }

    #[test]
    fn newcomers_take_the_first_free_seat_until_all_are_taken() {
        let mut lobby = Lobby::hosted_by(person(HOST_PERSON), BattleMode::Teams, 0);
        lobby.move_person(HOST_PERSON, 2);
        assert_eq!(
            [1, 2, 3, 4].map(|number| lobby.welcome(person(number))),
            [Some(1), Some(3), Some(0), None]
        );
        let mut duel = Lobby::hosted_by(person(HOST_PERSON), BattleMode::Duel, 0);
        assert_eq!(duel.occupants()[1], Occupant::Empty);
        assert_eq!(duel.welcome(person(1)), Some(1));
        assert_eq!(duel.welcome(person(2)), None);
    }

    #[test]
    fn people_move_only_onto_seats_without_a_person() {
        let mut lobby = Lobby::hosted_by(person(HOST_PERSON), BattleMode::Teams, 0);
        lobby.welcome(person(1));
        for impossible_seat in [0, 1, 4, usize::MAX] {
            lobby.move_person(1, impossible_seat);
            assert_eq!(lobby.seat_of(1), Some(1));
        }
        lobby.move_person(1, 3);
        assert_eq!(seat_numbers(&lobby), [Some(0), None, None, Some(1)]);
    }

    #[test]
    fn a_duel_reseats_two_people_and_is_impossible_with_three() {
        for (host_seat, guest_seat) in [(0, 1), (0, 2), (1, 3), (2, 3), (2, 0), (3, 1)] {
            let mut lobby = Lobby::hosted_by(person(HOST_PERSON), BattleMode::Teams, 0);
            lobby.welcome(person(1));
            lobby.move_person(1, 3);
            lobby.move_person(HOST_PERSON, 1);
            lobby.move_person(HOST_PERSON, 2);
            lobby.move_person(1, guest_seat);
            lobby.move_person(HOST_PERSON, host_seat);
            lobby.move_person(1, guest_seat);
            lobby.change_mode(BattleMode::Duel);
            assert_eq!(seat_numbers(&lobby).iter().flatten().count(), 2);
            assert!(lobby.is_everybody_ready());
        }
        let mut crowd = Lobby::hosted_by(person(HOST_PERSON), BattleMode::Teams, 0);
        crowd.welcome(person(1));
        crowd.welcome(person(2));
        crowd.change_mode(BattleMode::Duel);
        assert_eq!(crowd.mode, BattleMode::Teams);
    }

    #[test]
    fn computers_start_with_different_fighters() {
        let choices = Lobby::new(BattleMode::Teams, 0).fighter_choices();
        for (seat, choice) in choices.iter().enumerate() {
            assert!(
                choices[..seat]
                    .iter()
                    .all(|other| other.fighter != choice.fighter)
            );
        }
    }
}
