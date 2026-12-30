use super::*;

const CANDIDATES: usize = 2_048;

#[derive(Resource, Default)]
struct Sample {
    elapsed: Duration,
    hits: usize,
}

fn scan(
    sources: Query<(LogicEntityRef, &Transform2d, &CircleCollider2d), With<OverlapSource>>,
    candidates: CircleOverlapEntities<With<OverlapCandidate>>,
    mut sample: ResMut<Sample>,
) -> Result<(), QueryEntityError> {
    let start = Instant::now();
    let mut hits = 0;
    for (source, position, circle) in &sources {
        hits += candidates
            .iter_overlapping(source.handle(), position, circle)?
            .count();
    }
    sample.elapsed = start.elapsed();
    sample.hits = hits;
    Ok(())
}

pub(super) fn run() -> LogicResult {
    for (case, sources, dense) in [
        ("player", 1, false),
        ("projectiles", 128, false),
        ("crowd", 128, true),
    ] {
        let mut app = Application::<BenchAction>::new(AppConfig::default())?;
        app.approve_components::<(OverlapSource, OverlapCandidate)>()?;
        app.add_fallible_fixed_system(scan);
        let camera = ActiveCamera2d::centered(1.0)?;
        let circle = CircleCollider2d::new(1.0)?;
        let position = |index: usize| {
            let x = if dense { 0.0 } else { 4.0 * index as f32 };
            Transform2d::from_xy(x, 0.0).expect("finite benchmark positions")
        };
        let positions: Vec<_> = (0..CANDIDATES).map(position).collect();
        let world = app.register_world(case, move |world| {
            world.spawn(camera)?;
            world.insert_resource(Sample::default())?;
            for &pose in &positions[..sources] {
                world.spawn((OverlapSource, circle, pose))?;
            }
            for &pose in &positions {
                world.spawn((OverlapCandidate, circle, pose))?;
            }
            Ok(())
        })?;
        let mut runner = app.build_headless(world)?;
        assert_eq!(runner.components::<OverlapSource>().count(), sources);
        assert_eq!(runner.components::<OverlapCandidate>().count(), CANDIDATES);
        let pairs = sources * CANDIDATES;
        let hits = if dense { pairs } else { sources };
        let mut times = Vec::with_capacity(MEASURED_FRAMES);
        for frame in 0..WARM_UP_FRAMES + MEASURED_FRAMES {
            let _ = black_box(advance_report(&mut runner)?);
            let sample = runner
                .resource::<Sample>()
                .ok_or("missing overlap sample")?;
            assert_eq!(sample.hits, hits);
            if frame >= WARM_UP_FRAMES {
                times.push(sample.elapsed);
            }
        }
        times.sort_unstable();
        let p95 = times[(95 * MEASURED_FRAMES).div_ceil(100) - 1];
        println!(
            "fixed_overlap={case} samples={MEASURED_FRAMES} sources={sources} candidates={CANDIDATES} pairs={pairs} hits={hits} system_p95_us={:.3}",
            p95.as_secs_f64() * 1_000_000.0
        );
    }
    Ok(())
}
