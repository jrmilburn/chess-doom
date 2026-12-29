//! 32-bit arithmetic built only from the NOR gate. Same circuits, in the same
//! order, as the original prototype, so game counts are unchanged.
use crate::gate::Nor;

fn bit(a: u32, i: usize) -> bool {
    a >> i & 1 != 0
}

pub trait Circuits: Nor {
    fn not(&mut self, a: bool) -> bool {
        self.nor(a, a)
    }
    /// 9 games per bit.
    fn addc(&mut self, a: u32, b: u32, mut c: bool) -> (u32, bool) {
        let mut o = 0;
        for i in 0..32 {
            let (x, y) = (bit(a, i), bit(b, i));
            let n1 = self.nor(x, y);
            let n2 = self.nor(x, n1);
            let n3 = self.nor(y, n1);
            let w = self.nor(n2, n3);
            let p = self.nor(w, c);
            let q = self.nor(w, p);
            let r = self.nor(c, p);
            let s = self.nor(q, r);
            c = self.nor(n1, p);
            o |= (s as u32) << i;
        }
        (o, c)
    }
    fn inv(&mut self, a: u32) -> u32 {
        let mut o = 0;
        for i in 0..32 {
            o |= (self.not(bit(a, i)) as u32) << i
        }
        o
    }
    fn add(&mut self, a: u32, b: u32) -> u32 {
        self.addc(a, b, false).0
    }
    fn subc(&mut self, a: u32, b: u32) -> (u32, bool) {
        let nb = self.inv(b);
        self.addc(a, nb, true)
    }
    fn ltu(&mut self, a: u32, b: u32) -> bool {
        let mut c = true;
        for i in 0..32 {
            let x = bit(a, i);
            let y = self.not(bit(b, i));
            let n1 = self.nor(x, y);
            let n2 = self.nor(x, n1);
            let n3 = self.nor(y, n1);
            let w = self.nor(n2, n3);
            let p = self.nor(w, c);
            c = self.nor(n1, p);
        }
        self.not(c)
    }
    fn flip(&mut self, a: u32) -> u32 {
        (a & 0x7fffffff) | ((self.not(a >> 31 != 0) as u32) << 31)
    }
    fn lt(&mut self, a: u32, b: u32) -> bool {
        let x = self.flip(a);
        let y = self.flip(b);
        self.ltu(x, y)
    }
    fn and(&mut self, a: u32, b: u32) -> u32 {
        let mut o = 0;
        for i in 0..32 {
            let x = self.not(bit(a, i));
            let y = self.not(bit(b, i));
            o |= (self.nor(x, y) as u32) << i
        }
        o
    }
    fn or(&mut self, a: u32, b: u32) -> u32 {
        let mut o = 0;
        for i in 0..32 {
            let x = self.nor(bit(a, i), bit(b, i));
            o |= (self.not(x) as u32) << i
        }
        o
    }
    fn xor(&mut self, a: u32, b: u32) -> u32 {
        let mut o = 0;
        for i in 0..32 {
            let (x, y) = (bit(a, i), bit(b, i));
            let n1 = self.nor(x, y);
            let n2 = self.nor(x, n1);
            let n3 = self.nor(y, n1);
            let w = self.nor(n2, n3);
            o |= (self.not(w) as u32) << i
        }
        o
    }
    fn eq(&mut self, a: u32, b: u32) -> bool {
        let x = self.xor(a, b);
        let mut v: Vec<bool> = (0..32).map(|i| bit(x, i)).collect();
        while v.len() > 1 {
            v = v
                .chunks(2)
                .map(|c| {
                    let t = self.nor(c[0], c[1]);
                    self.not(t)
                })
                .collect()
        }
        self.not(v[0])
    }
    fn mux(&mut self, s: bool, a: u32, b: u32) -> u32 {
        let ns = self.not(s);
        let mut o = 0;
        for i in 0..32 {
            let p = self.nor(bit(a, i), ns);
            let q = self.nor(bit(b, i), s);
            o |= (self.nor(p, q) as u32) << i
        }
        o
    }
    /// k: 0 = left, 1 = right, 2 = right keeping the sign.
    fn sh(&mut self, mut a: u32, s: u32, k: u8) -> u32 {
        for i in 0..5 {
            let t = match k {
                0 => a << (1 << i),
                1 => a >> (1 << i),
                _ => ((a as i32) >> (1 << i)) as u32,
            };
            a = self.mux(bit(s, i), t, a)
        }
        a
    }
    fn mulu(&mut self, a: u32, b: u32) -> u64 {
        let (mut hi, mut lo) = (0u32, b);
        for _ in 0..32 {
            let mut c = false;
            if lo & 1 != 0 {
                let r = self.addc(hi, a, false);
                hi = r.0;
                c = r.1
            }
            lo = lo >> 1 | hi << 31;
            hi = hi >> 1 | (c as u32) << 31
        }
        (hi as u64) << 32 | lo as u64
    }
    fn divu(&mut self, a: u32, b: u32) -> (u32, u32) {
        let (mut r, mut q) = (0u32, 0u32);
        for i in (0..32).rev() {
            let top = r >> 31 != 0;
            r = r << 1 | (a >> i & 1);
            let (d, c) = self.subc(r, b);
            if c || top {
                r = d;
                q |= 1 << i
            }
        }
        (q, r)
    }
    fn neg(&mut self, a: u32) -> u32 {
        self.subc(0, a).0
    }
}
impl<T: Nor> Circuits for T {}

/// The same operations in normal maths.
/// 0 add, 1 sub, 2 sll, 3 slt, 4 sltu, 5 xor, 6 srl, 7 sra, 8 or, 9 and,
/// 10 mul, 11 mulh, 12 mulhsu, 13 mulhu, 14 div, 15 divu, 16 rem, 17 remu, 18 equal
pub fn native(k: u8, a: u32, b: u32) -> u32 {
    let (sa, sb) = (a as i32, b as i32);
    match k {
        0 => a.wrapping_add(b),
        1 => a.wrapping_sub(b),
        2 => a << (b & 31),
        3 => (sa < sb) as u32,
        4 => (a < b) as u32,
        5 => a ^ b,
        6 => a >> (b & 31),
        7 => (sa >> (b & 31)) as u32,
        8 => a | b,
        9 => a & b,
        10 => a.wrapping_mul(b),
        11 => ((sa as i64 * sb as i64) >> 32) as u32,
        12 => ((sa as i64 * b as i64) >> 32) as u32,
        13 => ((a as u64 * b as u64) >> 32) as u32,
        14 => if b == 0 { !0 } else { sa.wrapping_div(sb) as u32 },
        15 => if b == 0 { !0 } else { a / b },
        16 => if b == 0 { a } else { sa.wrapping_rem(sb) as u32 },
        17 => if b == 0 { a } else { a % b },
        18 => (a == b) as u32,
        _ => 0,
    }
}

pub fn chess(g: &mut impl Circuits, k: u8, a: u32, b: u32) -> u32 {
    match k {
        0 => g.add(a, b),
        1 => g.subc(a, b).0,
        2 => g.sh(a, b, 0),
        3 => g.lt(a, b) as u32,
        4 => g.ltu(a, b) as u32,
        5 => g.xor(a, b),
        6 => g.sh(a, b, 1),
        7 => g.sh(a, b, 2),
        8 => g.or(a, b),
        9 => g.and(a, b),
        10 => g.mulu(a, b) as u32,
        13 => (g.mulu(a, b) >> 32) as u32,
        11 | 12 => {
            let mut h = (g.mulu(a, b) >> 32) as u32;
            if a >> 31 != 0 {
                h = g.subc(h, b).0
            }
            if k == 11 && b >> 31 != 0 {
                h = g.subc(h, a).0
            }
            h
        }
        // Divide by zero: the answer is fixed by the RISC-V rules, normal maths.
        14..=17 if b == 0 => native(k, a, b),
        15 | 17 => {
            let (q, r) = g.divu(a, b);
            if k == 15 { q } else { r }
        }
        14 | 16 => {
            let (na, nb) = (a >> 31 != 0, b >> 31 != 0);
            let x = if na { g.neg(a) } else { a };
            let y = if nb { g.neg(b) } else { b };
            let (q, r) = g.divu(x, y);
            if k == 14 {
                if na != nb { g.neg(q) } else { q }
            } else if na {
                g.neg(r)
            } else {
                r
            }
        }
        _ => g.eq(a, b) as u32,
    }
}
