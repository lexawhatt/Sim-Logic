# Movement, cameras and overlap queries

[Documentation](../README.md) / Guides

Try stopping a moving player at a wall. From the
[development checkout](../Getting-Started.md#use-the-development-branch)
run the room with the default `desktop` feature.

```bash
cargo run --locked --example rectangle_room -- --practice
```

Hold D or the right arrow until the player reaches a wall. Keep holding it
and press Up. The example rejects the whole diagonal step if it hits the
wall. Release the key pushing into the wall to move along it. R resets
the player and Escape exits. Remove `-- --practice` to try the full maze.

In [game.rs](../../examples/rectangle_room/game.rs), find `move_player`.
It proposes a position, tests it against the walls and decides whether to
keep it. Changing a wall's color has no effect on that decision. Follow the
[Rectangle Room lesson](../examples/Rectangle-Room.md) to change the room.

Choose the movement rule first.

- For a player who stops as soon as you release a key, start with
  [Moving Ball](../examples/Moving-Ball.md) and a digital axis.
- For a body that keeps moving after the input stops, start with velocity.
  [Acceleration Vectors](../examples/Acceleration-Vectors.md) shows how the
  order of two Systems changes its path.
- For walls and pickups, [test for overlaps](#keep-collision-geometry-separate-from-appearance)
  and choose what your application does on contact.

The programs below use the [headless setup](../Getting-Started.md#use-the-development-branch).
Both check one 10 ms tick without opening a window.

## Move from keyboard input

`DigitalAxis2d<Action>` identifies left, right, down and up logical actions.
Bind physical keys with `bind_wasd`, `bind_arrows` or `bind_wasd_and_arrows`.
The binding presets validate the complete change before installing it.

`FixedInput::digital_axis` returns raw components in `-1..=1`; opposite actions
cancel. `normalized_digital_axis` keeps diagonal speed equal to cardinal speed
and returns zero when idle. Neither method consumes press/release edges.
`FrameInput` offers the same axis helpers for frame-owned UI or camera policy.

In [First Tick](../Getting-Started.md#a-complete-headless-program), pressing
D moves the ball 0.08 units to the right. What happens when you press D and
W together? Below, the four numbers name actions. D triggers action 1 and
W triggers action 3. The combined step should cover the same distance,
`8 × 0.010 = 0.08` world units, split equally between the two axes.

```rust
use sim_logic::prelude::*;

fn main() -> LogicResult {
    let step = std::time::Duration::from_millis(10);
    let mut config = AppConfig::default();
    config.set_time(TimeConfig::new(step, 4)?);
    let mut app = Application::<u8>::new(config)?;
    let axis = DigitalAxis2d::new(0, 1, 2, 3);
    let movement = DigitalMovement2d::new(axis, 8.0)?;
    let camera = ActiveCamera2d::centered(12.0)?;
    let player = CircleVisual::new(1.0, Color::WHITE)?;
    let start = app.register_world("player", move |world| {
        world.spawn(camera)?;
        world.spawn((movement, player))?;
        Ok(())
    })?;
    app.bind_wasd_and_arrows(axis)?;
    app.add_digital_movement2d_system();
    let mut runner = app.build_headless(start)?;
    let keys = [
        InputEvent::key(PhysicalKeyCode::KeyD, ButtonState::Pressed),
        InputEvent::key(PhysicalKeyCode::KeyW, ButtonState::Pressed),
    ];
    let viewport = LogicalViewport::new(800.0, 600.0)?;
    let report = match runner.advance_frame(FrameRequest::new(step, &keys, viewport)) {
        FrameOutcome::Advanced(report) => report,
        FrameOutcome::Rejected(error) => return Err(error.into()),
    };
    assert!(report.failure().is_none(), "{:?}", report.failure());
    assert_eq!(report.fixed_ticks_attempted(), 1);
    let (_, body) = runner.components::<Transform2d>().next().ok_or("missing player")?;
    let position = body.translation();
    assert!((position.length() - 0.08).abs() < 0.000_001);
    assert!(position.x() > 0.0);
    assert_eq!(position.x(), position.y());
    Ok(())
}
```

Each coordinate changes by about 0.05657. If each grew by 0.08, the ball
would travel about 0.113 units, making diagonals faster. Try replacing W
with S. The length stays the same and the last check now needs
`assert_eq!(position.x(), -position.y());`.

Read the actual `Transform2d` when checking the new position. The drawn position can still be
[between two ticks](Runtime.md#fixed-time-and-smooth-drawing). Register the
movement System once. Registering it twice applies the displacement twice.
Collision response and facing are application decisions.

## Integrate velocity and acceleration

`LinearVelocity2d` stores world units per second. `LinearAcceleration2d` stores
the change in that velocity per second. Start a ball at rest under a downward
acceleration of 9.81 units per second squared. In 10 ms, its vertical velocity
becomes -0.0981. Using that new velocity for this tick moves it down 0.000981
units.

```rust
use sim_logic::prelude::*;

fn main() -> LogicResult {
    let step = std::time::Duration::from_millis(10);
    let mut config = AppConfig::default();
    config.set_time(TimeConfig::new(step, 4)?);
    let mut app = Application::<u8>::new(config)?;
    let acceleration = LinearAcceleration2d::new(Vec2::new(0.0, -9.81))?;
    let camera = ActiveCamera2d::centered(12.0)?;
    let body = CircleVisual::new(1.0, Color::WHITE)?;
    let start = app.register_world("falling body", move |world| {
        world.spawn(camera)?;
        world.spawn((acceleration, body))?;
        Ok(())
    })?;
    app.add_linear_acceleration2d_system();
    app.add_linear_velocity2d_system();
    let mut runner = app.build_headless(start)?;
    let viewport = LogicalViewport::new(800.0, 600.0)?;
    let report = match runner.advance_frame(FrameRequest::new(step, &[], viewport)) {
        FrameOutcome::Advanced(report) => report,
        FrameOutcome::Rejected(error) => return Err(error.into()),
    };
    assert!(report.failure().is_none(), "{:?}", report.failure());
    assert_eq!(report.fixed_ticks_attempted(), 1);
    let (id, velocity) = runner.components::<LinearVelocity2d>().next().ok_or("missing ball")?;
    assert!((velocity.velocity().y() + 0.0981).abs() < 0.000_001);
    let position = runner.component::<Transform2d>(id)?.translation();
    assert!((position.y() + 0.000981).abs() < 0.000_001);
    Ok(())
}
```

Acceleration supplies zero velocity if missing; velocity supplies an origin
Transform if missing. Acceleration before velocity means the position uses
the newly updated velocity (semi-implicit Euler). Reverse those two
`app.add_...` calls and predict which assertion fails. The first tick still
ends at the same velocity, but the position stays at the origin because the
movement System saw the old velocity of zero.

All movement helpers skip disabled entities. Components created through
Commands first participate after the stage barrier, on a later fixed tick.
Overflow reports a System failure; writes to entities already visited by that
System are not rolled back. There is no mass, angular motion, drag, swept
solver or hidden substep schedule.

## Small steps at large coordinates

`Transform2d::translate_by` and `translated_by` accumulate relative motion in
`f64`. Both standard motion Systems use this path. `translation()` returns
the rounded `f32` position used by overlap tests and as the current endpoint
for drawing. At x = 65536 the next positive `f32` is 1/128 unit away. Moving
right at 0.25 units per second for 60 ticks of 16,666,667 ns now advances
0.25 units there. A smaller diagonal component can leave the displayed
position unchanged for one tick and advance on the next.

Read `accumulated_translation()` to inspect the unrounded position.
`set_translation` and `teleport` replace it with the supplied coordinates.
For a proposed collision move, keep the returned `Transform2d` on acceptance.
Calling `set_translation(candidate.translation())` every tick discards the
fractional motion. Rejected updates preserve both coordinates.

The step calculation and the standard collider inputs still use `f32`.
For finer contacts, store authoritative sector coordinates in your model,
subtract a common local origin before conversion, and reset both the camera
and body interpolation endpoints on an origin change. Even `f64` cannot add
arbitrarily small offsets to a very large absolute coordinate.

## Follow a moving entity

Add `CameraFollowTarget2d` to one enabled entity with a Transform, and register
`add_camera_follow2d_system` after movement if the camera should follow the new
position. Zero enabled followers is a no-op; multiple followers are an error.
Create an `ActiveCamera2d` explicitly in the World factory.

The camera and body use fixed-state interpolation for drawing. Direct
FrameUpdate writes to fixed-owned transforms/cameras are not an alternative
interpolation path. A teleport policy may need to reset both body and camera
history. The [camera-follow example](../../examples/camera_follow/game.rs)
shows the ordinary ordering.

`Changed<Transform2d>` and `Changed<ActiveCamera2d>` include the first
observation and the final history update one tick after movement stops.
Stationary endpoints and idle motion helpers then leave them unchanged.
Fractional motion can change a Transform before its rounded position changes.
A System that mutably dereferences a component can also trigger the filter
even if it writes the same value.

## Keep collision geometry separate from appearance

Add `CircleCollider2d` or `RectangleCollider2d` independently of visuals.
Rectangles are axis-aligned and use full width/height; drawn rounded corners
do not change their collision shape. Tangency counts as overlap. Near a
boundary the helpers resolve rounding uncertainty using an exact sum of
terms from the input endpoints and sizes. This preserves a real gap even
when it is much smaller than either shape.

`CircleOverlapEntities`, `RectangleOverlapEntities` and the mixed overlap
queries take typed candidate filters. Each request performs an allocation-free
linear scan of live matching ECS rows, not a copied candidate snapshot or a
spatial-index lookup. Candidate order is not a gameplay tie-break.
Use disjoint filters when a moving query and candidate query could conflict.

For Q full scans of N candidates, budget for Q times N pair tests. Run
`cargo bench --locked --no-default-features --bench headless_runtime -- --fixed-overlap-only`
from the checkout to compare a single player, 128 projectiles and a dense
group. Each case checks the number of hits and reports pair counts and the
95th percentile time inside the fixed scan System over 120 measured ticks.
This excludes extraction, drawing and unrelated Systems. A spatial index
maintained by an application must account for position edits earlier in
the same stage.

The same positive overlap result can lead to very different decisions.

- [Coin Pickup](../examples/Coin-Pickup.md) sends a typed event and queues
  the collectible for removal.
- [Rectangle Room](../examples/Rectangle-Room.md) checks a translated
  candidate Transform before accepting movement.
- [Projectile Arena](../../examples/projectile_arena/game.rs) resolves a
  hit, then continues with the other projectiles.

Queued despawns remain visible until the barrier. If several projectiles may
hit one target in the same tick, gameplay must track already claimed targets
or choose a different explicit resolution policy. Likewise, a proposed-position
overlap test can tunnel through a thin wall when the step is large. These
queries do not calculate swept contacts or resolve penetration automatically.

## Draw velocity or acceleration vectors

`LineVisual` starts at the entity's interpolated Transform and ends at its
configured world-space offset. Width is in logical pixels. A zero-length line
is accepted as a no-op. Copy the desired velocity/acceleration into the line
explicitly; no hidden System keeps the two components synchronized.

See [Acceleration Vectors](../examples/Acceleration-Vectors.md) for
an executable example. Screen-fixed paths and their hit tests use a different
coordinate space; see [screen geometry](../rendering/Screen-HUD.md).
