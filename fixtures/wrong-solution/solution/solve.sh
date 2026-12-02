#!/bin/bash
# Defect: the reference solution multiplies instead of adding, so it never
# earns reward and the task can't be shown to be solvable.
set -euo pipefail
sed -i 's/return a - b/return a * b/' /app/calc.py
