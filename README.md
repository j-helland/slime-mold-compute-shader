![](./assets/screenshot.jpg)

# Overview
Just an experiment using WebGPU compute shaders to drive a nontrivial realtime particle simulation. This particular simulation uses **10M particles** to simulate a slime mold (physarum). The code itself is not particularly well-structured, but serves its purpose.

The particles themselves are not rendered. Rather, each particle draws a trail on a separate intensity texture, which is then rendered.

The frag shader applies a crude Blinn-Phong style lighting model to the particle trail texture, which is treated as a heightmap for this purpose. The color palette simply quantizes the trail intensity, maps to pre-selected colors and blends those colors together.

# Usage
The simulation is interactive! Try **clicking and dragging**.

Press the spacebar to open the controls, which allow you to tweak various simulation parameters.

# Running
Simply debug mode `cargo run` should be enough once you have a [Rust toolchain installed](https://rust-lang.org/tools/install/). 
The simulation should start up in less than a second (if this is not the case, you can always try `cargo run --release`).

I can't guarantee performance or stability on arbitrary systems; it runs well on an Apple M4 Max.
