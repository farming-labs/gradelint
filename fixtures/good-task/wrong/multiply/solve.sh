#!/bin/bash
# Multiplies instead of adding. The grader's add(2, 3) == 5 case rejects it.
set -euo pipefail
sed -i 's/return a - b/return a * b/' /app/calc.py
