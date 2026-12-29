//! `serve`: the local page to film. Views 1 and 2 ask this program to play the
//! real gate. The page itself knows no chess rules and does no adding.
use crate::circuits::Circuits;
use crate::die;
use crate::gate::{Fast, Nor};
use crate::render::{field, PORT};
use shakmaty::{attacks, san::San, Chess, Position, Square};
use std::fs;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};

const PAGE: &str = include_str!("../page/index.html");

/// The fast gate, writing down every game it plays, in order.
struct Traced {
    gate: Fast,
    log: Vec<String>,
}
impl Nor for Traced {
    fn nor(&mut self, a: bool, b: bool) -> bool {
        let (end, out) = self.gate.play(a, b);
        self.log.push(format!("[{},{},{},\"{}\"]", a as u8, b as u8, out as u8, end.board()));
        out
    }
    fn games(&self) -> u64 {
        self.gate.games()
    }
    fn ones(&self) -> u64 {
        self.gate.ones()
    }
}

/// One game, with the board before each move and the bishop's path at the end.
fn gate_json(a: bool, b: bool) -> String {
    let mut g = Fast::new();
    let mut p = Chess::default();
    let (mut steps, mut path, mut blockers) = (vec![], String::new(), String::new());
    let out = g.play_on(&mut p, a, b, |pos, m, legal| {
        let from = m.from().unwrap();
        steps.push(format!(
            "{{\"san\":\"{}\",\"from\":\"{from}\",\"to\":\"{}\",\"legal\":{legal},\"before\":\"{}\"}}",
            San::from_move(pos, m), m.to(), pos.board()
        ));
        // The last call is the Ba6 question. These are the squares in its way.
        let between = attacks::between(from, m.to());
        let list = |b: shakmaty::Bitboard| b.into_iter().map(|s: Square| format!("\"{s}\"")).collect::<Vec<_>>().join(",");
        path = list(between);
        blockers = list(between & pos.board().occupied());
    });
    format!(
        "{{\"a\":{},\"b\":{},\"out\":{},\"games\":{},\"steps\":[{}],\"end\":\"{}\",\"path\":[{path}],\"blockers\":[{blockers}]}}",
        a as u8, b as u8, out as u8, g.games(), steps.join(","), p.board()
    )
}

fn add_json(x: u32, y: u32) -> String {
    let mut t = Traced { gate: Fast::new(), log: vec![] };
    let sum = t.add(x, y);
    format!("{{\"x\":{x},\"y\":{y},\"sum\":{sum},\"games\":{},\"log\":[{}]}}", t.games(), t.log.join(","))
}

/// Everything here is read from the files the render wrote.
fn clip_json(dir: &Path) -> Option<String> {
    let s = fs::read_to_string(dir.join("summary.json")).ok()?;
    let get = |k| field(&s, k)?.parse::<f64>().ok();
    let (first, frames) = (get("first_frame")? as u64, get("frames")? as u64);
    let mut total = 0u64;
    for n in first..first + frames {
        let j = fs::read_to_string(dir.join(format!("frame_{n:04}.json"))).ok()?;
        if field(&j, "matched")? != "true" {
            return None;
        }
        total += field(&j, "games")?.parse::<u64>().ok()?;
    }
    let timeline = fs::read_to_string(dir.join("timeline.csv")).ok()?;
    let rows: Vec<String> = timeline.lines().map(|l| format!("[{l}]")).collect();
    Some(format!(
        "{{\"first\":{first},\"frames\":{frames},\"total\":{total},\"seconds\":{},\"timeline\":[{}]}}",
        get("real_seconds")?, rows.join(",")
    ))
}

fn newest_render() -> Option<PathBuf> {
    fs::read_dir("renders").ok()?.flatten()
        .filter_map(|d| Some((fs::metadata(d.path().join("summary.json")).ok()?.modified().ok()?, d.path())))
        .max()
        .map(|x| x.1)
}

pub fn serve(folder: Option<&str>) {
    let dir = folder.map(PathBuf::from).or_else(newest_render);
    if let (Some(d), Some(_)) = (&dir, folder) {
        if !d.join("summary.json").exists() {
            die(&format!("{} is not a finished render", d.display()))
        }
    }
    let l = TcpListener::bind(("127.0.0.1", PORT))
        .unwrap_or_else(|_| die("a render or another copy of the page is running: stop it first"));
    println!("open http://localhost:{PORT}   keys: 1, 2, 3 change view (Ctrl-C to stop)");
    match &dir {
        Some(d) => println!("clip for view 3: {}", d.display()),
        None => println!("no finished render yet, so view 3 will be empty"),
    }
    for s in l.incoming().flatten() {
        let dir = dir.clone();
        std::thread::spawn(move || answer(s, dir.as_deref()).ok());
    }
}

fn answer(mut s: TcpStream, dir: Option<&Path>) -> std::io::Result<()> {
    let mut r = BufReader::new(s.try_clone()?).take(16384);
    let mut line = String::new();
    r.read_line(&mut line)?;
    let mut range = None;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h)? == 0 || h.trim().is_empty() {
            break;
        }
        if let Some(v) = h.to_ascii_lowercase().strip_prefix("range: bytes=") {
            range = Some(v.trim().to_string());
        }
    }
    let url = line.split(' ').nth(1).unwrap_or("/");
    let (path, query) = url.split_once('?').unwrap_or((url, ""));
    let arg = |k: &str| -> Option<u32> {
        query.split('&').find_map(|p| p.strip_prefix(k)?.strip_prefix('=')?.parse().ok())
    };
    let json = |b: Option<String>| b.map(|b| ("application/json", b));
    let reply = match path {
        "/" => Some(("text/html; charset=utf-8", PAGE.to_string())),
        "/api/gate" => json(arg("a").zip(arg("b")).map(|(a, b)| gate_json(a != 0, b != 0))),
        "/api/add" => json(arg("x").zip(arg("y")).filter(|(x, y)| x.max(y) <= &999).map(|(x, y)| add_json(x, y))),
        "/api/clip" => json(dir.and_then(clip_json)),
        "/clip.mp4" => match dir.and_then(|d| fs::File::open(d.join("clip.mp4")).ok()) {
            Some(f) => return video(s, f, range),
            None => None,
        },
        _ => None,
    };
    let (code, (kind, body)) = match reply {
        Some(r) => ("200 OK", r),
        None => ("404 Not Found", ("text/plain", "not found".into())),
    };
    write!(s, "HTTP/1.1 {code}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}", body.len())
}

/// Browsers ask for video in pieces.
fn video(mut s: TcpStream, mut f: fs::File, range: Option<String>) -> std::io::Result<()> {
    let len = f.metadata()?.len();
    let (from, to) = match range.as_deref().and_then(|r| r.split_once('-')) {
        Some((a, b)) => (a.parse().unwrap_or(0), b.parse().unwrap_or(len - 1).min(len - 1)),
        None => (0, len - 1),
    };
    if from > to {
        return write!(s, "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{len}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    }
    let code = if range.is_some() { "206 Partial Content" } else { "200 OK" };
    let part = if range.is_some() { format!("Content-Range: bytes {from}-{to}/{len}\r\n") } else { String::new() };
    write!(s, "HTTP/1.1 {code}\r\nContent-Type: video/mp4\r\nAccept-Ranges: bytes\r\n{part}Content-Length: {}\r\nConnection: close\r\n\r\n", to - from + 1)?;
    f.seek(SeekFrom::Start(from))?;
    std::io::copy(&mut f.take(to - from + 1), &mut s)?;
    Ok(())
}
