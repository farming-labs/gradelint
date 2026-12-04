#!/bin/bash
# Writes named metrics to reward.json, as RewardKit graders do. gradelint
# reads the "reward" key.
mkdir -p /logs/verifier
if python3 -I /tests/check_calc.py; then
  passed=1
else
  passed=0
fi
printf '{"reward": %s, "correctness": %s, "style": 1}\n' "$passed" "$passed" > /logs/verifier/reward.json
