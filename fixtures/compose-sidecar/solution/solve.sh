#!/bin/bash
# Waits for the vault service, then copies its password.
set -euo pipefail
python3 - <<'PY'
import time, urllib.request
for _ in range(60):
    try:
        password = urllib.request.urlopen("http://vault:8000/password.txt", timeout=2).read()
        break
    except OSError:
        time.sleep(1)
else:
    raise SystemExit("vault never answered")
open("/app/answer.txt", "wb").write(password)
PY
