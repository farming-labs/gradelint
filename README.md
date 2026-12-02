# gradelint

**Test that RL task graders can't be fooled.**

> [!WARNING]
> Early exploration. Nothing is checked yet. The CLI, report format, and checks may change before `1.0`.

An RL task is a folder: an instruction, a container, a reference solution, and a grader script that writes a reward. During training, the model does more of whatever earns reward. If the grader can be fooled, the model learns to fool it.

gradelint plays the cheater before the model does. It runs answers whose correct reward is already known through the task's own grader, and reports every grader that gives the wrong score.

```
answer fed to the grader     should get   if the grader disagrees
───────────────────────────  ──────────   ───────────────────────────
reference solution           1            the task can't be solved
do nothing                   0            the grader rewards nothing
known cheat                  0            the model will learn the cheat
```

## Install

```sh
cargo install --git https://github.com/farming-labs/gradelint
```

## What it does not do

gradelint does not train models, host tasks, or judge whether a task is worth training on. A clean report means none of its known cheats fooled the grader. It does not prove the grader is safe.

## License

MIT
