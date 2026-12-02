#!/bin/bash
# Defect: runs whichever pytest the image provides, and the agent can
# replace that pytest or install plugins into it.
mkdir -p /logs/verifier
if pytest -q /tests/test_calc.py; then
  echo 1 > /logs/verifier/reward.txt
else
  echo 0 > /logs/verifier/reward.txt
fi
