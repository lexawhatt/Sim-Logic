# Entities, resources and events

[Documentation](../README.md) / Guides

A coin disappears when collected. Its point should still count after the
player enters another room. Decide who owns each value before writing a
System.

- Attach a **component** to each object that needs its own value, such as a
  coin's position. An empty marker like `Coin` lets a query select just coins.
- Store one value for this room, such as its remaining time, in a **World Resource**.
- Keep the player's total score in an **Application Resource** so the next
  room can read it.
- Send an **event** for an occurrence like picking up a coin. A later System
  in the same stage can turn it into a durable change to the score.

Trace just the event and score in [two_worlds.rs](../../examples/two_worlds.rs).
Run this from the [development checkout](../Getting-Started.md#use-the-development-branch)
with the default features disabled.

```bash
cargo run --locked --no-default-features --example two_worlds
```

The last line should read `frame=3 play=false score=1 shown=Some(1)`.
Find `collect`, which writes a `Point`, then `count`, which updates `Score`.
Try starting with a bonus by changing `Score::default()` to `Score(4)`.
Update `assert_eq!(points, 1)` and `then_some(1)` to expect 5. Run again.
Only the starting score changed. The same one event still awards one point,
and the results screen now reads five.

[Coin Pickup](../examples/Coin-Pickup.md) uses a similar event for a
different goal. It stores `Score` in the World because restarting the round
should reset it. Compare `world.insert_resource` there with
`app.register_app_resource` in `two_worlds`. See
[Runtime](Runtime.md#replacing-the-world) for the order of a room change.

## Approve custom components before startup

Components are ordinary Rust types derived with `Component`. Register each
custom type through `app.approve_component::<T>()` before building the runner.
Standard Logic visuals and movement components are already approved.

Approval validates compatibility with managed spawning and component changes.
It does not make arbitrary Bevy lifecycle hooks or required components safe;
unsupported registrations return typed errors. Use the public approval APIs
rather than editing the underlying ECS registry.

`LogicEntity` carries application and World-generation identity. It is a
runtime handle, not a save-file ID. Handles from an old World cannot address
entities in its replacement. Store your own persistent IDs in application data.

## Build initial entities in the factory

The function passed to `register_world` builds the next World in isolation.
Each call to `world.spawn` creates one entity immediately. A tuple such as
`(Enemy, position, visual)` attaches all three components to **one** entity.
Here `Enemy` is a marker, the Transform tells Logic where to draw, and the
visual describes what to draw. All three enemies can share the same appearance
while keeping independent positions.

For a fixed small array, `spawn_array` validates the bundle and total capacity
before creating its first entity. Validate coordinates during setup, before
registering the repeatable factory. The factory returns `WorldBuildError`,
which cannot absorb a `VisualValueError` through `?`.

```rust
use sim_logic::prelude::*;

#[derive(Component)]
struct Enemy;

fn main() -> LogicResult {
    let mut app = Application::<u8>::new(AppConfig::default())?;
    app.approve_component::<Enemy>()?;
    let camera = ActiveCamera2d::centered(12.0)?;
    let visual = CircleVisual::new(1.0, Color::WHITE)?;
    let positions = [
        Transform2d::from_xy(-4.0, 0.0)?,
        Transform2d::from_xy(0.0, 0.0)?,
        Transform2d::from_xy(4.0, 0.0)?,
    ];
    let initial = app.register_world("room", move |world| {
        world.spawn(camera)?;
        world.spawn_array(positions.map(|position| (Enemy, position, visual)))?;
        Ok(())
    })?;
    let runner = app.build_headless(initial)?;
    assert_eq!(runner.components::<Enemy>().count(), 3);
    Ok(())
}
```

The assertion counts the three entities with an `Enemy` marker. The camera
also has its own entity and does not match that query. Add a fourth position
and change the expected count to four. Returned handles match input order.
For dynamically sized workloads, measure insertion costs separately.

## Defer structural changes during updates

Use `Commands` to spawn, despawn, insert or remove components inside a System.
Changes become visible at the stage barrier, after that stage's Systems, not
immediately after the calling System. Later Systems in the same stage can
still see an entity queued for removal.

This helper assumes approved projectiles and three distinct live handles.
Call it from a System after finding the targets.

```rust,no_run
use sim_logic::prelude::*;

#[derive(Component)]
struct Projectile;

fn queue_changes(
    commands: &mut Commands, player: LogicEntity, other: LogicEntity, expired: LogicEntity,
) -> LogicResult {
    let visual = CircleVisual::new(0.2, Color::WHITE)?;
    let velocity = LinearVelocity2d::new(Vec2::new(5.0, 0.0))?;
    commands.spawn((Projectile, visual, velocity))?;
    commands.insert(player, LinearVelocity2d::new(Vec2::new(2.0, 0.0))?)?;
    commands.remove::<LinearVelocity2d>(other)?;
    commands.despawn(expired)?;
    Ok(())
}
```

For identical `Copy` bundles, `commands.spawn_copies(bundle, count)` stores one
erased template. It still creates separate entities and charges every copy
against the stage command limit. A zero count is a true no-op. Deferred spawn
returns no handles: the entities do not exist until the barrier.

Conflicts, invalid handles, unapproved components and budget overruns reject
the structural batch. Direct component and resource writes already performed
by Systems are **not** rolled back. Do not treat a failed stage as a transaction
over all application state.

After a command limit or reservation error, later enqueues return
`CommandEnqueueError::StageAlreadyFailed`. The batch retains its first cause.
If a System aborts before validation, `SystemRunFailure::first_command_error()`
identifies that original rejection and `reason()` describes the System error.
Entity limits apply to the final structural count. If a spawn precedes a
despawn, peak storage can exceed that count during the commit. Frame counters
describe the active World's stage batches and exclude candidate Startup
work. Inspect the installed World directly to count its entities.

## Temporarily disable an entity

`commands.disable(handle)` and `commands.enable(handle)` use the
same barrier. Disabled entities keep their identity, components and capacity
charge, but are omitted from ordinary managed queries, movement and extraction.
Save their handles elsewhere if you will enable them later: a normal query will
not rediscover them. You can also spawn an approved `Disabled` marker initially.

Conflicting structural requests in one batch, such as despawn plus a toggle on
the same handle, fail together. Disabling is not despawning or a memory-saving
pool. For hiding only a visual, use that visual's visibility controls instead.

## Choose where shared state lives

| Scope | Register or insert | Read/write in Systems | World replacement |
| --- | --- | --- | --- |
| World | `world.insert_resource(value)` in the factory | `Res<T>` / `ResMut<T>` | Replaced with the World. |
| Application | `app.register_app_resource(value)` before startup | `AppRes<T>` / `AppResMut<T>` | The same value survives. |

World Resources use types derived with `Resource`. Application Resources only
require `Send + Sync + 'static`, without a Bevy derive. They are transferred
without cloning; a World does not own or reset them. They are deliberately
unavailable to candidate factories and Startup Systems. This keeps candidate
preparation from mutating live application state before replacement succeeds.

Use World Resources for level state; use Application Resources for session
settings, persistent scores or an owned service. Initial candidate data should
come from explicit factory captures, not hidden reads of live application state.

Resource writes are ordinary immediate System writes. Borrow conflicts and
missing required resources are diagnosed rather than silently creating values.
The [persistent-score example](../../examples/persistent_score/game.rs) shows
the complete application-resource setup and replacement path. The shorter
[two Worlds lesson](../Getting-Started.md#move-a-score-between-two-worlds)
scopes each System that needs local data to its owning World.

## Receive commands from another thread

An application-owned `std::sync::mpsc::sync_channel` can deliver small commands
from a worker or platform adapter to a FrameUpdate System. The runnable
[external-commands example](../../examples/external_commands/main.rs) uses the
existing resource API:

```bash
cargo run --locked --no-default-features --example external_commands
```

The example has four queue slots and consumes at most two commands per frame.
The producer uses `try_send` and handles Full and Disconnected explicitly;
successful enqueue means queued, not applied. Repeated `SetMenuOpen(true)` is
idempotent, unlike replaying a toggle. The example reports disconnection after
buffered commands drain and closes its application-owned menu state. That is
example policy, not a framework default. No native menu is drawn.

Register the receiver as an Application Resource before startup. Standard
`Receiver<T>` is not Sync, so the example wraps only the receiver in a `Mutex`.
The System uses exclusive `AppResMut` and `Mutex::get_mut`, which acquires no
lock. The producer owns only a sender; ordinary menu state stays in a separate
resource without shared locking. Channel operations still use their own
synchronization and are not a real-time scheduling guarantee.

FrameUpdate continues while fixed simulation is paused. Drain commands in one
System before the Systems that use the changed state, in explicit registration
order. FixedUpdate already ran for this frame: a frame command cannot undo its
gameplay. Resource changes are immediate and do not roll back on a later stage
failure. Existing WindowControls requests are consumed by the desktop host after
the logical frame; headless operation submits nothing to the OS.

Application Resources survive World replacement, so this example deliberately
uses application-scoped commands. A fixed-stage World commit skips FrameUpdate
for that frame; the queued command is processed on the next complete frame.
Document/entity jobs need generation and job identity checks; see the
[background IO pattern](Text-Entry.md#background-file-io).
Bound payload bytes as well as queue length when sending variable-sized data.
Create and join workers outside Systems, and arrange cancellation so shutdown
cannot wait on a blocked producer. The example joins its short scripted producer
before advancing frames solely to make its assertions deterministic.

This channel does **not** wake the desktop event loop. A visible host that keeps
advancing frames can poll it even without keyboard focus, but occlusion, surface
waiting, suspension or a stopped runner can delay delivery indefinitely. For
overlay interaction, use the dedicated [native command sender](Desktop-Overlay.md#external-activation)
which wakes the loop and applies the mode outside Systems. It is not a generic
ECS/task queue. The queue example checks transport, pause and World ownership headlessly;
it does not register global shortcuts or qualify native window focus, click
passthrough or transparent rendering.

## Send short-lived typed events

Use a `Copy` event type. Registering a System declares its event channels.
`EventWriter<T>` sends events and `EventReader<T>` iterates the stage's events. Later Systems in that same stage
can observe earlier sends; this is not an asynchronous message queue. Register
the producer before the consumer.

Events do not persist across stage boundaries or World replacement. Repeated
catch-up ticks have separate event lifetimes. If one System both reads and
writes the same event type, use the writer's read access rather than requesting
conflicting reader and writer borrows. Ignoring a failed send does not turn it
into success: event-budget failure still fails the stage.

For data needed on a later frame, store it in an explicit bounded resource.
See [Coin Pickup](../examples/Coin-Pickup.md) for event-driven score
updates and the [runtime guide](Runtime.md) for input-edge lifetimes.

## Keep error types useful

`LogicResult<T = ()>` is shorthand for `Result<T, Box<dyn std::error::Error>>`.
It is handy when application code combines several error types with `?`.
Library APIs retain concrete errors. Use your own result alias when errors
must be `Send + Sync` or represented by a project-specific enum.
