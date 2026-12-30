//! Depth-tested planets, moons and annuli. The observer stays at render-space
//! zero. Nearby objects share a linear scale; remote objects retain their
//! angular diameter while their distance is compressed into the depth buffer.
use super::{
    atlas,
    game::{self, Body, Control, D3, Flight, STARS},
    hud,
};
use sim_engine::TextureCoordinate2d;
use sim_logic::prelude::*;
use std::f32::consts::{PI, TAU};

fn grid(
    cols: usize,
    rows: usize,
    shape: impl Fn(f32, f32) -> [f32; 3],
    poles: bool,
) -> LogicResult<MeshAsset3d> {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut uv = Vec::new();
    for j in 0..=rows {
        for i in 0..=cols {
            let u = i as f32 / cols as f32;
            let v = j as f32 / rows as f32;
            let [x, y, z] = shape(u, v);
            vertices.push(Vec3::new(x, y, z)?);
            uv.push(TextureCoordinate2d::new(u, v)?);
            if i < cols && j < rows {
                let a = (j * (cols + 1) + i) as u32;
                let b = a + 1;
                let c = a + cols as u32 + 1;
                let d = c + 1;
                if !poles || j > 0 {
                    indices.extend_from_slice(&[a, c, b]);
                }
                if !poles || j + 1 < rows {
                    indices.extend_from_slice(&[b, c, d]);
                }
            }
        }
    }
    Ok(MeshAsset3d::new(Mesh3d::with_attributes(
        vertices,
        indices,
        Vec::new(),
        Mesh3dAttributes::new().with_texture_coordinates(uv),
    )?)?)
}

fn sphere(segments: usize) -> LogicResult<MeshAsset3d> {
    grid(
        segments,
        segments / 2,
        |u, v| {
            let (x, z) = ((u - 0.5) * TAU).sin_cos();
            let (y, r) = ((0.5 - v) * PI).sin_cos();
            [x * r, y, -z * r]
        },
        true,
    )
}

fn mesh(
    asset: &MeshAsset3d,
    texture: TextureVisual3d,
    transparent: bool,
) -> LogicResult<MeshVisual3d> {
    let style = if transparent {
        SurfaceStyle3d::blend(Color::WHITE)?
    } else {
        SurfaceStyle3d::opaque(Color::WHITE)?
    };
    let mut m = MeshVisual3d::with_surface(asset.clone(), Transform3d::IDENTITY, style)?;
    m.set_texture(Some(texture))?;
    Ok(m)
}

fn transform(offset: D3, orientation: Rotation3d, scale: f64) -> LogicResult<Transform3d> {
    let s = scale as f32;
    Ok(Transform3d::new(
        offset.vec()?,
        orientation,
        Vec3::new(s, s, s)?,
    )?)
}

fn tilt(body: Body) -> LogicResult<Rotation3d> {
    if body.rings {
        Ok(Rotation3d::from_euler_xyz(0.265, 0., 0.268)?)
    } else {
        Ok(Rotation3d::IDENTITY)
    }
}

fn sunlight(body: Body, f: &Flight) -> LogicResult<D3> {
    let d = (f.bodies[STARS[body.system]].position - body.position).unit();
    if !body.rings {
        return Ok(d);
    }
    let inv = Rotation3d::from_axis_angle(Vec3::Z, -0.268)?
        .then(Rotation3d::from_axis_angle(Vec3::X, -0.265)?)?;
    let v = inv.rotate(d.vec()?)?;
    Ok(D3(v.x().into(), v.y().into(), v.z().into()))
}

#[derive(Component, Clone, Copy)]
enum Part {
    Surface(usize),
    Rings(usize),
    Glow(usize),
    Corona(usize),
}

#[derive(Clone, Resource)]
struct Models {
    close: MeshAsset3d,
    far: MeshAsset3d,
}

fn nearest(f: &Flight) -> f64 {
    f.bodies
        .iter()
        .map(|body| (body.position - f.position).len())
        .fold(f64::INFINITY, f64::min)
        .max(1.)
}

fn project(
    model: &Models,
    f: &Flight,
    near: f64,
    part: Part,
    visual: &mut MeshVisual3d,
) -> LogicResult {
    let id = match part {
        Part::Surface(i) | Part::Rings(i) | Part::Glow(i) | Part::Corona(i) => i,
    };
    let b = f.bodies[id];
    let delta = b.position - f.position;
    let distance = delta.len().max(b.radius * 1.001);
    let axis = delta.unit();
    let ratio = b.radius / distance;
    let size = if b.star { ratio.max(0.0013) } else { ratio };
    let show = match part {
        Part::Corona(_) => size > 0.008,
        Part::Glow(_) if b.star => true,
        Part::Glow(_) => size > 0.01 && !matches!(id, 1 | 6 | 11),
        Part::Rings(_) => size > 0.001,
        _ => size > 0.0008,
    };
    visual.set_visible(show);
    if !show {
        return Ok(());
    }
    let scale = distance / near;
    let d = if scale <= 12. {
        scale * 5.
    } else {
        60. + 6. * (scale / 12.).ln()
    };
    let radius = size * d;
    let next = match part {
        Part::Glow(_) | Part::Corona(_) => {
            // Place the limb just behind the rings in transparent draw order.
            // Its apparent radius is tan(asin(R / d)) times plane distance.
            // The solid sphere occludes the entire interior.
            let factor = (1. - size * size).sqrt();
            let angle = (-axis.2).clamp(-1., 1.).acos();
            let normal = D3(axis.1, -axis.0, 0.);
            let rotation = if normal.len() < 1e-8 {
                Rotation3d::IDENTITY
            } else {
                Rotation3d::from_axis_angle(normal.unit().vec()?, angle as f32)?
            };
            let extent = if matches!(part, Part::Corona(_)) {
                radius * 1.58
            } else if b.star {
                (radius * 34.).min(d * 0.41).max(radius * 1.4)
            } else {
                radius * 1.25
            };
            transform(axis * (d * 1.04), rotation, extent * 1.04 / factor)?
        }
        Part::Surface(_) => {
            let lod = if size > 0.045 {
                &model.close
            } else {
                &model.far
            };
            if !visual.asset().shares_storage(lod) {
                visual.set_asset(lod.clone())?;
            }
            transform(axis * d, tilt(b)?, radius)?
        }
        Part::Rings(_) => transform(axis * d, tilt(b)?, radius)?,
    };
    if visual.transform() != next {
        visual.set_transform(next)?;
    }
    Ok(())
}

fn update(
    f: Res<Flight>,
    models: Res<Models>,
    mut view: ResMut<View3d>,
    mut parts: Query<(&Part, &mut MeshVisual3d)>,
) -> LogicResult {
    view.set_pose(Vec3::ZERO, f.forward().vec()?)?;
    view.set_perspective(
        f.fov as f32,
        WorldLength::new(0.008)?,
        WorldLength::new(900.)?,
    )?;
    let near = nearest(&f);
    for (part, mut visual) in &mut parts {
        project(&models, &f, near, *part, &mut visual)?;
    }
    Ok(())
}

pub fn build() -> LogicResult<(Application<Control>, WorldFactoryId)> {
    let mut config = AppConfig::default();
    config.update_render_limits(|limits| {
        limits.with_frame_limits(FrameLimits::new(
            128,
            2048,
            48_000,
            32 << 20,
            192 << 20,
            2048,
        ))
    });
    config.set_three_d_render_limits(
        ThreeDRenderLimits::new(0, 380_000, 16_777_216)
            .with_mesh_limits(48, 112 << 20)
            .with_texture_limits(112 << 20, 128 << 20),
    );
    hud::configure(&mut config);
    let mut app = Application::new(config)?;
    game::install(&mut app)?;
    app.approve_component::<Part>()?;
    let captions = hud::captions(&mut app)?;
    let camera = ActiveCamera2d::centered(1.)?;
    let f = Flight::default();
    let mut view = View3d::new(Vec3::ZERO, f.forward().vec()?)?;
    view.set_surface_policy(ThreeDSurfacePolicy::Native);
    view.set_perspective(
        f.fov as f32,
        WorldLength::new(0.008)?,
        WorldLength::new(900.)?,
    )?;
    let models = Models {
        close: sphere(112)?,
        far: sphere(24)?,
    };
    let mut sky = mesh(&sphere(96)?, atlas::sky()?, false)?;
    sky.set_transform(Transform3d::from_rotation_scale(
        Rotation3d::IDENTITY,
        720.,
    )?)?;
    let dust = grid(
        1,
        192,
        |u, v| {
            let r = 1.24 + 0.82 * u;
            let (x, z) = (v * TAU).sin_cos();
            [x * r, 0., z * r]
        },
        false,
    )?;
    let quad = grid(1, 1, |u, v| [u * 2. - 1., 1. - 2. * v, 0.], false)?;
    let star_glow = atlas::glow(true)?;
    let corona = atlas::corona()?;
    let atmosphere = atlas::glow(false)?;
    let mut items = Vec::new();
    for (i, &body) in f.bodies.iter().enumerate() {
        let sun = sunlight(body, &f)?;
        let globe = mesh(&models.far, atlas::body(i, body, sun)?, false)?;
        items.push((Part::Surface(i), globe));
        if body.rings {
            items.push((Part::Rings(i), mesh(&dust, atlas::rings(sun)?, true)?));
        }
        let glow = if body.star { &star_glow } else { &atmosphere };
        let mut halo = mesh(&quad, glow.clone(), true)?;
        halo.set_color(atlas::tint(i))?;
        items.push((Part::Glow(i), halo));
        if body.star {
            let mut plasma = mesh(&quad, corona.clone(), true)?;
            plasma.set_color(atlas::tint(i))?;
            items.push((Part::Corona(i), plasma));
        }
    }
    for (part, visual) in &mut items {
        project(&models, &f, nearest(&f), *part, visual)?;
    }
    let start = app.register_world("Orbit Atlas", move |world| {
        world.spawn(camera)?;
        world.spawn(sky.clone())?;
        world.insert_resource(view)?;
        world.insert_resource(Flight::default())?;
        world.insert_resource(models.clone())?;
        for (part, visual) in &items {
            world.spawn((*part, visual.clone()))?;
        }
        captions.spawn(world)?;
        Ok(())
    })?;
    app.add_fallible_frame_system(update);
    Ok((app, start))
}
