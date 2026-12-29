//! `render`: draw a clip with chess, one whole frame per worker.
use crate::gate::{Fast, Nor};
use crate::machine::{ChessAlu, Machine, Native};
use crate::{die, load};
use std::collections::BTreeMap;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use std::{fs, thread};

pub const PORT: u16 = 8035;

/// The number of cores macOS calls "Performance", or every core elsewhere.
pub fn default_workers() -> usize {
    let get = |k: &str| {
        let o = Command::new("sysctl").args(["-n", k]).output().ok()?;
        Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    (0..4)
        .find(|i| get(&format!("hw.perflevel{i}.name")).as_deref() == Some("Performance"))
        .and_then(|i| get(&format!("hw.perflevel{i}.physicalcpu"))?.parse().ok())
        .unwrap_or_else(|| thread::available_parallelism().map_or(1, |n| n.get()))
}

pub fn folder(elf: &str, start: u64, count: u64) -> PathBuf {
    let stem = Path::new(elf).file_stem().unwrap_or_default().to_string_lossy();
    PathBuf::from(format!("renders/{stem}_{start}_{count}"))
}

/// Reads one value from the flat JSON files this program writes.
pub fn field(json: &str, key: &str) -> Option<String> {
    let rest = &json[json.find(&format!("\"{key}\": "))? + key.len() + 4..];
    Some(rest[..rest.find([',', '\n', '}'])?].trim_matches('"').to_string())
}

fn write_png(path: &Path, rgb: &[u8]) {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, 320, 200);
    e.set_color(png::ColorType::Rgb);
    e.write_header().unwrap().write_image_data(rgb).unwrap();
    write_whole(path, &out);
}

fn read_png(path: &Path) -> Option<Vec<u8>> {
    let mut r = png::Decoder::new(std::io::BufReader::new(fs::File::open(path).ok()?)).read_info().ok()?;
    let mut b = vec![0; r.output_buffer_size()?];
    r.next_frame(&mut b).ok()?;
    Some(b)
}

/// Write then rename, so a file is either complete or not there.
fn write_whole(path: &Path, data: &[u8]) {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, data).and_then(|_| fs::rename(&tmp, path))
        .unwrap_or_else(|e| die(&format!("{}: {e}", path.display())));
}

fn hash(b: &[u8]) -> String {
    let h = b.iter().fold(0xcbf29ce484222325u64, |h, &c| (h ^ c as u64).wrapping_mul(0x100000001b3));
    format!("{h:016x}")
}

/// Normal maths only. Saves every frame as a PNG for looking through.
pub fn preview(elf: &str, start: u64, count: u64, out: &str) {
    let (elf, wad) = load(elf);
    fs::create_dir_all(out).unwrap_or_else(|e| die(&format!("{out}: {e}")));
    let mut m = Machine::new(&elf, &wad);
    while m.frame < start + count {
        if !m.run_frame(&mut Native) {
            die(&format!("Doom exited after {} frames", m.frame))
        }
        if m.frame > start {
            write_png(&Path::new(out).join(format!("frame_{:04}.png", m.frame - 1)), &m.picture());
        }
    }
    println!("{count} frames saved in {out} (normal maths, no chess)");
}

pub fn render(elf_path: &str, start: u64, count: u64, workers: usize) {
    if start == 0 || count == 0 || workers == 0 {
        die("START, COUNT and WORKERS must be at least 1")
    }
    // The page uses the same port, so the two can never run together.
    let _busy = std::net::TcpListener::bind(("127.0.0.1", PORT))
        .unwrap_or_else(|_| die("the page or another render is running: stop it first"));
    // If chess sends the machine somewhere impossible, stop everything at once.
    let show = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        show(p);
        die("STOPPED: a worker crashed. Finished frames are safe.")
    }));
    let (elf, wad) = load(elf_path);
    let id = hash(&elf);
    let dir = folder(elf_path, start, count);
    fs::create_dir_all(&dir).unwrap_or_else(|e| die(&format!("{}: {e}", dir.display())));
    let png = |n: u64| dir.join(format!("frame_{n:04}.png"));
    let json = |n: u64| dir.join(format!("frame_{n:04}.json"));

    // Frames finished by an earlier run.
    let finished = || -> BTreeMap<u64, u64> {
        (start..start + count)
            .filter_map(|n| {
                let j = fs::read_to_string(json(n)).ok()?;
                let ok = field(&j, "matched")? == "true" && field(&j, "elf_hash")? == id && png(n).exists();
                ok.then_some((n, field(&j, "games")?.parse().ok()?))
            })
            .collect()
    };
    let old = finished();
    let old_games: u64 = old.values().sum();
    println!("{}: frames {start} to {}, {workers} workers", dir.display(), start + count - 1);
    if !old.is_empty() {
        println!("{} frames already finished, skipping them", old.len());
    }

    // timeline.csv: seconds, games. Real counts read while the games are played.
    // Games in frames that were cut off by a stop are played again, so samples
    // above the finished total are dropped when resuming. Their time still counts.
    let tl_path = dir.join("timeline.csv");
    let tl = fs::read_to_string(&tl_path).unwrap_or_default();
    let rows: Vec<(f64, u64)> = tl.lines()
        .filter_map(|l| { let (s, g) = l.split_once(',')?; Some((s.parse().ok()?, g.parse().ok()?)) })
        .collect();
    let old_secs = rows.last().map_or(0.0, |r| r.0);
    let mut secs = old_secs;

    if old.len() < count as usize {
        let mut keep: String = rows.iter().filter(|r| r.1 <= old_games).map(|r| format!("{:.2},{}\n", r.0, r.1)).collect();
        keep += &format!("{old_secs:.2},{old_games}\n");
        write_whole(&tl_path, keep.as_bytes());
        let mut tl = fs::OpenOptions::new().append(true).open(&tl_path).unwrap();

        let t0 = Instant::now();
        let live: Vec<AtomicU64> = (0..workers).map(|_| AtomicU64::new(0)).collect();
        let done = Mutex::new((old.len() as u64, old_games));
        let mut first = Machine::new(&elf, &wad);
        while first.frame < start {
            if !first.run_frame(&mut Native) {
                die(&format!("Doom exited after {} frames", first.frame))
            }
        }
        let source = Mutex::new(first);

        let work = |live: &AtomicU64| {
            let mut chess = ChessAlu { gate: Fast::new(), live };
            loop {
                // Take the next frame: the state before it, and the same
                // frame drawn normally to compare against.
                let (n, mut m, normal) = {
                    let mut src = source.lock().unwrap();
                    let n = src.frame;
                    if n >= start + count {
                        return;
                    }
                    let before = (!old.contains_key(&n)).then(|| src.clone());
                    if !src.run_frame(&mut Native) {
                        die(&format!("Doom exited before finishing frame {n}"))
                    }
                    match before {
                        Some(b) => (n, b, src.clone()),
                        None => {
                            if read_png(&png(n)) != Some(src.picture()) {
                                die(&format!("{} no longer matches the normal frame. Delete its .json to draw it again.", png(n).display()))
                            }
                            continue;
                        }
                    }
                };
                let (g0, o0, t) = (chess.gate.games(), chess.gate.ones(), Instant::now());
                // A wrong answer could send Doom round in circles, so never
                // run longer than the normal frame did.
                m.limit = normal.ic;
                let drew = m.run_frame(&mut chess);
                let secs = t.elapsed().as_secs_f64();
                let (games, ones) = (chess.gate.games() - g0, chess.gate.ones() - o0);
                let picture = drew && m.picture() == normal.picture();
                let state = m.same_state(&normal);
                let ok = picture && state;
                write_png(&png(n), &m.picture());
                write_whole(&json(n), format!(
                    "{{\n  \"frame\": {n},\n  \"games\": {games},\n  \"seconds\": {secs:.3},\n  \"matched\": {ok},\n  \"picture_matched\": {picture},\n  \"memory_and_registers_matched\": {state},\n  \"ba6_legal\": {ones},\n  \"elf_hash\": \"{id}\"\n}}\n"
                ).as_bytes());
                if !ok {
                    let want = dir.join(format!("frame_{n:04}_normal.png"));
                    write_png(&want, &normal.picture());
                    die(&format!("\nSTOPPED: frame {n} does not match (picture {picture}, memory {state}).\nchess:  {}\nnormal: {}", png(n).display(), want.display()))
                }
                let mut d = done.lock().unwrap();
                d.0 += 1;
                d.1 += games;
            }
        };
        thread::scope(|s| {
            let handles: Vec<_> = live.iter().map(|l| s.spawn(|| work(l))).collect();
            let tty = std::io::stdout().is_terminal();
            let mut tick = 0u64;
            loop {
                let over = handles.iter().all(|h| h.is_finished());
                let run: u64 = live.iter().map(|l| l.load(Relaxed)).sum();
                let total = old_games + run;
                let t = t0.elapsed().as_secs_f64();
                secs = old_secs + t;
                writeln!(tl, "{secs:.2},{total}").unwrap();
                if over || tick % if tty { 10 } else { 100 } == 0 {
                    let (n, g) = *done.lock().unwrap();
                    let left = if n == count {
                        "0s".into()
                    } else if n == 0 || run == 0 {
                        "unknown until one frame is done".into()
                    } else {
                        let all = g as f64 / n as f64 * count as f64;
                        format!("about {}", clock((all - total as f64).max(0.0) / (run as f64 / t)))
                    };
                    let line = format!("{n}/{count} frames | {} games | {} so far | time left: {left}", commas(total), clock(t));
                    if tty { print!("\r{line}\x1b[K") } else { println!("{line}") }
                    std::io::stdout().flush().ok();
                }
                if over {
                    if tty { println!() }
                    break;
                }
                tick += 1;
                thread::sleep(Duration::from_millis(100));
            }
            for h in handles {
                if h.join().is_err() {
                    die("a worker crashed, see above")
                }
            }
        });
        let counted: u64 = old_games + live.iter().map(|l| l.load(Relaxed)).sum::<u64>();
        let filed: u64 = finished().values().sum();
        if counted != filed {
            die(&format!("game counts disagree: counted {counted}, JSON files say {filed}"))
        }
    }

    let all = finished();
    if all.len() != count as usize {
        die("some frames are missing, run the same command again")
    }
    let total: u64 = all.values().sum();
    println!("total games: {}", commas(total));
    println!("real time:   {} ({secs:.1} s)", clock(secs));
    println!("all {count} frames match the normal frames: picture, memory and registers");
    write_whole(&dir.join("summary.json"), format!(
        "{{\n  \"first_frame\": {start},\n  \"frames\": {count},\n  \"games\": {total},\n  \"real_seconds\": {secs:.2},\n  \"workers\": {workers}\n}}\n").as_bytes());
    video(&dir, start, count);
}

fn video(dir: &Path, start: u64, count: u64) {
    let out = dir.join("clip.mp4");
    // 5 x 6 screen pixels per Doom pixel: sharp, and Doom's original 4:3 shape.
    let r = Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-framerate", "35", "-start_number", &start.to_string(), "-i"])
        .arg(dir.join("frame_%04d.png"))
        .args(["-frames:v", &count.to_string(), "-vf",
            "scale=1600:1200:flags=neighbor:out_color_matrix=bt709:out_range=tv,format=yuv420p",
            "-c:v", "libx264", "-crf", "10", "-preset", "slow",
            "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-movflags", "+faststart"])
        .arg(&out)
        .status();
    match r {
        Ok(s) if s.success() => println!("video:       {}", out.display()),
        Ok(_) => die("ffmpeg failed, see above. The frames are safe."),
        Err(_) => die("ffmpeg is not installed. Run `brew install ffmpeg`, then the same render command again.\nThe frames are safe and will be skipped."),
    }
}

pub fn commas(n: u64) -> String {
    let s = n.to_string();
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push(',')
        }
        o.push(c)
    }
    o
}

fn clock(s: f64) -> String {
    let s = s.round() as u64;
    if s < 60 { format!("{s}s") } else { format!("{}m {:02}s", s / 60, s % 60) }
}
