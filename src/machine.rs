//! The RISC-V (rv32im) computer that Doom runs on. All calculations go through
//! `Alu`, which is either normal maths or chess.
use crate::circuits::{chess, native};
use crate::gate::Nor;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

const B: u32 = 0x80000000;

pub trait Alu {
    fn alu(&mut self, k: u8, a: u32, b: u32) -> u32;
}

pub struct Native;
impl Alu for Native {
    #[inline]
    fn alu(&mut self, k: u8, a: u32, b: u32) -> u32 {
        native(k, a, b)
    }
}

/// Does every operation with chess games and publishes the real game count.
pub struct ChessAlu<'a, G> {
    pub gate: G,
    pub live: &'a AtomicU64,
}
impl<G: Nor> Alu for ChessAlu<'_, G> {
    #[inline]
    fn alu(&mut self, k: u8, a: u32, b: u32) -> u32 {
        let r = chess(&mut self.gate, k, a, b);
        self.live.store(self.gate.games(), Relaxed);
        r
    }
}

#[derive(Clone)]
pub struct Machine<'w> {
    wad: &'w [u8],
    m: Vec<u8>,
    x: [u32; 32],
    pc: u32,
    pos: usize,
    ms: u32,
    /// Instructions run so far.
    pub ic: u64,
    /// Frames drawn so far.
    pub frame: u64,
    /// Give up once this many instructions have run.
    pub limit: u64,
    screen: usize,
    colors: usize,
}

impl<'w> Machine<'w> {
    pub fn new(elf: &[u8], wad: &'w [u8]) -> Self {
        let mut m = vec![0u8; 0x3500000];
        let w = |o: usize| u32::from_le_bytes(elf[o..o + 4].try_into().unwrap());
        let h = |o: usize| u16::from_le_bytes(elf[o..o + 2].try_into().unwrap()) as usize;
        let ph = w(28) as usize;
        for i in 0..h(44) {
            let p = ph + i * h(42);
            let (o, pa, fs) = (w(p + 4) as usize, w(p + 12), w(p + 16) as usize);
            if w(p) == 1 && fs > 0 {
                let d = (pa - B) as usize;
                m[d..d + fs].copy_from_slice(&elf[o..o + fs])
            }
        }
        Machine { wad, m, x: [0; 32], pc: w(24), pos: 0, ms: 0, ic: 0, frame: 0, limit: u64::MAX, screen: 0, colors: 0 }
    }

    /// True if memory, registers and everything else are identical.
    pub fn same_state(&self, o: &Machine) -> bool {
        self.x == o.x
            && (self.pc, self.pos, self.ms, self.ic, self.frame) == (o.pc, o.pos, o.ms, o.ic, o.frame)
            && self.m == o.m
    }

    /// The last drawn frame, 320 x 200, 3 bytes (RGB) per pixel.
    pub fn picture(&self) -> Vec<u8> {
        let mut o = Vec::with_capacity(192000);
        for i in 0..64000 {
            let e = self.colors + 4 * self.m[self.screen + i] as usize;
            o.extend([self.m[e + 2], self.m[e + 1], self.m[e]])
        }
        o
    }

    /// Runs until Doom has drawn one more frame. False if Doom exited or
    /// ran past `limit` instead.
    pub fn run_frame(&mut self, alu: &mut impl Alu) -> bool {
        loop {
            let pc = self.pc;
            let i = pc.wrapping_sub(B) as usize;
            let ins = u32::from_le_bytes(self.m[i..i + 4].try_into().unwrap());
            self.ic += 1;
            if self.ic > self.limit {
                return false;
            }
            let rd = (ins >> 7 & 31) as usize;
            let r1 = self.x[(ins >> 15 & 31) as usize];
            let r2 = self.x[(ins >> 20 & 31) as usize];
            let f3 = ins >> 12 & 7;
            let f7 = ins >> 25;
            let ii = ((ins as i32) >> 20) as u32;
            let mut np = pc.wrapping_add(4);
            let mut wr = None;
            let mut drawn = false;
            match ins & 127 {
                0x37 => wr = Some(ins & 0xfffff000),
                0x17 => wr = Some(alu.alu(0, pc, ins & 0xfffff000)),
                0x6f => {
                    let o = (((ins as i32) >> 31) as u32) << 20
                        | (ins & 0xff000)
                        | (ins >> 20 & 1) << 11
                        | (ins >> 21 & 0x3ff) << 1;
                    wr = Some(np);
                    np = alu.alu(0, pc, o)
                }
                0x67 => {
                    let t = alu.alu(0, r1, ii) & !1;
                    wr = Some(np);
                    np = t
                }
                0x63 => {
                    let o = (((ins as i32) >> 31) as u32) << 12
                        | (ins >> 7 & 1) << 11
                        | (ins >> 25 & 63) << 5
                        | (ins >> 8 & 15) << 1;
                    let k = match f3 {
                        0 | 1 => 18,
                        4 | 5 => 3,
                        _ => 4,
                    };
                    let c = alu.alu(k, r1, r2) != 0;
                    if c != (f3 & 1 != 0) {
                        np = alu.alu(0, pc, o)
                    }
                }
                0x03 => {
                    let p = alu.alu(0, r1, ii).wrapping_sub(B) as usize;
                    let m = &self.m;
                    if p + 4 > m.len() {
                        panic!("load {p:x} pc {pc:x}")
                    }
                    wr = Some(match f3 {
                        0 => m[p] as i8 as u32,
                        1 => i16::from_le_bytes([m[p], m[p + 1]]) as u32,
                        2 => u32::from_le_bytes(m[p..p + 4].try_into().unwrap()),
                        4 => m[p] as u32,
                        _ => u16::from_le_bytes([m[p], m[p + 1]]) as u32,
                    })
                }
                0x23 => {
                    let o = (((ins as i32) >> 25) as u32) << 5 | (rd as u32);
                    let p = alu.alu(0, r1, o).wrapping_sub(B) as usize;
                    if p + 4 > self.m.len() {
                        panic!("store {p:x} pc {pc:x}")
                    }
                    let n = 1 << f3;
                    self.m[p..p + n].copy_from_slice(&r2.to_le_bytes()[..n])
                }
                0x13 => {
                    let k = match f3 {
                        0 => 0,
                        1 => 2,
                        2 => 3,
                        3 => 4,
                        4 => 5,
                        5 => if f7 & 32 != 0 { 7 } else { 6 },
                        6 => 8,
                        _ => 9,
                    };
                    wr = Some(alu.alu(k, r1, if f3 == 1 || f3 == 5 { ii & 31 } else { ii }))
                }
                0x33 => {
                    let k = if f7 == 1 {
                        10 + f3
                    } else {
                        match f3 {
                            0 => if f7 & 32 != 0 { 1 } else { 0 },
                            1 => 2,
                            2 => 3,
                            3 => 4,
                            4 => 5,
                            5 => if f7 & 32 != 0 { 7 } else { 6 },
                            6 => 8,
                            _ => 9,
                        }
                    };
                    wr = Some(alu.alu(k as u8, r1, r2))
                }
                0x73 if f3 == 0 => {
                    let (p, q, r) = (self.x[10], self.x[11], self.x[12]);
                    self.x[10] = match self.x[17] {
                        1 => 0, // console text, ignored
                        2 => {
                            let s = (p - B) as usize;
                            let e = (s..).find(|&i| self.m[i] == 0).unwrap();
                            if self.m[s..e].ends_with(b"doom1.wad") && q & 3 == 0 {
                                self.pos = 0;
                                3
                            } else {
                                !0
                            }
                        }
                        3 => {
                            let n = (r as usize).min(self.wad.len() - self.pos);
                            let d = (q - B) as usize;
                            self.m[d..d + n].copy_from_slice(&self.wad[self.pos..self.pos + n]);
                            self.pos += n;
                            n as u32
                        }
                        4 => {
                            self.pos = match r {
                                0 => q as usize,
                                1 => (self.pos as i64 + q as i32 as i64) as usize,
                                _ => (self.wad.len() as i64 + q as i32 as i64) as usize,
                            };
                            self.pos as u32
                        }
                        5 => return false,
                        6 => {
                            self.frame += 1;
                            self.ms += 1;
                            self.screen = (p - B) as usize;
                            self.colors = (q - B) as usize;
                            drawn = true;
                            0
                        }
                        7 => {
                            self.ms += p.max(1);
                            0
                        }
                        8 => self.ms,
                        _ => 0,
                    }
                }
                0x73 => wr = Some(0),
                0x0f => {}
                _ => panic!("bad ins {ins:x} at {pc:x}"),
            }
            if let Some(v) = wr {
                if rd != 0 {
                    self.x[rd] = v
                }
            }
            self.pc = np;
            if drawn {
                return true;
            }
        }
    }
}
