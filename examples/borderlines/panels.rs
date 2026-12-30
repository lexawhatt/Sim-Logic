//! Keep the center of the chart free for borders and balances.
use super::*;

pub(super) fn paint(canvas: &mut Canvas, game: &Campaign, map: &Atlas) -> LogicResult {
    let count = game.area[PLAYER];
    let share = |area: usize| format!("{:.1}%", area as f32 * 100. / map.size as f32);
    let mut rank: [usize; SIDES] = std::array::from_fn(|i| i);
    rank.sort_by_key(|&i| std::cmp::Reverse(game.area[i]));
    let place = rank.iter().position(|&i| i == PLAYER).unwrap() + 1;
    let alive = SIDES - game.eliminated as usize;
    let clock = game.tick / SECOND;
    canvas.text(23., 37., LARGE, Left, PAPER, "BORDERLINES");
    canvas.text(24., 60., SMALL, Left, MUTED, "M E R I D I A N   C O A S T");
    canvas.rect(24., 76., 165., 2., RULE, 0.)?;
    canvas.rect(
        24.,
        76.,
        (count as f32 / map.size as f32 * 165. * 100. / GOAL as f32).min(165.),
        2.,
        COLORS[PLAYER],
        0.,
    )?;
    canvas.text(
        23.,
        102.,
        BODY,
        Left,
        COLORS[PLAYER],
        format!("{}   /   {GOAL}% to win", share(count)),
    );
    canvas.text(
        23.,
        126.,
        SMALL,
        Left,
        PAPER,
        format!("{:02}:{:02}      {alive} alive", clock / 60, clock % 60),
    );

    canvas.rect(1030., 17., 230., 143., INK, 0.)?;
    canvas.rect(1030., 17., 3., 143., COLORS[PLAYER], 0.)?;
    canvas.text(1048., 41., SMALL, Left, MUTED, "COAST LEADERS");
    canvas.text(
        1245.,
        41.,
        SMALL,
        Right,
        COLORS[PLAYER],
        format!("YOU   #{place}"),
    );
    for (row, &side) in rank.iter().take(4).enumerate() {
        if game.area[side] == 0 {
            break;
        }
        let y = 69. + row as f32 * 25.;
        canvas.rect(1048., y - 11., 11., 11., COLORS[side], 0.)?;
        canvas.text(1071., y, BODY, Left, COLORS[side], NAMES[side]);
        canvas.text(1245., y, BODY, Right, PAPER, share(game.area[side]));
    }
    canvas.rect(0., 640., 1280., 80., INK, 0.)?;
    canvas.rect(0., 640., 1280., 2., RULE, 0.)?;
    canvas.text(23., 668., SMALL, Left, MUTED, "RESERVE");
    canvas.text(23., 701., LARGE, Left, COLORS[PLAYER], game.reserve[PLAYER]);
    canvas.text(
        108.,
        700.,
        BODY,
        Left,
        PAPER,
        format!("+{}/s", game.income(PLAYER)),
    );
    canvas.rect(194., 656., 1., 49., RULE, 0.)?;
    canvas.text(215., 668., SMALL, Left, MUTED, "SEND");
    canvas.text(215., 701., LARGE, Left, GOLD, format!("{}%", game.percent));
    let amount = (game.reserve[PLAYER] * game.percent / 100).max(1);
    canvas.text(
        SLIDER,
        669.,
        SMALL,
        Left,
        PAPER,
        format!(
            "{} troops",
            if game.reserve[PLAYER] >= 2 { amount } else { 0 }
        ),
    );
    canvas.text(
        SLIDER + TRACK,
        669.,
        SMALL,
        Right,
        MUTED,
        "Drag    /    1   2   3   4",
    );
    let fill = TRACK * game.percent as f32 / 100.;
    canvas.rect(SLIDER, 686., TRACK, 9., RULE, 0.)?;
    canvas.rect(SLIDER, 686., fill, 9., GOLD, 0.)?;
    for i in 1..5 {
        canvas.rect(SLIDER + TRACK * i as f32 / 5., 686., 2., 9., INK, 0.)?;
    }
    canvas.rect(SLIDER + fill - 5., 679., 10., 23., PAPER, 1.)?;
    let line = if game.phase == Phase::Paused {
        "Paused   /   Plan your next move".into()
    } else if let Some(wave) = game.waves[PLAYER] {
        let name = if wave.target >= SIDES {
            "Open land"
        } else {
            NAMES[wave.target]
        };
        format!("{name}    /    {} advancing", wave.strength)
    } else {
        game.message.to_string()
    };
    let title = match game.phase {
        Phase::Ready => "Play",
        Phase::Running => "Pause",
        Phase::Paused => "Resume",
        _ => "End",
    };
    canvas.text(716., 672., BODY, Left, PAPER, line);
    canvas.text(
        716.,
        699.,
        SMALL,
        Left,
        MUTED,
        "Right-click recalls    /    Space pauses",
    );
    for (x, width, name) in [(1040., 115., title), (1165., 100., "Restart")] {
        canvas.rect(
            x,
            659.,
            width,
            43.,
            if x == 1040. { COLORS[PLAYER] } else { PANEL },
            1.,
        )?;
        canvas.text(
            x + width * 0.5,
            686.,
            BODY,
            Center,
            if x == 1040. { INK } else { PAPER },
            name,
        );
    }
    if game.finished() {
        let (banner, help) = match game.phase {
            Phase::Victory => (
                "Coast secured",
                "You control the Meridian Coast. Press R to replay.",
            ),
            _ => ("Coast lost", "Press R to try a new opening."),
        };
        canvas.rect(426., 265., 428., 110., INK, 0.)?;
        canvas.rect(426., 265., 428., 3., GOLD, 0.)?;
        canvas.text(640., 313., LARGE, Center, GOLD, banner);
        canvas.text(640., 347., BODY, Center, PAPER, help);
    }
    Ok(())
}
