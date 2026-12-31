#!/bin/sh
# usage: scripts/re/asm.sh [-l] 00492270 [ADDR+LEN ...] ; disassembly of w2.exe (-l: Landgen.exe), for what fn.sh loses (float arguments)
exec env -u UV_PROJECT -u UV_PROJECT_ENVIRONMENT uv run -q --no-project --with capstone "$(dirname "$0")/py/x86.py" "$@"
