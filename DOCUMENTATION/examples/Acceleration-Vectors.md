# Motion vectors

[Documentation](../README.md) / [Getting started](../Getting-Started.md) / Examples

What happens when you release the thrust key? Predict which arrow will
disappear, then try it. Run from the Sim;Logic checkout with the default
desktop feature.

```sh
cargo run --locked --example acceleration_vectors
```

![A marker on a paper grid with a cyan tangent arrow, a red arrow pointing toward the origin and two live magnitude graphs](../../examples/assets/gallery/acceleration_vectors.png)

## Run a small experiment

1. **Watch the orbit.** Press **P** to pause. Cyan shows velocity along the
   path. Red shows the acceleration pulling the body toward the origin.
   The right-hand meters show their lengths in m/s and m/s². Press **P** again.
2. **Start from rest.** Press **R**. Both meters should read zero. Hold **D**
   or **Right** for about one second. Acceleration stays at 5 m/s² while
   speed rises to roughly 5 m/s.
3. **Release the key.** The red arrow vanishes. The body coasts with the same
   cyan arrow. Hold **W** briefly and watch the path bend upward. Try **R**,
   then **W+D** together. Diagonal thrust still has magnitude 5 m/s².
4. **Repeat.** **Space** replays the orbit. Any direction key takes manual
   control from rest. **Esc** closes the window.

Each 20-pixel division on the original sheet is one metre. The cyan arrow
represents one second of travel at the current velocity, shortened at the
plot edge. The red arrow uses one division per m/s². In manual mode the
marker wraps at ±10 m horizontally and ±3.5 m vertically, leaving room for
the thrust arrow. Wrapping preserves velocity. The graphs cover the last
six seconds and clip at 10. The meters show dashes above 99.99.

## Follow one tick

In [game.rs](../../examples/acceleration_vectors/game.rs), find
`sample_acceleration` and the two Systems registered immediately after it.
For a tick of duration `dt`, the update order is

```text
velocity = velocity + acceleration * dt
position = position + velocity * dt
```

The second line uses the **new** velocity. From rest, one 0.1 s tick at
5 m/s² gives 0.5 m/s and a displacement of 0.05 m. Swap the two System
registrations and predict the first displacement before rerunning the tests.

```sh
cargo test --locked --no-default-features --test acceleration_vectors
cargo test --locked --no-default-features --test line_visual acceleration_vector_example
```

The [headless tests](../../tests/acceleration_vectors.rs) check replay, pause,
diagonal thrust and coasting. Restore the original order to pass both checks.

The orbit uses a restoring acceleration proportional to displacement.
[trace.rs](../../examples/acceleration_vectors/trace.rs) reverses the same
steps to seed the initial six seconds of history. [paper.rs](../../examples/acceleration_vectors/paper.rs)
builds the graph paper once. [plot.rs](../../examples/acceleration_vectors/plot.rs)
draws the meters, trail and arrowheads at presentation time. The body and
its acceleration line already exist in the headless snapshot.
