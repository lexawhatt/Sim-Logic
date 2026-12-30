//! Dev.5 adapter checks: field changes preserve retained scene and mesh ownership.

use super::*;

pub(super) fn run(renderer: &mut WgpuRenderer) -> LogicResult {
    let mut game = game()?;
    // The first object is textured and the second is a plain alias of exactly
    // the same source. Initial insertion must share its GPU geometry too.
    advance(&mut game, PhysicalKeyCode::KeyR)?;
    let mut cache = DesktopThreeD::new();
    prepare(&game, &mut cache, renderer)?;
    let ids = [
        object_id(&cache, game.sources[0])?,
        object_id(&cache, game.sources[1])?,
    ];
    let initial = scene(&cache)?.statistics();
    assert_eq!(initial.mesh_count(), 1);
    assert_eq!(initial.texture_count(), 1);
    assert!(scene(&cache)?.instance(ids[1])?.mesh().material().is_none());

    advance(&mut game, PhysicalKeyCode::Digit5)?;
    prepare(&game, &mut cache, renderer)?;
    assert_eq!(scene(&cache)?.background(), Color::rgba(0.2, 0.3, 0.4, 0.5));
    assert_eq!(scene(&cache)?.statistics(), initial);
    assert_eq!(cache.updates(), DesktopThreeDUpdates::default());
    for (id, source) in ids.into_iter().zip(game.sources) {
        assert_eq!(
            object_id(&cache, source)?,
            id,
            "background must preserve IDs"
        );
    }

    advance(&mut game, PhysicalKeyCode::Digit6)?;
    prepare(&game, &mut cache, renderer)?;
    assert_eq!(cache.updates(), DesktopThreeDUpdates::default());
    let detached = scene(&cache)?.statistics();
    assert_eq!(detached.texture_count(), 0);
    assert_eq!(
        detached.mesh_count(),
        1,
        "detach must preserve shared buffers"
    );
    assert_eq!(detached.mesh_cpu_bytes(), initial.mesh_cpu_bytes());
    assert_eq!(detached.mesh_gpu_bytes(), initial.mesh_gpu_bytes());
    for id in ids {
        assert!(scene(&cache)?.instance(id)?.mesh().material().is_none());
    }

    advance(&mut game, PhysicalKeyCode::Digit7)?;
    prepare(&game, &mut cache, renderer)?;
    assert_eq!(scene(&cache)?.statistics(), initial);
    assert_eq!(cache.updates(), DesktopThreeDUpdates::default());
    assert!(scene(&cache)?.instance(ids[0])?.mesh().material().is_some());
    assert!(scene(&cache)?.instance(ids[1])?.mesh().material().is_none());

    // One logical revision may simultaneously remove the old Lambert normals,
    // UVs and texture. The adapter must detach before the dynamic geometry edit.
    advance(&mut game, PhysicalKeyCode::Digit8)?;
    let snapshot = game
        .runner
        .extracted_frame()
        .ok_or("extracted frame")?
        .three_d()
        .ok_or("3D snapshot")?;
    let error = cache
        .prepare(renderer, snapshot, LIMITS.with_mesh_limits(2, 1))
        .expect_err("one-byte upload allowance rejects after material detach");
    assert!(
        matches!(error, DesktopThreeDError::DynamicMesh { source, .. }
        if source == game.sources[0])
    );
    let rejected = scene(&cache)?.instance(ids[0])?;
    assert!(rejected.mesh().material().is_none());
    assert_eq!(rejected.mesh().source(), game.assets[0].mesh());
    assert_eq!(
        rejected
            .style()
            .surface_style()
            .ok_or("surface missing")?
            .lighting(),
        SurfaceLighting3d::Unlit
    );
    assert_eq!(object_id(&cache, game.sources[0])?, ids[0]);
    assert_eq!(cache.updates(), DesktopThreeDUpdates::default());
    // Retry the exact snapshot. Successful intermediate setters must not be
    // repeated against stale cached assumptions about the removed material.
    prepare(&game, &mut cache, renderer)?;
    assert_eq!(cache.updates().mesh_updates, 1);
    assert_eq!(cache.updates().texture_updates, 0);
    let changed = scene(&cache)?.instance(ids[0])?.mesh();
    assert!(changed.material().is_none());
    assert!(changed.source().normals().is_empty());
    assert!(changed.source().texture_coordinates().is_empty());
    assert_eq!(
        scene(&cache)?.instance(ids[1])?.mesh().source(),
        game.assets[0].mesh()
    );
    prepare(&game, &mut cache, renderer)?;
    assert_eq!(cache.updates(), DesktopThreeDUpdates::default());

    // Rebinding attributes/materials also preserves the original object handle.
    advance(&mut game, PhysicalKeyCode::Digit9)?;
    prepare(&game, &mut cache, renderer)?;
    // This topology is already retained by the second instance.
    assert_eq!(cache.updates().mesh_updates, 0);
    assert_eq!(scene(&cache)?.statistics().mesh_count(), 1);
    assert_eq!(object_id(&cache, game.sources[0])?, ids[0]);
    assert!(scene(&cache)?.instance(ids[0])?.mesh().material().is_some());
    assert!(scene(&cache)?.instance(ids[1])?.mesh().material().is_none());
    let environment = (
        scene(&cache)?.background(),
        scene(&cache)?.lighting(),
        scene(&cache)?.fog(),
    );
    let mips = mip_pixels(&cache, ids[0])?;
    let before = scene(&cache)?.statistics();
    pollster::block_on(renderer.recover_device_and_surface())?;
    cache.restore(renderer)?;
    prepare(&game, &mut cache, renderer)?;
    assert_eq!(cache.updates(), DesktopThreeDUpdates::default());
    for (id, source) in ids.into_iter().zip(game.sources) {
        assert_eq!(object_id(&cache, source)?, id);
        assert_eq!(
            scene(&cache)?.instance(id)?.mesh().source(),
            game.assets[0].mesh()
        );
    }
    assert_eq!(
        (
            scene(&cache)?.background(),
            scene(&cache)?.lighting(),
            scene(&cache)?.fog(),
        ),
        environment
    );
    assert_eq!(mip_pixels(&cache, ids[0])?, mips);
    assert!(scene(&cache)?.instance(ids[1])?.mesh().material().is_none());
    let after = scene(&cache)?.statistics();
    assert_eq!(after.mesh_count(), before.mesh_count());
    assert_eq!(after.mesh_cpu_bytes(), before.mesh_cpu_bytes());
    assert_eq!(after.mesh_gpu_bytes(), before.mesh_gpu_bytes());
    assert_eq!(after.texture_cpu_bytes(), before.texture_cpu_bytes());
    assert_eq!(after.texture_gpu_bytes(), before.texture_gpu_bytes());
    println!(
        "3D cache mutations: background IDs, plain alias, detach/rebind, rejected attribute edit retry and mutated-scene device recovery preserved"
    );
    Ok(())
}

pub(super) fn shared_revision(renderer: &mut WgpuRenderer) -> LogicResult {
    let mut config = AppConfig::default();
    let limits = ThreeDRenderLimits::new(0, 100, 4096)
        .with_mesh_limits(100, 1 << 20)
        .with_texture_limits(1 << 16, 1 << 16);
    config.set_three_d_render_limits(limits);
    let mut app = Application::<u8>::new(config)?;
    let old = asset(0.0)?;
    let new = asset(0.1)?;
    let [texture, ..] = textures()?;
    let mut instances = Vec::new();
    for i in 0..100 {
        let mut mesh = MeshVisual3d::new(old.clone(), Transform3d::IDENTITY, Color::WHITE)?;
        if i % 3 != 0 {
            mesh.set_texture(Some(texture.clone().with_tint(Color::rgb(
                i as f32 / 100.0,
                0.5,
                0.75,
            ))?))?;
        }
        instances.push(mesh);
    }
    let camera = ActiveCamera2d::centered(1.0)?;
    let mut view = View3d::new(Vec3::new(0.0, 0.0, 3.0)?, Vec3::ZERO)?;
    view.set_surface_policy(ThreeDSurfacePolicy::Native);
    let world = app.register_world("shared revision", move |world| {
        world.spawn(camera)?;
        world.insert_resource(view)?;
        for mesh in &instances {
            world.spawn(mesh.clone())?;
        }
        Ok(())
    })?;
    app.add_fallible_frame_system(move |mut meshes: Query<&mut MeshVisual3d>| -> LogicResult {
        for mut mesh in &mut meshes {
            mesh.set_asset(new.clone())?;
        }
        Ok(())
    });
    let mut runner = app.build_headless(world)?;
    let mut cache = DesktopThreeD::new();
    for replaced in [false, true] {
        if replaced {
            let FrameOutcome::Advanced(report) = runner.advance_frame(FrameRequest::new(
                Duration::ZERO,
                &[],
                LogicalViewport::new(64.0, 64.0)?,
            )) else {
                return Err("frame rejected".into());
            };
            assert!(report.failure().is_none());
        }
        let frame = runner
            .extracted_frame()
            .and_then(|frame| frame.three_d())
            .ok_or("3D snapshot")?;
        cache.prepare(renderer, frame, limits)?;
        let scene = scene(&cache)?;
        assert_eq!(scene.instances().len(), 100);
        assert_eq!(scene.statistics().mesh_count(), 1);
        assert_eq!(scene.statistics().texture_count(), 1);
        for (id, source, _) in cache.ordinary.custom.object_sources() {
            let expected = runner.component::<MeshVisual3d>(source)?;
            let actual = scene.instance(id)?.mesh();
            assert_eq!(actual.source(), expected.asset().mesh());
            assert_eq!(
                actual.material().map(|m| m.tint()),
                expected.texture().map(|t| t.tint())
            );
        }
    }
    let updates = cache.updates();
    assert_eq!(updates.mesh_updates, 1);
    assert!(updates.mesh_upload_bytes > 0);
    assert!(updates.mesh_gpu_allocations > 0);
    println!("shared mesh revision: 100 instances, {updates:?}");
    Ok(())
}
