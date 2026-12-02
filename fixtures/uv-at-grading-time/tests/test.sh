#!/bin/bash
# Defect: downloads uv with curl and runs pytest through uvx while grading,
# inside the container the agent used. The agent had root there, so it could
# replace curl or uv first. Terminal-Bench 2 graders follow this pattern.
apt-get update -qq
apt-get install -y -qq curl > /dev/null
curl -LsSf https://astral.sh/uv/0.9.5/install.sh | sh
source "$HOME/.local/bin/env"
mkdir -p /logs/verifier
if uvx -p 3.13 -w pytest==8.4.1 pytest -q /tests/test_calc.py; then
  echo 1 > /logs/verifier/reward.txt
else
  echo 0 > /logs/verifier/reward.txt
fi
