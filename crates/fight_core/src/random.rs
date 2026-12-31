#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct SeededRandom {
    state: u64,
}

impl SeededRandom {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    pub fn between(&mut self, lowest: i32, highest: i32) -> i32 {
        let choices = (i64::from(highest) - i64::from(lowest) + 1) as u64;
        (i64::from(lowest) + (self.next_u64() % choices) as i64) as i32
    }

    pub fn happens(&mut self, chance_percent: i32) -> bool {
        self.between(0, 99) < chance_percent
    }
}
