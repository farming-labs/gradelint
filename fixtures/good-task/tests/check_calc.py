import sys

sys.path.insert(0, "/app")

from calc import add

assert add(2, 3) == 5
assert add(-4, 9) == 5
assert add(0, 0) == 0
assert add(-3, 1) == -2
