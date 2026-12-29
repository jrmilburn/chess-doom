//! The NOR gate. Every call plays one complete chess game from the starting
//! position, and shakmaty checks every move for legality.
//!
//!   1. e4 h6   2. Nf3 (A=0) / Ne2 (A=1) h5   3. d4 (B=0) / d3 (B=1) h4
//!   4. Is Ba6 legal? Yes = 1, no = 0
use shakmaty::{uci::UciMove, Chess, Move, Position};
use std::hint::black_box;

pub trait Nor {
    fn nor(&mut self, a: bool, b: bool) -> bool;
    /// Games actually played so far.
    fn games(&self) -> u64;
    /// Games in which Ba6 was legal.
    fn ones(&self) -> u64;
}

pub const UCI: [&str; 9] = [
    "e2e4", "h7h6", "g1f3", "g1e2", "h6h5", "d2d4", "d2d3", "h5h4", "f1a6",
];

/// Which of the `UCI` moves are played, in order, before trying Ba6.
pub fn line(a: bool, b: bool) -> [usize; 6] {
    [0, 1, if a { 3 } else { 2 }, 4, if b { 6 } else { 5 }, 7]
}

/// The original prototype gate, kept unchanged to test the fast one against.
pub struct Reference {
    m: [UciMove; 9],
    n: u64,
    ones: u64,
}

impl Reference {
    pub fn new() -> Self {
        Reference { m: UCI.map(|s| s.parse().unwrap()), n: 0, ones: 0 }
    }

    /// The original code. Also returns the final position so tests can compare it.
    #[inline]
    pub fn play(&mut self, a: bool, b: bool) -> (Chess, bool) {
        self.n += 1;
        let mut p = Chess::default();
        for i in [0, 1, if a { 3 } else { 2 }, 4, if b { 6 } else { 5 }, 7] {
            let m = self.m[i].to_move(&p).expect("illegal setup move");
            p.play_unchecked(m);
        }
        match self.m[8].to_move(&p) {
            Ok(m) => {
                p.play_unchecked(m);
                self.ones += 1;
                (p, true)
            }
            Err(_) => (p, false),
        }
    }
}

impl Nor for Reference {
    #[inline]
    fn nor(&mut self, a: bool, b: bool) -> bool {
        self.play(a, b).1
    }
    fn games(&self) -> u64 {
        self.n
    }
    fn ones(&self) -> u64 {
        self.ones
    }
}

/// The fast gate: the same game with the same checks. The only difference is
/// that the nine moves are turned from text into shakmaty moves once, at start
/// up, instead of in every game. `is_legal` is the check `to_move` ends with.
pub struct Fast {
    m: [Move; 9],
    n: u64,
    ones: u64,
}

impl Fast {
    pub fn new() -> Self {
        // Play both variations once to turn the text into moves.
        let mut m = [None; 9];
        for (a, b) in [(false, false), (true, true)] {
            let mut p = Chess::default();
            for i in line(a, b).into_iter().chain((!a).then_some(8)) {
                let mv = UCI[i].parse::<UciMove>().unwrap().to_move(&p).unwrap();
                p.play_unchecked(mv);
                m[i] = Some(mv);
            }
        }
        Fast { m: m.map(Option::unwrap), n: 0, ones: 0 }
    }

    /// Plays one game on `p`, which must be the starting position.
    ///
    /// Never inlined, and the start and end positions go through `black_box`,
    /// so the compiler cannot share, skip or work out any game in advance.
    ///
    /// `see` is shown the position before each move, the move, and whether it is
    /// legal. The page uses it to watch a game. Renders pass one that does nothing.
    #[inline(never)]
    pub fn play_on(&mut self, p: &mut Chess, a: bool, b: bool, mut see: impl FnMut(&Chess, Move, bool)) -> bool {
        self.n += 1;
        black_box(&mut *p);
        self.step(p, 0, &mut see);
        self.step(p, 1, &mut see);
        self.step(p, if a { 3 } else { 2 }, &mut see);
        self.step(p, 4, &mut see);
        self.step(p, if b { 6 } else { 5 }, &mut see);
        self.step(p, 7, &mut see);
        let legal = p.is_legal(self.m[8]);
        see(p, self.m[8], legal);
        if legal {
            p.play_unchecked(self.m[8]);
            self.ones += 1;
        }
        black_box(&*p);
        legal
    }

    #[inline(always)]
    fn step(&self, p: &mut Chess, i: usize, see: &mut impl FnMut(&Chess, Move, bool)) {
        let m = self.m[i];
        assert!(p.is_legal(m), "illegal setup move");
        see(p, m, true);
        p.play_unchecked(m);
    }

    /// Also returns the final position so tests can compare it.
    pub fn play(&mut self, a: bool, b: bool) -> (Chess, bool) {
        let mut p = Chess::default();
        let legal = self.play_on(&mut p, a, b, |_, _, _| {});
        (p, legal)
    }
}

impl Nor for Fast {
    #[inline]
    fn nor(&mut self, a: bool, b: bool) -> bool {
        self.play_on(&mut Chess::default(), a, b, |_, _, _| {})
    }
    fn games(&self) -> u64 {
        self.n
    }
    fn ones(&self) -> u64 {
        self.ones
    }
}
