//! Static meshes are built once. FrameUpdate moves only the visible instances.
use super::{combat::*, geometry::Point, models, station};
use sim_logic::prelude::*;

#[derive(Clone, Copy, Component)]
pub enum Part {
    Iris,
    Cannon,
    Drone(usize),
    Shadow(usize),
    Orb(usize),
    Cell(usize),
}

#[derive(Resource, Clone)]
pub struct Frames([MeshAsset3d; 3]);

pub struct Station {
    camera: ActiveCamera2d,
    view: View3d,
    walls: MeshVisual3d,
    frames: Frames,
    parts: Vec<(Part, MeshVisual3d)>,
}

impl Station {
    pub fn new() -> LogicResult<Self> {
        let mut view = View3d::new(Vec3::new(0., EYE, 8.)?, Vec3::new(0., EYE, 0.)?)?;
        view.set_surface_policy(ThreeDSurfacePolicy::Native);
        view.set_background(Color::rgb8(44, 42, 93))?;
        view.set_fog(Some(Fog3d::new(Color::rgb8(91, 72, 119), 11., 0.02)?));
        let walls = MeshVisual3d::with_surface(
            station::foundry()?,
            Transform3d::IDENTITY,
            SurfaceStyle3d::opaque(Color::WHITE)?.with_fog(true),
        )?;
        let frames = Frames([
            models::drone(Kind::Blade)?,
            models::drone(Kind::Gunner)?,
            models::drone(Kind::Warden)?,
        ]);
        let mut parts = Vec::new();
        let mut add = |part, mesh: &MeshAsset3d| -> LogicResult {
            let mut visual = MeshVisual3d::new(mesh.clone(), Transform3d::IDENTITY, Color::WHITE)?;
            visual.set_visible(false);
            if matches!(part, Part::Shadow(_)) {
                visual.set_surface(SurfaceStyle3d::blend(Color::BLACK.with_alpha(0.45))?)?;
            }
            parts.push((part, visual));
            Ok(())
        };
        add(Part::Iris, &station::iris()?)?;
        add(Part::Cannon, &models::cannon()?)?;
        let shadow = models::shadow()?;
        for i in 0..MAX_DRONES {
            add(Part::Drone(i), &frames.0[0])?;
            add(Part::Shadow(i), &shadow)?;
        }
        let cell = models::cell()?;
        for i in 0..CELLS.len() {
            add(Part::Cell(i), &cell)?;
        }
        let orb = models::orb()?;
        for i in 0..MAX_ORBS {
            add(Part::Orb(i), &orb)?;
        }
        Ok(Self {
            camera: ActiveCamera2d::centered(1.)?,
            view,
            walls,
            frames,
            parts,
        })
    }

    pub fn spawn(&self, w: &mut WorldBuilder) -> Result<(), WorldBuildError> {
        w.spawn(self.camera)?;
        w.insert_resource(self.view)?;
        w.insert_resource(self.frames.clone())?;
        w.spawn(self.walls.clone())?;
        for (part, visual) in &self.parts {
            w.spawn((*part, visual.clone()))?;
        }
        Ok(())
    }
}

pub fn fov(game: &Match) -> f32 {
    (67. + game.dash * 52.).to_radians()
}

fn place([x, y, z]: Point, rotation: Rotation3d, scale: f32) -> LogicResult<Transform3d> {
    Ok(Transform3d::new(
        Vec3::new(x, y, z)?,
        rotation,
        Vec3::new(scale, scale, scale)?,
    )?)
}

fn weapon(game: &Match, eye: Vec3, camera: Rotation3d) -> LogicResult<Transform3d> {
    let kick = game.recoil * 10.;
    let lowered = (game.reload * std::f32::consts::PI / 1.1).sin();
    let swing = game.walk.sin();
    let offset = Vec3::new(
        0.184 + 0.008 * swing,
        -0.165 + game.clock.sin() * 0.003 - 0.006 * swing.abs() - 0.15 * lowered,
        -0.417 + kick * 0.04,
    )?;
    let position = eye.checked_add(camera.rotate(offset)?)?;
    let rotation = Rotation3d::from_euler_xyz(kick * 0.133, 0.14, -lowered * 0.53)?.then(camera)?;
    Ok(Transform3d::new(
        position,
        rotation,
        Vec3::new(1., 1., 1.)?,
    )?)
}

pub fn animate(
    game: Res<Match>,
    frames: Res<Frames>,
    mut view: ResMut<View3d>,
    mut parts: Query<(&Part, &mut MeshVisual3d)>,
) -> LogicResult {
    let eye = Vec3::new(game.p.x(), EYE, game.p.y())?;
    let camera = Rotation3d::from_euler_xyz(game.pitch, -game.yaw, 0.)?;
    let forward = camera.rotate(Vec3::new(0., 0., -1.)?)?;
    view.set_pose(eye, eye.checked_add(forward)?)?;
    view.set_perspective(
        fov(&game),
        WorldLength::new(0.045)?,
        WorldLength::new(105.)?,
    )?;
    for (part, mut visual) in &mut parts {
        let transform = match *part {
            Part::Cannon => Some(weapon(&game, eye, camera)?),
            Part::Iris => Some(place(
                station::RIFT,
                Rotation3d::from_axis_angle(Vec3::Z, game.clock * 0.085)?,
                1.,
            )?),
            Part::Drone(i) | Part::Shadow(i) => {
                if let Some(drone) = game.drones.get(i) {
                    let p = drone.p;
                    if matches!(part, Part::Shadow(_)) {
                        Some(place(
                            [p.x(), 0.029, p.y()],
                            Rotation3d::IDENTITY,
                            drone.kind.size(),
                        )?)
                    } else {
                        let frame = &frames.0[drone.kind as usize];
                        if visual.asset() != frame {
                            visual.set_asset(frame.clone())?;
                        }
                        visual.set_color(if drone.flash > 0. {
                            Color::rgb(1., 0.18, 0.12)
                        } else {
                            Color::WHITE
                        })?;
                        let d = game.p - p;
                        let spin = Rotation3d::from_euler_xyz(
                            0.,
                            d.x().atan2(d.y()),
                            0.08 * (game.clock + i as f32).sin(),
                        )?;
                        Some(place([p.x(), drone.y, p.y()], spin, drone.kind.size())?)
                    }
                } else {
                    None
                }
            }
            Part::Cell(i) => {
                if game.cells[i] == 0. {
                    let p = CELLS[i];
                    Some(place(
                        [p.x(), 0.76 + 0.12 * (game.clock * 2.).sin(), p.y()],
                        Rotation3d::from_axis_angle(Vec3::Y, game.clock * 1.6)?,
                        1.,
                    )?)
                } else {
                    None
                }
            }
            Part::Orb(i) => {
                if let Some(orb) = game.orbs.get(i) {
                    Some(place(
                        [orb.p.x(), EYE, orb.p.y()],
                        Rotation3d::from_euler_xyz(game.clock * 5., 0., game.clock * 7.)?,
                        1.,
                    )?)
                } else {
                    None
                }
            }
        };
        visual.set_visible(transform.is_some());
        if let Some(t) = transform {
            visual.set_transform(t)?;
        }
    }
    Ok(())
}
