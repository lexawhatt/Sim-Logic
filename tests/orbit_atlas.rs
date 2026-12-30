//! Replay the observer's actual bindings, catalogue and projection without a GPU.
#[path = "../examples/orbit_atlas/game.rs"]
mod game;
use ButtonState::{Pressed, Released};
use PhysicalKeyCode::*;
use game::{Control, D3, Flight, LY, OBJECTS, SPEEDS, STARS, SYSTEMS};
use sim_logic::prelude::*;
use std::time::Duration;

type Runner = HeadlessRunner<Control>;
fn start() -> LogicResult<Runner> {
    let mut app = Application::new(AppConfig::default())?;
    game::install(&mut app)?;
    let camera = ActiveCamera2d::centered(1.)?;
    let first = app.register_world("Orbit Atlas", move |w| {
        w.spawn(camera)?;
        w.insert_resource(Flight::default())?;
        Ok(())
    })?;
    Ok(app.build_headless(first)?)
}
fn flight(r: &Runner) -> LogicResult<&Flight> {
    r.resource::<Flight>()
        .ok_or_else(|| "missing observer".into())
}
fn tick(r: &mut Runner, events: &[InputEvent]) -> LogicResult {
    let request = FrameRequest::new(
        Duration::from_millis(50),
        events,
        LogicalViewport::new(960., 540.)?,
    );
    let FrameOutcome::Advanced(report) = r.advance_frame(request) else {
        return Err("rejected flight".into());
    };
    assert!(report.failure().is_none(), "{:?}", report.failure());
    assert_eq!(report.extracted_generation(), Some(r.world_generation()));
    Ok(())
}
fn tap(r: &mut Runner, key: PhysicalKeyCode) -> LogicResult {
    tick(
        r,
        &[
            InputEvent::key(key, Pressed),
            InputEvent::key(key, Released),
        ],
    )
}

#[test]
fn free_camera_separates_world_speed_from_optical_zoom() -> LogicResult {
    let mut r = start()?;
    let f = flight(&r)?;
    assert_eq!(f.forward().vec()?, Vec3::new(0., 0., -1.)?);
    let speed = SPEEDS[f.speed_index];
    let fov = f.fov;
    tick(
        &mut r,
        &[
            InputEvent::key(KeyW, Pressed),
            InputEvent::key(KeyD, Pressed),
            InputEvent::key(KeyE, Pressed),
        ],
    )?;
    let p = flight(&r)?.position;
    assert!(p.0 > 0. && p.1 > 0. && p.2 < 0.);
    assert!((p.len() - 0.05 * speed).abs() < 0.001);
    tick(
        &mut r,
        &[
            InputEvent::key(KeyW, Released),
            InputEvent::key(KeyD, Released),
            InputEvent::key(KeyE, Released),
            InputEvent::key(KeyZ, Pressed),
            InputEvent::mouse_wheel(ScrollDelta::lines(0., 2.)?),
        ],
    )?;
    let f = flight(&r)?;
    assert_eq!(f.position, p);
    assert!(SPEEDS[f.speed_index] > speed && f.fov < fov);
    tick(
        &mut r,
        &[
            InputEvent::key(KeyZ, Released),
            InputEvent::key(ArrowUp, Pressed),
        ],
    )?;
    assert!(flight(&r)?.forward().1 > 0.);
    tap(&mut r, KeyR)?;
    assert_eq!(flight(&r)?.position, D3::default());
    Ok(())
}

#[test]
fn clicking_the_moon_uses_the_press_position_and_orbit_preserves_range() -> LogicResult {
    let mut r = start()?;
    let view = LogicalViewport::new(960., 540.)?;
    let point = |x, y| PointerSample::new(LogicalScreenPosition::new(x, y), view);
    tick(
        &mut r,
        &[
            InputEvent::pointer_moved(point(251., 345.)?),
            InputEvent::mouse_button(MouseButton::Left, Pressed),
            InputEvent::pointer_moved(point(605., 260.)?),
            InputEvent::mouse_button(MouseButton::Left, Released),
        ],
    )?;
    assert_eq!(flight(&r)?.goal().name, "Kite");
    tap(&mut r, KeyC)?;
    let f = flight(&r)?;
    assert!(f.forward().dot((f.goal().position - f.position).unit()) > 0.9999);
    tap(&mut r, KeyG)?;
    for _ in 0..70 {
        tick(&mut r, &[])?;
    }
    let f = flight(&r)?;
    assert!(!f.travelling);
    let (range, p) = (f.distance(), f.position);
    assert!((range / f.goal().radius - 2.48).abs() < 0.00001);
    tap(&mut r, KeyO)?;
    for _ in 0..20 {
        tick(&mut r, &[])?;
    }
    let f = flight(&r)?;
    assert!(f.orbit && f.position != p);
    assert!((f.distance() - range).abs() < 0.00001);
    assert!(f.forward().dot((f.goal().position - f.position).unit()) > 0.9999);
    Ok(())
}

#[test]
fn interstellar_travel_crosses_scales_and_every_body_is_available_immediately() -> LogicResult {
    let mut r = start()?;
    for _ in 0..OBJECTS {
        let f = flight(&r)?;
        assert!(!f.goal().class.is_empty());
        assert!(!SYSTEMS[f.goal().system].is_empty());
        tap(&mut r, Tab)?;
    }
    assert!(flight(&r)?.goal().rings);
    tap(&mut r, Digit2)?;
    assert_eq!(flight(&r)?.selected, STARS[1]);
    assert!(flight(&r)?.distance() > LY);
    tap(&mut r, KeyG)?;
    let mut last = flight(&r)?.distance();
    for _ in 0..105 {
        tick(&mut r, &[])?;
        let next = flight(&r)?.distance();
        assert!(next <= last + 0.01);
        last = next;
    }
    let f = flight(&r)?;
    assert!(f.goal().star && !f.travelling && f.goal().name == "Nacre");
    assert!((last / f.goal().radius - 2.48).abs() < 0.00001);
    tap(&mut r, Digit3)?;
    tap(&mut r, KeyG)?;
    assert!(flight(&r)?.travelling);
    tick(&mut r, &[InputEvent::key(KeyS, Pressed)])?;
    assert!(!flight(&r)?.travelling);
    Ok(())
}

#[test]
fn slow_flight_still_moves_several_light_years_from_the_origin() -> LogicResult {
    let mut r = start()?;
    tap(&mut r, Digit3)?;
    tap(&mut r, KeyG)?;
    for _ in 0..105 {
        tick(&mut r, &[])?;
    }
    let start = flight(&r)?.position;
    assert!(start.len() > 5. * LY);
    let events = [
        InputEvent::mouse_wheel(ScrollDelta::lines(0., -100.)?),
        InputEvent::key(KeyS, Pressed),
    ];
    for i in 0..100 {
        let request = FrameRequest::new(
            Duration::from_millis(10),
            if i == 0 { &events } else { &[] },
            LogicalViewport::new(960., 540.)?,
        );
        let FrameOutcome::Advanced(report) = r.advance_frame(request) else {
            return Err("rejected movement".into());
        };
        assert!(report.failure().is_none());
    }
    let travel = (flight(&r)?.position - start).len();
    assert!(
        (travel - 0.1).abs() < 0.008,
        "travelled {travel} km in one second"
    );
    Ok(())
}

#[test]
fn light_year_step_stops_outside_the_selected_sphere() -> LogicResult {
    let mut r = start()?;
    tap(&mut r, KeyC)?;
    tick(
        &mut r,
        &[
            InputEvent::mouse_wheel(ScrollDelta::lines(0., 100.)?),
            InputEvent::key(KeyW, Pressed),
        ],
    )?;
    let f = flight(&r)?;
    assert_eq!(SPEEDS[f.speed_index], LY);
    assert!((f.distance() / f.goal().radius - 1.008).abs() < 0.00001);
    Ok(())
}

#[cfg(feature = "headless-text")]
#[path = "../examples/orbit_atlas/atlas.rs"]
mod atlas;
#[cfg(feature = "headless-text")]
#[path = "../examples/orbit_atlas/hud.rs"]
mod hud;
#[cfg(feature = "headless-text")]
#[path = "../examples/orbit_atlas/scene.rs"]
mod scene;

#[cfg(feature = "headless-text")]
#[test]
fn world_publishes_textured_geometry_and_can_hide_all_instruments() -> LogicResult {
    let (app, first) = scene::build()?;
    let mut r = app.build_headless(first)?;
    tick(&mut r, &[])?;
    let frame = r.extracted_frame().ok_or("missing projection")?;
    let space = frame.three_d().ok_or("missing 3D view")?;
    assert!(space.meshes().len() >= 6);
    assert!(
        space
            .meshes()
            .iter()
            .all(|m| m.visual().texture().is_some())
    );
    assert!(
        frame
            .resolved_screen_texts()
            .iter()
            .any(|l| l.text() == "Aurelia")
    );
    tap(&mut r, KeyH)?;
    let frame = r.extracted_frame().ok_or("missing projection")?;
    assert!(
        frame
            .resolved_screen_texts()
            .iter()
            .all(|label| label.text().is_empty())
    );
    tap(&mut r, KeyO)?;
    assert_ne!(
        r.extracted_frame()
            .and_then(|frame| frame.three_d())
            .ok_or("no orbit")?
            .view()
            .target(),
        Vec3::new(0., 0., -1.)?
    );
    Ok(())
}
