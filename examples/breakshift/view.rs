//! The orthographic camera and block picker share a single camera basis.
use super::{
    Action,
    geometry::{Model, color, transform},
    site,
};
use crate::model::{Block, Job, MAX_DEBRIS, Point};
use sim_logic::prelude::*;

const YAW: f32 = 0.28;
const ELEVATION: f32 = 0.60;
const TARGET_Y: f32 = 1.3;

fn span(viewport: LogicalViewport) -> f32 {
    // Leave room for the dashboard, including on short windows.
    let h = viewport.height();
    let playable = (h - 100.0).max(h * 0.58);
    (19.9 * h / playable).max(40.5 * h / viewport.width())
}

// Axes point right, up and out of the display respectively.
fn axes() -> [Point; 3] {
    let (a, b) = YAW.sin_cos();
    let (s, c) = ELEVATION.sin_cos();
    [[b, 0.0, -a], [-a * s, c, -b * s], [a * c, s, b * c]]
}

pub fn camera(viewport: LogicalViewport) -> LogicResult<View3d> {
    let [x, y, z] = axes()[2];
    let eye = Vec3::new(x * 40.0, TARGET_Y + y * 40.0, z * 40.0)?;
    let mut view = View3d::new(eye, Vec3::new(0.0, TARGET_Y, 0.0)?)?;
    view.set_orthographic(
        WorldLength::new(span(viewport))?,
        WorldLength::new(0.1)?,
        WorldLength::new(120.0)?,
    )?;
    view.set_background(color(0x167e99))?;
    view.set_surface_policy(ThreeDSurfacePolicy::Native);
    Ok(view)
}

/// Intersect the cursor ray with the unit cells, keeping the face closest
/// to the eye. The camera never turns, so all three ray components are positive.
pub fn pick(blocks: &[Block], sample: PointerSample) -> Option<usize> {
    let p = sample.position().to_vec2();
    let v = sample.viewport();
    if p.x() < 0.0 || p.y() < 0.0 || p.x() >= v.width() || p.y() >= v.height() {
        return None;
    }
    let unit = span(v) / v.height();
    let x = (p.x() - v.width() * 0.5) * unit;
    let y = (v.height() * 0.5 - p.y()) * unit;
    let [right, up, ray] = axes();
    let origin = [0, 1, 2].map(|i| [0.0, TARGET_Y, 0.0][i] + right[i] * x + up[i] * y);
    let mut selected = None;
    let mut depth = f32::NEG_INFINITY;
    for (index, b) in blocks.iter().enumerate() {
        let center = b.center();
        let mut near = f32::INFINITY;
        let mut far = f32::NEG_INFINITY;
        for i in 0..3 {
            let offset = center[i] - origin[i];
            near = near.min((offset + 0.5) / ray[i]);
            far = far.max((offset - 0.5) / ray[i]);
        }
        if near >= far && near > depth {
            depth = near;
            selected = Some(index);
        }
    }
    selected
}

#[derive(Component, Clone, Copy)]
pub enum Part {
    Quay,
    Buildings(u64),
    Rover,
    Core(usize),
    Debris(usize),
    Aim,
}

pub fn prepare(job: &Job) -> LogicResult<Vec<(Part, MeshVisual3d)>> {
    let mut items = vec![
        (Part::Quay, site::quay()?),
        (
            Part::Buildings(job.revision),
            MeshVisual3d::new(
                site::buildings(&job.blocks)?,
                Transform3d::IDENTITY,
                Color::WHITE,
            )?,
        ),
        (Part::Rover, site::rover()?),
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
    let nearest = job.nearest();
    for (part, mesh) in &mut items {
        update(part, mesh, job, nearest)?;
    }
    Ok(items)
}

pub fn project(
    viewport: FrameViewport,
    input: FrameInput<Action>,
    job: Res<Job>,
    mut view: ResMut<View3d>,
    mut items: Query<(&mut Part, &mut MeshVisual3d)>,
) -> LogicResult {
    *view = camera(viewport.logical())?;
    let aim = if input.held(Action::Drill) || input.held(Action::Blast) {
        job.nearest()
    } else {
        input
            .pointer()
            .and_then(|p| pick(&job.blocks, p))
            .or_else(|| job.nearest())
    };
    for (mut part, mut mesh) in &mut items {
        update(&mut part, &mut mesh, &job, aim)?;
    }
    Ok(())
}

fn update(part: &mut Part, mesh: &mut MeshVisual3d, job: &Job, aim: Option<usize>) -> LogicResult {
    match part {
        Part::Quay => {}
        Part::Buildings(revision) if *revision != job.revision => {
            if !job.blocks.is_empty() {
                mesh.set_asset(site::buildings(&job.blocks)?)?;
            }
            mesh.set_visible(!job.blocks.is_empty());
            *revision = job.revision;
        }
        Part::Buildings(_) => {}
        Part::Rover => {
            mesh.set_transform(transform(
                [job.rover.x(), 0.14, job.rover.y()],
                0.0,
                job.heading,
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
        Part::Aim => {
            mesh.set_visible(aim.is_some() && !job.finished());
            if let Some(index) = aim {
                let block = job.blocks[index];
                mesh.set_transform(transform(block.center(), 0.0, 0.0, 1.0)?)?;
                mesh.set_color(color(if job.in_range(block) {
                    0xfffa92
                } else {
                    0xff7760
                }))?;
            }
        }
    }
    Ok(())
}
