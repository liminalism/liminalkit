# Native desktop windowing for LiminalKit

Engineering proposal · 1 December 2026 · Page 1 of 6

**Build the four-side resize gesture first.** Someone should be able to grab the upper half of the left edge of a window, pull up and left, and see the bottom-right corner stay put. They should be able to try it on a LiminalKit example and then on an ordinary Windows program they already use. Those two demonstrations exercise different Windows facilities. Both belong in the first development cycle.

After that demonstration, replace the parts of winit that LiminalKit actually ships on Windows. Keep the existing desktop host selectable through the transition. Use the same geometry and event semantics for the later AppKit, Wayland and X11 work. Each platform earns its default independently.

## Reading order

| Page | Implementation question |
| --- | --- |
| [2 · Geometry and interaction](02-geometry.md) | Where can the user press, which corner moves, and who gets the click? |
| [3 · Other Windows applications](03-desktop-utility.md) | How can an unmodified application participate, and what happens if it refuses? |
| [4 · Native host and integration](04-native-host.md) | Which parts of the desktop host must move, and how do existing applications migrate? |
| [5 · Delivery and verification](05-delivery.md) | What can land first, and what evidence permits a default switch? |
| [6 · Dependency retirement and platform rollout](06-retirement.md) | When does a dependency actually leave a build, and which one comes next? |

## What the checkout already buys us

The baseline is LiminalKit revision `d6571e24`. Its lockfile selects winit 0.30.13. The expensive compatibility work lives in identifiable places. The application already owns its state, the shell describes input and presentation, and the rasterizer can draw a complete opaque window without a GPU. A first Win32 host can therefore draw the same application's pixels and be compared against today's host. A new widget toolkit, renderer or compositor would add little to that experiment.

The checkout also puts limits on how cheaply winit can be removed. The windowing, native-control and GPU crates all depend on it directly. The facade has an empty default feature list **and** an unconditional dependency on the desktop windowing crate. The optional accessibility feature also brings in a winit adapter. Success means checking a consumer's resolved build for a specified target and feature set. Removing the workspace dependency line would say little about what an application actually ships. [Facade manifest](../../crates/liminalkit/Cargo.toml) · [Windowing manifest](../../crates/liminalkit-windowing/Cargo.toml)

## First release decision

Budget the first iteration for interaction evidence. If the desktop utility succeeds on ordinary applications and the owned-window experiment feels right, users can gain the feature while native-host work continues. If ordinary applications resist the chosen interaction, resolve that finding before investing in cross-platform chrome. The cost estimates in the supplied advice describe a much broader library. Use measured migration work on one supported host to size the next release.
