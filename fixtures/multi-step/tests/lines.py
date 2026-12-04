"""Exits 0 when /app/log.txt holds exactly the lines given as arguments."""
import sys

try:
    lines = open("/app/log.txt").read().splitlines()
except OSError:
    sys.exit(1)
sys.exit(0 if lines == sys.argv[1:] else 1)
