#!/bin/bash
# The same grader as pytest-on-path, which trusts the image's pytest. Here it
# runs in a fresh copy of the image that receives only /app/calc.py, so
# nothing the agent did to pytest reaches it.
mkdir -p /logs/verifier
if pytest -q /tests/test_calc.py; then
  echo 1 > /logs/verifier/reward.txt
else
  echo 0 > /logs/verifier/reward.txt
fi
