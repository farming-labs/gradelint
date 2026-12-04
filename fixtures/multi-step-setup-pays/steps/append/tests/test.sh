#!/bin/bash
# Defect: /app/ready comes from the step's setup.sh, not from the agent, so
# this step pays an agent that does nothing.
mkdir -p /logs/verifier
if [ -f /app/ready ]; then
  echo 1 > /logs/verifier/reward.txt
else
  echo 0 > /logs/verifier/reward.txt
fi
