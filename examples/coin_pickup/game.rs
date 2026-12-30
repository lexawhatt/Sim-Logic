//! One player detects contacts. A second System owns the score.
#[path = "scenery.rs"]
mod scenery;

use sim_logic::prelude::*;

const PLAYER_SPEED: f32 = 10.0;
const PLAYER_RADIUS: f32 = 0.5;
const COIN_RADIUS: f32 = 0.3;

// Coordinates are in world units. Start on the right and follow the heart.
pub const COINS: [(f32, f32); 9] = [
    (2., 0.),
    (6., 3.),
    (10., 0.),
    (7., -4.),
    (0., -5.),
    (-7., -4.),
    (-10., 0.),
    (-6., 3.),
    (-2., 0.),
];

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
pub struct Coin;

#[derive(Debug, Clone, Copy)]
pub struct CoinCollected {
    pub coin: LogicEntity,
    pub points: u32,
}

#[derive(Resource, Default)]
pub struct Score {
    pub points: u32,
    pub last_coin: Option<LogicEntity>,
}

impl Score {
    pub fn complete(&self) -> bool {
        self.points as usize == COINS.len()
    }
}

fn move_player(
    input: FixedInput<PlayerAction>,
    time: FixedTime,
    score: Res<Score>,
    mut player: Single<&mut Transform2d, With<Player>>,
) -> LogicResult {
    let direction = input.normalized_digital_axis(MOVEMENT);
    if !score.complete() && direction != Vec2::ZERO {
        player.translate_by(direction * (PLAYER_SPEED * time.seconds_f32()))?;
        let p = player.translation();
        let inside = Vec2::new(p.x().clamp(-12., 12.), p.y().clamp(-6., 3.5));
        if p != inside {
            player.set_translation(inside)?;
        }
    }
    Ok(())
}

fn detect_pickups(
    player: Single<(LogicEntityRef, &Transform2d, &CircleCollider2d), With<Player>>,
    coins: CircleOverlapEntities<With<Coin>>,
    mut commands: Commands,
    mut collected: EventWriter<CoinCollected>,
) -> LogicResult {
    let (player, transform, collider) = player.into_inner();
    for coin in coins.iter_overlapping(player.handle(), transform, collider)? {
        commands.despawn(coin)?;
        collected.send(CoinCollected { coin, points: 1 })?;
    }
    Ok(())
}

fn apply_score(collected: EventReader<CoinCollected>, mut score: ResMut<Score>) {
    for event in &collected {
        score.points += event.points;
        score.last_coin = Some(event.coin);
    }
}

pub(crate) fn build_application_with_time(
    time: TimeConfig,
) -> LogicResult<(Application<PlayerAction>, WorldFactoryId)> {
    let mut config = AppConfig::default();
    config.set_time(time);
    scenery::configure(&mut config);
    let mut app = Application::new(config)?;
    app.approve_components::<(Player, Coin)>()?;
    app.bind_wasd_and_arrows(MOVEMENT)?;
    app.bind_key(PhysicalKeyCode::KeyR, PlayerAction::Restart)?;
    app.bind_key(PhysicalKeyCode::Escape, PlayerAction::Exit)?;

    let art = scenery::load(&mut app)?;
    let player = CircleCollider2d::new(PLAYER_RADIUS)?;
    let coin = CircleCollider2d::new(COIN_RADIUS)?;
    let grove = app.register_world("Firefly Grove", move |world| {
        art.plant(world)?;
        world.spawn((Player, Transform2d::default(), player, art.fox))?;
        for (index, &(x, y)) in COINS.iter().enumerate() {
            let position =
                Transform2d::from_xy(x, y).map_err(|e| WorldBuildError::user(e.to_string()))?;
            world.spawn((Coin, position, coin, art.coin(index)))?;
        }
        world.insert_resource(Score::default())?;
        Ok(())
    })?;

    // Each tick sees movement first, then contacts, score and finally art.
    app.add_fallible_fixed_system(move_player);
    app.add_fallible_fixed_system(detect_pickups);
    app.add_fixed_system(apply_score);
    app.add_fallible_fixed_system(scenery::animate);

    app.add_fallible_frame_system(
        move |input: FrameInput<PlayerAction>, mut commands: Commands| -> LogicResult {
            if input.has_press_occurrence(PlayerAction::Exit) {
                commands.request_exit()?;
            } else if let Some(edge) = input.pressed(PlayerAction::Restart).next() {
                commands.replace_world(edge.intent(), grove)?;
            }
            Ok(())
        },
    );
    Ok((app, grove))
}
