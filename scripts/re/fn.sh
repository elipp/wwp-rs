#!/bin/sh
# usage: scripts/re/fn.sh [-f] [-c CASE] ADDR|NAME ... | -s TEXT ; a function of w2.exe: what is known of it, or its C. See py/fn.py
exec python3 -I "$(dirname "$0")/py/fn.py" "$@"
