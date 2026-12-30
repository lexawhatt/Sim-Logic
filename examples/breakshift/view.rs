//! A first-person camera and a separate, paused orthographic site survey.
use super::{
    geometry::{Model, color, transform},
    site,
};
use crate::model::{Job, MAX_DEBRIS, RANGE};
use sim_logic::prelude::*;

const SURVEY_OFFSET: [f32; 3] = [5.0, 40.6, 23.0];

fn eye(job: &Job) -> LogicResult<Vec3> {
    let [x, y, z] = job.eye();
    Ok(Vec3::new(x, y, z)?)
}

pub fn camera(viewport: LogicalViewport, job: &Job) -> LogicResult<View3d> {
    let far = WorldLength::new(180.0)?;
    let mut view = if job.survey {
        let [x, y, z] = SURVEY_OFFSET;
        let mut map = View3d::new(Vec3::new(x, y + 1.4, z)?, Vec3::new(0.0, 1.4, 0.0)?)?;
        let h = viewport.height();
        let span = (21.0 * h / (h - 82.0).max(0.58 * h)).max(37.0 * h / viewport.width());
        map.set_orthographic(WorldLength::new(span)?, WorldLength::new(0.1)?, far)?;
        map
    } else {
        let [x, y, z] = job.forward();
        let origin = eye(job)?;
        let mut fps = View3d::new(origin, origin.checked_add(Vec3::new(x, y, z)?)?)?;
        fps.set_perspective(1.40, WorldLength::new(0.027)?, far)?;
        fps.set_fog(Some(Fog3d::new(color(0xffc48c), 15.0, 0.013)?));
        fps
    };
    view.set_background(color(0x687eac))?;
    view.set_surface_policy(ThreeDSurfacePolicy::Native);
    Ok(view)
}

// A scaled camera-space rig keeps the bit inside the player's collision
// envelope even when the player stands flush against a concrete wall.
fn cutter_pose(job: &Job) -> LogicResult<Transform3d> {
    let rotation = Rotation3d::from_euler_xyz(job.pitch, -job.yaw, 0.0)?;
    let recoil = job
        .impact
        .map_or(0.0, |(_, start)| (1.0 - 8.0 * (job.clock - start)).max(0.0));
    let sway = job.stride.sin() * 0.009;
    let scale = 0.21;
    let offset = Vec3::new(
        (0.265 + sway) * scale,
        (-0.215 - sway.abs() + 0.004 * job.clock.sin()) * scale,
        (-0.53 + recoil * 0.04) * scale,
    )?;
    let center = eye(job)?.checked_add(rotation.rotate(offset)?)?;
    let tilt = Rotation3d::from_euler_xyz(0.06 + 0.12 * recoil, 0.235, -0.115)?.then(rotation)?;
    Ok(Transform3d::new(
        center,
        tilt,
        Vec3::new(scale, scale, scale)?,
    )?)
}

#[derive(Component, Clone, Copy)]
pub enum Part {
    Sky,
    Quay,
    Buildings(u64),
    Cutter,
    MapPin,
    Core(usize),
    Debris(usize),
    Aim,
    Impact,
}

pub fn prepare(job: &Job) -> LogicResult<Vec<(Part, MeshVisual3d)>> {
    let mut items = vec![
        (Part::Sky, site::sky()?),
        (Part::Quay, site::quay()?),
        (
            Part::Buildings(job.revision),
            MeshVisual3d::new(
                site::buildings(&job.blocks)?,
                Transform3d::IDENTITY,
                Color::WHITE,
            )?,
        ),
        (Part::Cutter, site::cutter()?),
        (Part::MapPin, site::pin()?),
    ];
    let core = site::core()?;
    for n in 0..job.cores.len() {
        items.push((Part::Core(n), core.clone()));
    }
    let mut brick = Model::default();
    brick.brick([0.0; 3], [1.0; 3], 0xffffff)?;
    let mut shared = brick.finish()?;
    shared.set_visible(false);
    for index in 0..MAX_DEBRIS {
        items.push((Part::Debris(index), shared.clone()));
    }
    items.push((Part::Impact, shared));
    let mut corners = Model::default();
    for x in [-0.54, 0.54] {
        for z in [-0.54, 0.54] {
            corners.brick([x, 0.0, z], [0.06, 1.12, 0.06], 0xffffff)?;
        }
        for y in [-0.54, 0.54] {
            corners.brick([x, y, 0.0], [0.06, 0.06, 1.12], 0xffffff)?;
            corners.brick([0.0, y, x], [1.12, 0.06, 0.06], 0xffffff)?;
        }
    }
    items.push((Part::Aim, corners.finish()?));
    let nearest = job.aim();
    for (part, mesh) in &mut items {
        if matches!(part, Part::Quay | Part::Buildings(_)) {
            mesh.set_surface(SurfaceStyle3d::opaque(Color::WHITE)?.with_fog(true))?;
        }
        update(part, mesh, job, nearest)?;
    }
    Ok(items)
}

pub fn project(
    viewport: FrameViewport,
    job: Res<Job>,
    mut view: ResMut<View3d>,
    mut items: Query<(&mut Part, &mut MeshVisual3d)>,
) -> LogicResult {
    *view = camera(viewport.logical(), &job)?;
    let aim = job.aim();
    for (mut part, mut mesh) in &mut items {
        update(&mut part, &mut mesh, &job, aim)?;
    }
    Ok(())
}

fn update(
    part: &mut Part,
    mesh: &mut MeshVisual3d,
    job: &Job,
    aim: Option<(usize, f32)>,
) -> LogicResult {
    match part {
        Part::Sky => {
            mesh.set_visible(!job.survey);
            mesh.set_transform(transform(job.eye(), 0., 0., 1.)?)?;
        }
        Part::Quay => {}
        Part::Buildings(revision) if *revision != job.revision => {
            if !job.blocks.is_empty() {
                mesh.set_asset(site::buildings(&job.blocks)?)?;
            }
            mesh.set_visible(!job.blocks.is_empty());
            *revision = job.revision;
        }
        Part::Buildings(_) => {}
        Part::Cutter => {
            mesh.set_visible(!job.survey);
            mesh.set_transform(cutter_pose(job)?)?;
        }
        Part::MapPin => {
            mesh.set_visible(job.survey);
            mesh.set_transform(transform(
                // Slide the marker toward the survey camera along its ray.
                // It stays visible on the map even under an intact workshop.
                {
                    let [x, y, z] = SURVEY_OFFSET.map(|v| v * 0.32);
                    [job.position.x() + x, job.feet + y, job.position.y() + z]
                },
                0.0,
                -job.yaw,
                1.0,
            )?)?;
        }
        Part::Core(i) => {
            let core = job.cores[*i];
            mesh.set_visible(!core.taken);
            if !core.taken {
                let h = core.height + 0.88 + 0.11 * (job.clock * 3.0).sin();
                mesh.set_transform(transform(
                    [core.base.x(), h, core.base.y()],
                    0.0,
                    job.clock * 1.8,
                    1.0,
                )?)?;
            }
        }
        Part::Debris(i) => {
            if let Some(d) = job.debris.get(*i) {
                let scale = d.size * ((2.25 - d.age) * 1.7).clamp(0.04, 1.0);
                mesh.set_color(color(d.color))?;
                mesh.set_transform(transform(d.at, d.angle, d.angle * 0.72, scale)?)?;
                mesh.set_visible(true);
            } else {
                mesh.set_visible(false);
            }
        }
        Part::Impact => {
            mesh.set_visible(false);
            if let Some(([x, y, z], start)) = job.impact
                && job.clock - start < 0.10
            {
                if job.survey {
                    return Ok(());
                }
                let muzzle = cutter_pose(job)?.transform_point(Vec3::new(0.0, 0.0, -0.46)?)?;
                let delta = [x - muzzle.x(), y - muzzle.y(), z - muzzle.z()];
                let len = delta[0].hypot(delta[2]).hypot(delta[1]);
                let rot = Rotation3d::from_euler_xyz(
                    (-delta[1]).atan2(delta[0].hypot(delta[2])),
                    delta[0].atan2(delta[2]),
                    0.0,
                )?;
                mesh.set_transform(Transform3d::new(
                    Vec3::new(x - delta[0] * 0.5, y - delta[1] * 0.5, z - delta[2] * 0.5)?,
                    rot,
                    Vec3::new(0.023, 0.023, len.max(0.01))?,
                )?)?;
                mesh.set_color(color(0xffe65c))?;
                mesh.set_visible(true);
            }
        }
        Part::Aim => {
            mesh.set_visible(aim.is_some() && !job.finished() && !job.survey && !job.guide);
            if let Some((index, distance)) = aim {
                let block = job.blocks[index];
                mesh.set_transform(transform(block.center(), 0.0, 0.0, 1.0)?)?;
                mesh.set_color(color(if distance <= RANGE {
                    0xfffa92
                } else {
                    0xff7760
                }))?;
            }
        }
    }
    Ok(())
}
