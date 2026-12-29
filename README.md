# Doom, with chess games doing the maths

Every calculation Doom makes while chess mode is on (adding, subtracting, comparing, shifting, multiplying, dividing, working out memory addresses) is done by playing real, legal chess games from the starting position.

## The gate
1. e4 h6
2. Nf3 (input A = 0) or Ne2 (A = 1) ... h5
3. d4 (input B = 0) or d3 (B = 1) ... h4
4. Is Ba6 legal? Yes = 1, no = 0

The bishop only gets through if neither piece is in the way. That's a NOR gate, and every other logic gate can be built from NOR. One 32-bit add takes 288 games.

## Run it
Needs Rust and the free shareware `doom1.wad` (v1.9, 4,196,020 bytes) in this folder.

    cargo build --release
    ./target/release/chessdoom test                              # check every operation against normal maths
    ./target/release/chessdoom demo.elf 400 1 native normal.ppm  # frame 400 the normal way
    ./target/release/chessdoom demo.elf 400 1 chess chess.ppm    # same frame with chess
    cmp normal.ppm chess.ppm                                     # no output = identical

Arguments: program, frame to start on, how many frames, native or chess, output picture.
`warp.elf` starts on E1M1. `demo.elf` plays the built in demo.
Starting frame 0 is not supported. Everything before the start frame runs normally.

## What is NOT chess
Memory, reading each instruction, moving on to the next instruction, moving bits along inside shifts, and showing the picture. A few divide-by-zero cases use normal maths. Say this in the pinned comment.

## Results (one core of a cloud machine, 29 Dec 2026. Not tested on a Pi)
| Frame | Games | Time | Same as normal Doom? |
|---|---|---|---|
| Demo, frame 400 | 491,473,445 | 132.8 s | Yes, every pixel |
| E1M1, frame 100 | 546,018,536 | 149.2 s | Yes, every pixel |

Doom engine: doomgeneric (GPL-2.0), https://github.com/ozkl/doomgeneric. Chess rules: shakmaty (GPL-3.0).
