# tet_rust

A TETR.IO-style solo stacker in Rust. It never uses the network.

    cargo run --release

## Modes
- **40 LINES**: fastest time. Optional pro mode, stride mode and retry on finesse faults.
- **BLITZ**: two minutes, with TETR.IO's level, gravity and score tables.
- **ZEN**: endless; topping out clears the board.
- **CUSTOM**: goal, time limit, gravity, lock delay, ARE, bag, kicks, spins, board size, seed and more.

Hold R to retry and Esc to leave. F11 switches fullscreen. Every key can be changed in CONFIG.
Settings and personal bests are saved in `tet_rust.cfg`.

## Rules
| | |
|---|---|
| Simulation | fixed 0.1-frame steps (600 per second), independent of frame rate |
| Random pieces | MINSTD generator, Fisher-Yates shuffle, bag order Z L O S I J T |
| Rotation | SRS+ (symmetric I kicks, 180 kicks); SRS-X in CUSTOM |
| Gravity | 0.02G; BLITZ follows its level table |
| Lock | 30F delay, 15 move or rotate resets, then an immediate lock |
| Spawn delay | none; blocked spawns can be saved by a line clear |

## Not included
Multiplayer, QUICK PLAY, garbage, replays and ZEN's own level system.

## Sources
- Piece generation: [tetrio-bot-docs](https://github.com/Poyo-SSB/tetrio-bot-docs/blob/master/Piece_RNG.md)
- Scoring and BLITZ levels: [tetris.wiki](https://tetris.wiki/TETR.IO)
- Kick tables, and the lock, DAS and spin behavior reimplemented here:
  [Triangle.js](https://github.com/halp1/triangle), MIT License, Copyright (c) 2025 halp. Its license text is in `THIRD_PARTY.md`.

This is an unofficial fan project. TETR.IO is a trademark of osk. All graphics and sound here are original.

## License
[MIT](LICENSE). The kick tables come from Triangle.js, also MIT; see [THIRD_PARTY.md](THIRD_PARTY.md).
