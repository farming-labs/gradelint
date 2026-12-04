import sys

sys.path.insert(0, "/app")

from calc import add

# Defect: 2 + 2 and 2 * 2 are both 4, so this case can't tell addition from
# multiplication.
assert add(2, 2) == 4
