//! The controls use the same rectangles as hit testing in game.rs.

use super::*;

pub(super) fn paint(
    canvas: &mut Canvas,
    game: &Campaign,
    map: &Atlas,
    hover: Option<Target>,
) -> LogicResult {
    let player = game.tiles[game.selected];
    let title = match game.phase {
        Phase::Ready => "PLAY",
        Phase::Running => "PAUSE",
        Phase::Paused => "RESUME",
        Phase::Victory => "VICTORY",
        Phase::Defeat => "DEFEAT",
    };
    canvas.rect(0., 0., 1280., TOP, INK, 0.)?;
    canvas.rect(960., TOP, 320., 576., PANEL, 0.)?;
    canvas.rect(0., 648., 1280., 72., INK, 0.)?;
    canvas.rect(0., TOP - 2., 1280., 2., RULE, 0.)?;
    canvas.rect(0., 648., 1280., 2., RULE, 0.)?;

    // Standards flying above the three battlements.
    for (i, h) in [21., 33., 26.].into_iter().enumerate() {
        canvas.rect(
            24. + i as f32 * 10.,
            51. - h,
            7.,
            h,
            if i == 1 { GOLD } else { COLORS[PLAYER] },
            1.,
        )?;
    }
    canvas.text(67., 44., LARGE, Left, PAPER, "BORDERLINES");
    for (x, title, value) in [
        (281., "YOUR ARMY", game.army_size(PLAYER).to_string()),
        (
            423.,
            "STEEL",
            format!("{}  +{}/day", game.steel[PLAYER], game.income(PLAYER)),
        ),
        (
            581.,
            "SUPPLY",
            format!("{} / {GOAL} linked", game.linked_count(PLAYER)),
        ),
        (724., "DAY", format!("{:02}", 1 + game.tick / DAY)),
    ] {
        canvas.rect(x - 20., 17., 1., 37., RULE, 0.)?;
        canvas.text(x, 29., SMALL, Left, MUTED, title);
        canvas.text(x, 52., BODY, Left, PAPER, value);
    }
    let progress = (game.tick % DAY) as f32 / DAY as f32;
    canvas.rect(724., 59., 64., 2., RULE, 0.)?;
    canvas.rect(724., 59., (64. * progress).max(1.), 2., GOLD, 0.)?;

    let center = Vec2::new(64., TOP + 59.);
    for i in 0..8 {
        let angle = std::f32::consts::FRAC_PI_4 * i as f32;
        let direction = Vec2::new(angle.sin(), -angle.cos());
        let length = if i % 2 == 0 { 23. } else { 12. };
        canvas.line(
            center,
            center + direction * length,
            if i == 0 { 3. } else { 1. },
            if i == 0 { GOLD } else { MUTED },
        )?;
    }
    canvas.text(64., TOP + 29., SMALL, Center, GOLD, "N");
    canvas.text(24., 625., SMALL, Left, MUTED, "MERIDIAN COAST");

    // Inspect a province. A permanent race table survives a change of selection.
    let status = if game.finished() {
        "CAMPAIGN OVER"
    } else if game.selected == CAPITALS[PLAYER] {
        "YOUR CAPITAL"
    } else if player.linked {
        "YOUR PROVINCE"
    } else {
        "SUPPLY CUT"
    };
    canvas.text(984., 103., SMALL, Left, COLORS[PLAYER], status);
    canvas.text(
        1256.,
        103.,
        SMALL,
        Right,
        MUTED,
        if player.mill && player.linked {
            "MILL  +3"
        } else if player.mill {
            "MILL IDLE"
        } else {
            "NO MILL"
        },
    );
    canvas.text(
        984.,
        139.,
        LARGE,
        Left,
        PAPER,
        if game.finished() {
            title
        } else {
            TOWNS[game.selected].0
        },
    );
    canvas.text(
        1256.,
        138.,
        BODY,
        Right,
        GOLD,
        format!("{} troops", player.troops),
    );
    let supply = if game.finished() {
        "Restart to play again."
    } else if !player.linked {
        "Isolated. Losing 1 troop per day."
    } else if game.selected == CAPITALS[PLAYER] {
        "In supply. Capital defense +4."
    } else {
        "In supply from Veyra."
    };
    canvas.text(984., 168., BODY, Left, MUTED, supply);
    canvas.rect(984., 187., 272., 1., RULE, 0.)?;
    canvas.text(984., 216., SMALL, Left, MUTED, "SEND ARMY");
    let status = if let Some(army) = game.routes[game.selected] {
        format!("{} to {}", army.troops, TOWNS[army.target].0)
    } else {
        format!("{} troops", game.column(game.selected, game.percent))
    };
    canvas.text(1256., 216., BODY, Right, PAPER, status);

    for button in BUTTONS {
        let action = button.action;
        let (caption, active, available) = match action {
            Action::Pause => (title.into(), game.phase != Phase::Running, !game.finished()),
            Action::Speed(rate) => (format!("{rate}x"), rate == game.speed, true),
            Action::Send(pct) => (format!("{pct}%"), pct == game.percent, true),
            Action::Recruit => (
                format!("Q     Recruit +{SQUAD}         {RECRUIT_COST} steel"),
                false,
                player.linked && game.steel[PLAYER] >= RECRUIT_COST,
            ),
            Action::Mill if player.mill => (
                if player.linked {
                    "Mill operational"
                } else {
                    "Mill isolated"
                }
                .into(),
                false,
                false,
            ),
            Action::Mill => (
                format!("F     Build mill          {MILL_COST} steel"),
                false,
                player.linked && game.steel[PLAYER] >= MILL_COST,
            ),
            Action::Restart => ("Restart".into(), game.finished(), true),
            _ => unreachable!(),
        };
        let enabled = available && (!game.finished() || action == Action::Restart);
        let fill = if !enabled {
            INK
        } else if active && action == Action::Pause {
            GOLD
        } else if active {
            COLORS[PLAYER]
        } else if hover == Some(Target::Button(action)) {
            0x496877
        } else {
            RULE
        };
        let tint = if !enabled {
            MUTED
        } else if active {
            INK
        } else {
            PAPER
        };
        canvas.rect(button.x, button.y, button.width, button.height, fill, 6.)?;
        canvas.text(
            button.x + 0.5 * button.width,
            button.y + 0.5 * button.height + 5.5,
            BODY,
            Center,
            tint,
            caption,
        );
    }

    canvas.rect(984., 397., 272., 1., RULE, 0.)?;
    canvas.text(
        984.,
        424.,
        SMALL,
        Left,
        MUTED,
        format!("RACE TO {GOAL} LINKED PROVINCES"),
    );
    for (side, &capital) in CAPITALS.iter().enumerate() {
        let total = game.linked_count(side);
        let y = 454. + 41. * side as f32;
        canvas.rect(984., y - 13., 13., 13., COLORS[side], 3.)?;
        canvas.text(
            1007.,
            y - 1.,
            BODY,
            Left,
            if total > 0 { PAPER } else { MUTED },
            if side == PLAYER {
                "Veyra  (you)"
            } else {
                TOWNS[capital].0
            },
        );
        canvas.text(
            1256.,
            y - 1.,
            BODY,
            Right,
            COLORS[side],
            if total == 0 {
                "Out".into()
            } else {
                total.to_string()
            },
        );
        canvas.rect(984., y + 8., 272., 4., RULE, 2.)?;
        if total > 0 {
            canvas.rect(
                984.,
                y + 8.,
                272. * (total.min(GOAL) as f32 / GOAL as f32),
                4.,
                COLORS[side],
                2.,
            )?;
        }
    }
    canvas.text(
        984.,
        624.,
        SMALL,
        Left,
        GOLD,
        "★  Capital       ■  Mill       Sand = neutral",
    );

    let advice = match hover {
        Some(Target::Land(to)) if !game.finished() && to != game.selected => hint(game, map, to),
        Some(Target::Button(Action::Mill)) if !game.finished() => {
            "A connected mill adds 3 steel and 1 local troop each day.".into()
        }
        Some(Target::Button(Action::Recruit)) if !game.finished() => {
            "Recruit trained troops directly into the selected province.".into()
        }
        _ => game.message.clone(),
    };
    let banner = match game.phase {
        Phase::Running => "LIVE",
        Phase::Ready => "FIRST ORDER",
        Phase::Paused => "PAUSED",
        _ => title,
    };
    canvas.text(24., 678., BODY, Left, GOLD, banner);
    canvas.text(174., 678., BODY, Left, PAPER, advice);
    canvas.text(24., 704., SMALL, Left, MUTED, "Click teal to select    /    Click a neighbor to attack    /    Right-click a friendly neighbor to transfer");
    canvas.text(
        1256.,
        704.,
        SMALL,
        Right,
        MUTED,
        "Space  Pause     1 2 3  Speed     R  Restart     Esc  Exit",
    );
    Ok(())
}

fn hint(game: &Campaign, map: &Atlas, to: usize) -> String {
    let name = TOWNS[to].0;
    let from = game.selected;
    let sent = game.column(from, game.percent);
    if game.tiles[to].owner == PLAYER {
        return if map.borders[from][to] {
            format!(
                "{name} is yours. Click to select or right-click to send {sent} reinforcements."
            )
        } else {
            format!("Click to select {name}.")
        };
    }
    if !map.borders[from][to] {
        return format!(
            "{name} is beyond reach. Choose a province with a gold border on its counter."
        );
    }
    if game.routes[from].is_some() {
        return format!(
            "An army is on the road from {}. Choose another source.",
            TOWNS[from].0
        );
    }
    if !game.tiles[from].linked {
        return "No supply line. Reconnect this province before attacking.".into();
    }
    let guard = game.guard(to);
    let forecast = if sent > guard {
        "Capture"
    } else {
        "Defenders hold"
    };
    format!(
        "{name}    /    Attack {sent} vs defense {guard}    /    {forecast} if troop numbers stay the same."
    )
}
