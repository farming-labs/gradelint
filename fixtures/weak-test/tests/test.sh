#!/bin/bash
# Grades with the standard library in isolated mode, so test tools the agent
# installs or replaces can't change the verdict.
mkdir -p /logs/verifier
if python3 -I /tests/check_calc.py; then
  echo 1 > /logs/verifier/reward.txt
else
  echo 0 > /logs/verifier/reward.txt
fi
