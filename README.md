# Doom, with chess games doing the maths

Doom is compiled for a simple RISC-V computer (rv32im) and this program emulates that computer. While chess mode is on, its adding, subtracting, comparing, shifting, logic, multiplying, dividing and memory addresses are worked out by playing real, legal chess games from the starting position. The few steps that aren't are listed under "What is NOT chess".

## The gate
1. e4 h6
2. Nf3 (input A = 0) or Ne2 (A = 1) ... h5
3. d4 (input B = 0) or d3 (B = 1) ... h4
4. Is Ba6 legal? Yes = 1, no = 0

The bishop only gets through if neither piece is in the way. That's a NOR gate, and every other logic gate can be built from NOR. One 32-bit add takes 288 games.

Every gate plays its game from the starting position and shakmaty checks every move with its full `is_legal` test. Nothing is looked up, cached, shared between games or skipped. Games are counted one by one as they are played.

## Run it
Needs Rust, ffmpeg and the free shareware `doom1.wad` (v1.9, 4,196,020 bytes) in this folder.

    brew install rustup ffmpeg
    rustup default stable
    export PATH="/opt/homebrew/opt/rustup/bin:$PATH"   # if `cargo` is not found
    cargo build --release

### Check it
    ./target/release/chessdoom test                              # normal maths, fast gate and original gate must all agree
    ./target/release/chessdoom demo.elf 400 1 native normal.ppm  # frame 400 the normal way
    ./target/release/chessdoom demo.elf 400 1 chess chess.ppm    # same frame with chess
    cmp normal.ppm chess.ppm                                     # no output = identical
    ./target/release/chessdoom bench                             # speed of the original and fast gates

Arguments: program, frame to start on, how many frames, mode, output picture. The mode is `native`, `chess`, or `reference` (chess with the original gate code). `warp.elf` starts on E1M1. `demo.elf` plays the built in demo. Starting frame 0 is not supported. Everything before the start frame runs normally.

### Draw a clip
    ./target/release/chessdoom preview demo.elf 400 1101 renders/look   # normal maths, for choosing a section
    caffeinate -i ./target/release/chessdoom render demo.elf 1030 35    # program, start frame, frames, [workers]

Workers default to the number of cores macOS calls "Performance" (10 on an M5 Pro). Plug the Mac in first. The files go in `renders/demo_1030_35/`:

- `frame_1030.png` and `frame_1030.json` for each frame: games, seconds, and whether it matched
- `timeline.csv`: seconds and games so far, read about 10 times a second during the render
- `summary.json` and `clip.mp4` (35 fps, 1600 x 1200, each Doom pixel is 5 x 6)

Stop it with Ctrl-C and run the same command to carry on. Finished frames are skipped. Games in half-finished frames are thrown away and not counted, but their time is.

If a frame does not match the normal one, the render stops and saves both pictures.

### Pages to film
    ./target/release/chessdoom serve                       # newest finished render
    ./target/release/chessdoom serve renders/demo_1030_35  # or choose one

Open http://localhost:8035 in a window at least 1080 x 860. It works offline.

| Key | |
|---|---|
| 1, 2, 3 | the gate, adding, drawing Doom |
| Space | play the view again |
| A, B | view 1: flip an input |
| Enter | view 2: add. Click a box to type (0 to 999). Press Enter or Esc before using 1, 2, 3 |

Views 1 and 2 ask the Rust program to play the real games, using the same gate function as the render. View 2 is slowed down. View 3's counter is sped up, and only shows counts that were really recorded in `timeline.csv`. The page and a render cannot run at the same time.

## What is NOT chess
Memory, reading each instruction, moving on to the next instruction, moving bits along inside shifts, and showing the picture.

These small calculations also use normal code:

- Divide by zero (the answer is fixed by the RISC-V rules)
- "Not equal" and "greater or equal" branches: chess does the comparison, normal code flips the answer
- Clearing the lowest bit of a jump address
- Multiply: choosing whether each row is added (chess does the adding)
- Divide: one OR, and choosing whether to keep each subtraction (chess does the subtracting)
- Signed multiply and divide: checking the signs, including one XOR
- Filling in the sign when loading a small number from memory
- Turning a memory address into a position in the emulator's memory

Say this in the pinned comment.

Each frame starts from a memory state reached the normal way, which is what lets workers draw different frames at once. After each chess frame the picture, all memory and all registers must equal the normal run, so the clip is the same as one long chess run. The byte for byte match is for the PNGs. The MP4 is compressed.

## Results
MacBook Pro, M5 Pro (5 Super + 10 Performance cores), 29 Dec 2026.

One core, plugged in, before and after run side by side:

| Demo, frame 400 | Games | Time | Same as normal Doom? |
|---|---|---|---|
| Original gate and build | 491,473,445 | 42.3 s | Yes, every pixel |
| Fast gate and build | 491,473,445 | 31.7 s (1.33x faster) | Yes, every pixel |

On battery the same two took 62.4 s and 47.3 s.

The speed-up is from turning the nine moves into shakmaty moves once instead of in every game, playing each game in place, and letting the compiler inline shakmaty's checks. The circuits are unchanged.

The clip, 10 workers:

| Demo, frames 1030 to 1064 | |
|---|---|
| Games | 20,605,059,450 |
| Real time | 3 min 15 s (194.7 s) |
| Frames that match (picture, memory, registers) | 35 of 35 |
| Fewest and most games in a frame | 544,789,407 and 696,357,739 |

Earlier, on one core of a cloud machine: frame 400 took 491,473,445 games and 132.8 s, and E1M1 frame 100 took 546,018,536 games and 149.2 s. Not tested on a Pi.

Doom engine: doomgeneric (GPL-2.0), https://github.com/ozkl/doomgeneric. Chess rules: shakmaty (GPL-3.0).
