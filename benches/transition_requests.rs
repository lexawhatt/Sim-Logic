//! End-to-end cost of validation, arbitration and World installation.
use sim_logic::prelude::*;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Source {
    Distinct,
    Repeated,
    Keyboard,
}

fn run(count: usize, source: Source) -> LogicResult {
    let mut config = AppConfig::default();
    config.set_input_event_limit(4096)?;
    let mut app = Application::<u8>::new(config)?;
    app.bind_key(PhysicalKeyCode::Enter, 1)?;
    let camera = ActiveCamera2d::centered(1.)?;
    let destination = app.register_world("destination", move |world| {
        world.spawn(camera)?;
        Ok(())
    })?;
    let origin = app.register_world("origin", move |world| {
        world.spawn(camera)?;
        Ok(())
    })?;
    app.add_fallible_frame_system(
        move |input: FrameInput<u8>, mut cmds: Commands| -> LogicResult {
            match source {
                Source::Keyboard => {
                    for edge in input.edges() {
                        cmds.replace_world(edge.intent(), destination)?;
                    }
                }
                Source::Repeated | Source::Distinct => {
                    let first = cmds.new_transition_intent()?;
                    for i in 0..count {
                        let intent = if i == 0 || source == Source::Repeated {
                            first
                        } else {
                            cmds.new_transition_intent()?
                        };
                        cmds.replace_world(intent, destination)?;
                    }
                }
            }
            Ok(())
        },
    );
    let mut runner = app.build_headless(origin)?;
    let viewport = LogicalViewport::new(640., 480.)?;
    let keys = |offset: usize| {
        (0..count)
            .map(|i| {
                let state = if (i + offset).is_multiple_of(2) {
                    ButtonState::Pressed
                } else {
                    ButtonState::Released
                };
                InputEvent::key(PhysicalKeyCode::Enter, state)
            })
            .collect::<Vec<_>>()
    };
    let keyboard = [keys(0), keys(1)];
    let mut times = [Duration::ZERO; 11];
    for i in 0..14 {
        let events: &[InputEvent] = if source == Source::Keyboard {
            &keyboard[(count * i) % 2]
        } else {
            &[]
        };
        let t = Instant::now();
        let outcome = runner.advance_frame(FrameRequest::new(Duration::ZERO, events, viewport));
        let elapsed = t.elapsed();
        let FrameOutcome::Advanced(report) = outcome else {
            return Err(format!("{outcome:?}").into());
        };
        let FrameTransition::Committed {
            target, warning, ..
        } = report.transition()
        else {
            return Err(format!("{report:?}").into());
        };
        assert!(report.failure().is_none());
        assert_eq!(*target, destination);
        let distinct = if source == Source::Repeated { 1 } else { count };
        assert_eq!(
            warning.map(|w| w.distinct_intents()),
            (distinct > 1).then_some(distinct)
        );
        if i >= 3 {
            times[i - 3] = elapsed;
        }
    }
    times.sort_unstable();
    println!(
        "source={source:?} n={count} median_us={} min_us={} max_us={}",
        times[5].as_micros(),
        times[0].as_micros(),
        times[10].as_micros()
    );
    Ok(())
}
fn main() -> LogicResult {
    if std::env::args().any(|a| a == "--bench") {
        for source in [Source::Distinct, Source::Repeated, Source::Keyboard] {
            for count in [1, 64, 256, 1024, 2048, 4096] {
                run(count, source)?;
            }
        }
    }
    Ok(())
}
