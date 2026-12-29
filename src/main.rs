mod circuits;
mod gate;
mod machine;
mod render;
mod serve;

use circuits::{chess, native};
use gate::{Fast, Nor, Reference};
use machine::{Alu, ChessAlu, Machine, Native};
use std::{env, fs, sync::atomic::AtomicU64, time::Instant};

const USAGE: &str = "usage:
  chessdoom test                                       check every operation
  chessdoom bench                                      time the original and fast gates
  chessdoom render ELF START COUNT [WORKERS]            draw a clip with chess
  chessdoom preview ELF START COUNT FOLDER             save normal frames to look at
  chessdoom serve [FOLDER]                             the page to film
  chessdoom ELF START COUNT native|chess|reference OUT.ppm";

fn main() {
    let a: Vec<String> = env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    match a[..] {
        ["test"] => test(),
        ["bench"] => bench(),
        ["render", elf, start, count] => {
            render::render(elf, num(start), num(count), render::default_workers())
        }
        ["render", elf, start, count, w] => render::render(elf, num(start), num(count), num(w) as usize),
        ["serve"] => serve::serve(None),
        ["serve", folder] => serve::serve(Some(folder)),
        ["preview", elf, start, count, out] => render::preview(elf, num(start), num(count), out),
        [elf, start, count, mode, out] => single(elf, num(start), num(count), mode, out),
        _ => die(USAGE),
    }
}

fn die(s: &str) -> ! {
    eprintln!("{s}");
    std::process::exit(2)
}

fn num(s: &str) -> u64 {
    s.parse().unwrap_or_else(|_| die(&format!("not a number: {s}\n{USAGE}")))
}

fn load(elf: &str) -> (Vec<u8>, Vec<u8>) {
    let wad = env::var("WAD").unwrap_or("doom1.wad".into());
    (
        fs::read(elf).unwrap_or_else(|e| die(&format!("{elf}: {e}"))),
        fs::read(wad).unwrap_or_else(|_| {
            die("put doom1.wad (shareware v1.9) in this folder or set WAD=/path/to/it")
        }),
    )
}

/// Draw one picture. Everything before START runs normally.
fn single(elf: &str, start: u64, count: u64, mode: &str, out: &str) {
    if start == 0 || count == 0 {
        die("START and COUNT must be at least 1")
    }
    let (elf, wad) = load(elf);
    let mut m = Machine::new(&elf, &wad);
    run(&mut m, start, &mut Native);
    let (t, ic, live) = (Instant::now(), m.ic, AtomicU64::new(0));
    let (games, ones) = match mode {
        "native" => {
            run(&mut m, count, &mut Native);
            (0, 0)
        }
        "chess" => {
            let mut c = ChessAlu { gate: Fast::new(), live: &live };
            run(&mut m, count, &mut c);
            (c.gate.games(), c.gate.ones())
        }
        "reference" => {
            let mut c = ChessAlu { gate: Reference::new(), live: &live };
            run(&mut m, count, &mut c);
            (c.gate.games(), c.gate.ones())
        }
        _ => die(USAGE),
    };
    let s = t.elapsed().as_secs_f64();
    let mut ppm = b"P6 320 200 255\n".to_vec();
    ppm.extend(m.picture());
    fs::write(out, ppm).unwrap();
    println!("frames {count} instr/frame {} seconds {s:.1} games {games} ones {ones}", (m.ic - ic) / count);
}

fn run(m: &mut Machine, frames: u64, alu: &mut impl Alu) {
    for _ in 0..frames {
        if !m.run_frame(alu) {
            die(&format!("Doom exited after {} frames", m.frame))
        }
    }
}

fn xorshift(s: &mut u32) -> u32 {
    *s ^= *s << 13;
    *s ^= *s >> 17;
    *s ^= *s << 5;
    *s
}

fn test() {
    let (mut f, mut r) = (Fast::new(), Reference::new());

    // The fast gate against the original: same answer, same final position.
    for i in 0..4000 {
        let (a, b) = (i & 1 != 0, i & 2 != 0);
        let (x, y) = (f.play(a, b), r.play(a, b));
        assert_eq!(x, y, "gate {a} {b}");
        assert_eq!(x.1, !(a | b), "gate {a} {b} is not NOR");
    }
    println!("gate: fast and original agree on 4000 games, final positions included");

    // Every operation three ways: normal maths, fast gate, original gate.
    let mut s = 12345u32;
    let e = [0, 1, !0, 0x80000000, 0x7fffffff, 2, 31];
    let mut checks = 0;
    for k in 0..19u8 {
        let n0 = f.games();
        for i in 0..149 {
            let (x, y) = if i < 49 {
                (e[i / 7], e[i % 7])
            } else {
                (xorshift(&mut s), xorshift(&mut s) >> (i % 5 * 7))
            };
            let want = native(k, x, y);
            assert_eq!(want, chess(&mut f, k, x, y), "fast op{k} {x:x} {y:x}");
            assert_eq!(want, chess(&mut r, k, x, y), "original op{k} {x:x} {y:x}");
            assert_eq!((f.games(), f.ones()), (r.games(), r.ones()), "game count op{k} {x:x} {y:x}");
            checks += 1;
        }
        println!("op {k}: ok, avg {} games", (f.games() - n0) / 149);
    }
    println!("{checks} checks passed, {} games on each gate", f.games());
}

/// Same random inputs through both gates, one after the other, three rounds.
fn bench() {
    fn go(g: &mut impl Nor) -> f64 {
        let (n, mut s, t) = (10_000_000u32, 12345u32, Instant::now());
        for _ in 0..n {
            let r = xorshift(&mut s);
            std::hint::black_box(g.nor(r & 1 != 0, r & 2 != 0));
        }
        n as f64 / t.elapsed().as_secs_f64() / 1e6
    }
    for _ in 0..3 {
        let (r, f) = (go(&mut Reference::new()), go(&mut Fast::new()));
        println!("million games/s: original {r:.2}, fast {f:.2} ({:.2}x)", f / r);
    }
}
