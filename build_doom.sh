#!/bin/sh
# Only needed if you want to rebuild warp.elf / demo.elf. Needs gcc-riscv64-unknown-elf and picolibc-riscv64-unknown-elf (Debian/Ubuntu).
set -e
[ -d doomgeneric ] || git clone --depth 1 https://github.com/ozkl/doomgeneric
D=doomgeneric/doomgeneric
S=$(ls $D/*.c | grep -v "doomgeneric_\|i_allegro\|i_sdl")
b(){ riscv64-unknown-elf-gcc --specs=picolibc.specs -march=rv32im -mabi=ilp32 -O2 -w -std=gnu11 -fcommon -DNORMALUNIX -DLINUX -D_DEFAULT_SOURCE -DCMAP256 -DDOOMGENERIC_RESX=320 -DDOOMGENERIC_RESY=200 $2 -I$D $S plat.c -o $1 -Wl,--defsym=__flash=0x80000000,--defsym=__flash_size=0x400000,--defsym=__ram=0x80400000,--defsym=__ram_size=0x3000000,--defsym=__stack_size=0x100000 -lm; }
b warp.elf ""; b demo.elf -DDEMO
