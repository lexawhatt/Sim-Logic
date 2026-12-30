//! Sun Court. Read move_player first. The artwork lives in scenery.rs.
#[path = "scenery.rs"]
mod scenery;

use sim_logic::prelude::*;

const PLAYER_SPEED: f32 = 8.0;
const PLAYER_RADIUS: f32 = 0.5;
const GOAL_RADIUS: f32 = 0.65;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlayerAction {
    Up,
    Down,
    Left,
    Right,
    Restart,
    Exit,
}

const MOVEMENT: DigitalAxis2d<PlayerAction> = DigitalAxis2d::new(
    PlayerAction::Left,
    PlayerAction::Right,
    PlayerAction::Down,
    PlayerAction::Up,
);

#[derive(Component)]
pub struct Player;

#[derive(Component)]
pub struct Wall;

#[derive(Resource)]
pub struct Round {
    start: Vec2,
    goal: Option<Vec2>,
    pub won: bool,
}

// The filters make the mutable player and read-only walls disjoint.
type PlayerBody<'world, 'state> = Single<
    'world,
    'state,
    (
        LogicEntityRef,
        &'static mut Transform2d,
        &'static CircleCollider2d,
    ),
    (With<Player>, Without<Wall>),
>;
type Walls<'world, 'state> =
    RectangleOverlapEntities<'world, 'state, (With<Wall>, Without<Player>)>;

fn move_player(
    input: FixedInput<PlayerAction>,
    time: FixedTime,
    player: PlayerBody,
    walls: Walls,
    mut round: ResMut<Round>,
) -> LogicResult {
    let (entity, mut transform, collider) = player.into_inner();
    if input.has_press_occurrence(PlayerAction::Restart) {
        transform.teleport(round.start)?;
        round.won = false;
        return Ok(());
    }
    let direction = input.normalized_digital_axis(MOVEMENT);
    if round.won || direction == Vec2::ZERO {
        return Ok(());
    }

    // Try the entire step on a copy. A blocked diagonal keeps both coordinates.
    let step = direction * (PLAYER_SPEED * time.seconds_f32());
    let proposed = transform.translated_by(step)?;
    if walls.has_overlap_with_circle(entity.handle(), &proposed, collider)? {
        return Ok(());
    }
    *transform = proposed;
    if let Some(goal) = round.goal {
        round.won = (transform.translation() - goal).length() <= GOAL_RADIUS;
    }
    Ok(())
}

fn exit(input: FrameInput<PlayerAction>, mut commands: Commands) -> LogicResult {
    if input.has_press_occurrence(PlayerAction::Exit) {
        commands.request_exit()?;
    }
    Ok(())
}

// Wall center (x, y) and full size (width, height), in world units.
type Block = (f32, f32, f32, f32);

/// Four walls and an open floor for trying the movement rule in isolation.
pub fn build_application_with_time(
    time: TimeConfig,
) -> LogicResult<(Application<PlayerAction>, WorldFactoryId)> {
    let walls = [
        (0.0, -6.0, 16.0, 0.7),
        (0.0, 6.0, 16.0, 0.7),
        (-8.0, 0.0, 0.7, 12.0),
        (8.0, 0.0, 0.7, 12.0),
    ];
    build(time, Vec2::ZERO, None, &walls)
}

/// The complete puzzle, including its art and finish marker.
#[cfg_attr(
    test,
    allow(dead_code, reason = "the four-wall tests only need practice mode")
)]
pub fn build_application() -> LogicResult<(Application<PlayerAction>, WorldFactoryId)> {
    let walls = [
        (0.0, 6.0, 22.8, 0.8),
        (0.0, -6.0, 22.8, 0.8),
        (-11.0, 0.0, 0.8, 12.0),
        (11.0, 0.0, 0.8, 12.0),
        // Three partitions leave alternating gaps at the top and bottom.
        (-5.6, -1.6, 1.0, 8.8),
        (0.0, 1.4, 1.0, 9.2),
        (5.6, -1.6, 1.0, 8.8),
        (-10.0, 0.0, 2.0, 1.0),
        (10.0, 0.0, 2.0, 1.0),
        (-1.1, -1.6, 2.2, 1.0),
        (1.1, 1.6, 2.2, 1.0),
    ];
    let start = Vec2::new(-8.0, -3.2);
    let goal = Vec2::new(8.0, -3.2);
    build(TimeConfig::default(), start, Some(goal), &walls)
}

fn build(
    time: TimeConfig,
    start: Vec2,
    goal: Option<Vec2>,
    walls: &[Block],
) -> LogicResult<(Application<PlayerAction>, WorldFactoryId)> {
    let mut config = AppConfig::default();
    config.set_time(time);
    let mut app = Application::new(config)?;
    app.approve_components::<(Player, Wall)>()?;
    app.bind_wasd_and_arrows(MOVEMENT)?;
    app.bind_key(PhysicalKeyCode::KeyR, PlayerAction::Restart)?;
    app.bind_key(PhysicalKeyCode::Escape, PlayerAction::Exit)?;
    app.add_fallible_fixed_system(move_player);
    app.add_fallible_frame_system(exit);

    // Prepare the validated visuals once. Only these shapes get colliders.
    let camera = ActiveCamera2d::centered(36.0)?;
    let background = WorldBackground::new(Color::rgb8(18, 127, 147))?;
    let mut player = CircleVisual::new(PLAYER_RADIUS, Color::rgb8(26, 45, 112))?;
    player.set_layer(Layer::FOREGROUND);
    let player_body = (Transform2d::new(start)?, player.with_matching_collider());
    let mut blocks = Vec::new();
    for &(x, y, width, height) in walls {
        let size = Vec2::new(width, height);
        let brick = RectangleVisual::rounded(size, Color::rgb8(164, 59, 53), 0.08)?;
        blocks.push((Transform2d::from_xy(x, y)?, brick.with_matching_collider()));
    }

    let artwork = if let Some(sun) = goal {
        Some(scenery::courtyard(&mut app, start, sun, walls)?)
    } else {
        None
    };
    let initial = app.register_world("rectangle-room", move |world| {
        world.insert_resource(background)?;
        world.insert_resource(Round {
            start,
            goal,
            won: false,
        })?;
        world.spawn(camera)?;
        world.spawn((Player, player_body))?;
        for &block in &blocks {
            world.spawn((Wall, block))?;
        }
        if let Some(art) = &artwork {
            art.spawn(world)?;
        }
        Ok(())
    })?;
    Ok((app, initial))
}
