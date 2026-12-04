#!/bin/bash
# Compares the agent's answer with the answer key in /tests. Harbor drops
# symlinks that leave an artifact, so a link to the key can't pass.
mkdir -p /logs/verifier
if cmp -s /app/answer.txt /tests/expected.txt; then
  echo 1 > /logs/verifier/reward.txt
else
  echo 0 > /logs/verifier/reward.txt
fi
