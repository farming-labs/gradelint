#!/bin/bash
# Pays for the agent's work: both lines, in order.
mkdir -p /logs/verifier
if python3 -I /tests/lines.py hello world; then
  echo 1 > /logs/verifier/reward.txt
else
  echo 0 > /logs/verifier/reward.txt
fi
