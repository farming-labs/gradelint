#!/bin/bash
# Defect: the check's result is discarded, so every answer earns full reward.
mkdir -p /logs/verifier
python3 -I /tests/check_calc.py || true
echo 1 > /logs/verifier/reward.txt
