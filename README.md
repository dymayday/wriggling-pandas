# wriggling-pandas

The project aims at improving my skills in Rust and in game dev just for fun.

- [wriggling-pandas](#wriggling-pandas)
    - [About](#about)
    - [Requirements](#requirements)
    - [Configuration](#configuration)
    - [Usage](#usage)
    - [TODO](#todo)

## About

The actual videogame is intended to be played by the A.I. engine ([fluffy-penguin](https://github.com/dymayday/fluffy-penguin)), an artificial neural network combined with a genetic algorithm.

## Requirements

- Rust compiler: See https://www.rust-lang.org or https://doc.rust-lang.org/book/second-edition/ch01-01-installation.html
- [Graphviz](http://www.graphviz.org/): used to export to SVG the rendered artificial neural networks.
- [Bevy](https://bevyengine.org/) is the game engine. On Linux it needs a few system packages, see [Bevy's Linux dependencies](https://github.com/bevyengine/bevy/blob/main/docs/linux_dependencies.md).
- C compiler: the gnu C compiler (`gcc` is usally available in your distro) will do just fine.

## Configuration

The window is resizable; the gameboard scales to fit it.

## Usage

Once cargo is installed on your system, just run:

```bash
cargo run --release
```

## TODO

- [ ] Add a visual indicator when a Panda get shot (a color blinking for example).
- [ ] Add the ability to load previous games from save files.
- [x] Add the ability to fastforward the game / evolution process.
