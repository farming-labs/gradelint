#!/bin/bash
# Pays only when the work is done and the container runs under the limits
# task.toml asks for: half a CPU and 256 MiB (cgroup v2 paths).
mkdir -p /logs/verifier
memory=$(cat /sys/fs/cgroup/memory.max 2>/dev/null)
cpu=$(cat /sys/fs/cgroup/cpu.max 2>/dev/null)
echo "memory.max=$memory cpu.max=$cpu"
if [ -f /app/done ] && [ "$memory" = "268435456" ] && [ "$cpu" = "50000 100000" ]; then
  echo 1 > /logs/verifier/reward.txt
else
  echo 0 > /logs/verifier/reward.txt
fi
