//! The scene uses one immutable texture, one orthographic camera and a bounded
//! set of sprite entities. One design unit represents one kilometre of flight.
use super::{
    atlas::*,
    game::{self, BOUNDARY, Control, Flight},
    hud,
};
use sim_logic::prelude::*;
use std::f32::consts::PI;

const SLOTS: usize = 240;
#[derive(Component)]
struct Slot(usize);

#[derive(Resource)]
struct Scene {
    image: ImageAssetId,
    items: Vec<(Vec2, WorldSpriteVisual)>,
}

// World +Y is up. Instrument coordinates below are relative to the top left.
fn screen(x: f32, y: f32) -> Vec2 {
    Vec2::new(x - 480., 270. - y)
}

pub fn cyan() -> Color {
    Color::rgb8(100, 238, 246)
}
pub fn gold() -> Color {
    Color::rgb8(255, 199, 112)
}
pub fn fog() -> Color {
    Color::rgb8(171, 198, 224)
}
pub fn mint() -> Color {
    Color::rgb8(114, 255, 178)
}

impl Scene {
    fn sprite(
        &mut self,
        region: Region,
        p: Vec2,
        size: Vec2,
        angle: f32,
        color: Color,
    ) -> LogicResult {
        let (x, y, w, h) = region;
        let mut sprite = WorldSpriteVisual::new(self.image, size)?;
        sprite.set_source_region(Some(ImageRegion::new(
            x as u32, y as u32, w as u32, h as u32,
        )?))?;
        sprite.set_order(Layer::DEFAULT, self.items.len() as i32);
        // Solid markers use a small white swatch with no filtering near its border.
        if region != SOLID {
            sprite.set_filter(ImageFilter::Linear);
        }
        sprite.set_rotation(angle)?;
        sprite.set_tint(color)?;
        self.items.push((p, sprite));
        Ok(())
    }

    fn dot(&mut self, p: Vec2, radius: f32, color: Color) -> LogicResult {
        self.sprite(POINT, p, Vec2::splat(radius * 2.3), 0., color)
    }

    fn bar(&mut self, x: f32, y: f32, w: f32, h: f32, ink: Color) -> LogicResult {
        if w > 0. {
            self.sprite(
                SOLID,
                screen(x + w * 0.5, y + h * 0.5),
                Vec2::new(w, h),
                0.,
                ink,
            )?;
        }
        Ok(())
    }

    fn heavens(&mut self, f: &Flight) -> LogicResult {
        let tone = [
            Color::WHITE,
            Color::rgb8(165, 254, 230),
            Color::rgb8(255, 187, 171),
        ][f.system];
        self.sprite(SKY, -f.position * 0.034, Vec2::new(1200., 680.), 0., tone)?;
        if let Some((_, sky)) = self.items.last_mut() {
            sky.set_flips(f.system == 1, f.system == 2);
        }
        // Brighter foreground stars scroll faster. A jump stretches them
        // into rays aligned with the vanishing point at the nose of the ship.
        let jump = (PI * f.warp).sin().max(0.);
        for i in 0..82 {
            let u = sample(i, 72);
            let v = sample(i, 76);
            let depth = sample(i, 85);
            let drift = f.position * (0.07 + depth * 0.54);
            let p = Vec2::new(
                (u * 1060. - drift.x()).rem_euclid(1060.) - 530.,
                (v * 640. - drift.y()).rem_euclid(640.) - 320.,
            );
            let twinkle = (f.time * 1.9 + u * 50.).sin() * 0.15 + 0.7;
            let tint = if i % 5 == 0 { gold() } else { fog() };
            if f.warp > 0. {
                let ray = p * (1. + 0.75 * jump);
                self.sprite(
                    PLUME,
                    ray,
                    Vec2::new(12. + jump * 200., 4. + jump * 8.),
                    p.y().atan2(p.x()),
                    Color::WHITE.with_alpha(twinkle),
                )?;
            } else if i % 7 == 0 {
                self.sprite(
                    SPARK,
                    p,
                    Vec2::splat(14. + depth * 18.),
                    0.,
                    tint.with_alpha(twinkle),
                )?;
            } else {
                self.dot(p, 0.65 + depth * 0.75, tint.with_alpha(twinkle))?;
            }
        }
        Ok(())
    }

    fn planets(&mut self, f: &Flight) -> LogicResult {
        for (i, planet) in f.planets.iter().enumerate() {
            let offset = planet.position - f.position;
            let size = Vec2::new(480., 288.) * (planet.radius / 104.);
            let phase = f.time * 0.074 + i as f32 * 1.76 + 2.49;
            let moon = offset + Vec2::new(phase.cos(), phase.sin() * 0.56) * (planet.radius * 1.72);
            let satellite = Vec2::splat(planet.radius * 0.48);
            if phase.sin() < 0. {
                self.sprite(MOON, moon, satellite, 0., Color::WHITE)?;
            }
            self.sprite(surface(planet.id), offset, size, 0., Color::WHITE)?;
            if phase.sin() >= 0. {
                self.sprite(MOON, moon, satellite, 0., Color::WHITE)?;
            }
        }
        Ok(())
    }

    fn course(&mut self, f: &Flight) -> LogicResult {
        let p = f.goal();
        let d = p.position - f.position;
        let dir = d.normalized();
        let distance = d.length();
        let ink = if f.charted[p.id] { mint() } else { gold() };
        let visible = (distance - p.radius - 6.).clamp(0., 490.);
        let skip = (f.time * 22.).rem_euclid(15.);
        for i in 0..28 {
            let along = 55. + i as f32 * 15. + skip;
            if along < visible {
                self.dot(dir * along, 2.6, Color::rgb8(35, 18, 41).with_alpha(0.72))?;
                self.dot(dir * along, 1.45, ink)?;
            }
        }
        if d.x().abs() > 425. || d.y().abs() > 170. {
            let reach = (396. / dir.x().abs()).min(145. / dir.y().abs());
            let marker = dir * reach;
            self.sprite(
                BEACON,
                marker,
                Vec2::splat(24.),
                dir.y().atan2(dir.x()),
                ink,
            )?;
        } else if distance > p.radius + 47. {
            let pin = dir * (distance - p.radius - 5.);
            self.sprite(SOLID, pin, Vec2::splat(10.), PI * 0.25, ink)?;
            self.sprite(
                SOLID,
                pin,
                Vec2::splat(5.),
                PI * 0.25,
                Color::rgb8(36, 23, 37),
            )?;
        }
        if f.scan > 0. {
            self.sprite(
                RIPPLE,
                d,
                Vec2::splat(p.radius * (2.1 + f.scan * 0.7)),
                f.time * 0.74,
                cyan(),
            )?;
        }
        Ok(())
    }

    fn craft(&mut self, f: &Flight) -> LogicResult {
        let engine = f.heading();
        let burn = 0.25 + 0.75 * f.thrust.max(f.warp);
        let length = 20. + (52. + (f.time * 24.).sin() * 7.) * burn;
        for side in [-1., 1.] {
            let nozzle = engine * (-25.) + engine.perp() * (9.6 * side);
            self.sprite(
                PLUME,
                nozzle - engine * (length * 0.49),
                Vec2::new(length, 18. + 16. * burn),
                f.angle,
                Color::WHITE,
            )?;
            self.sprite(
                SPARK,
                nozzle,
                Vec2::splat(21. + 10. * burn),
                f.angle,
                cyan(),
            )?;
        }
        if f.velocity.length() > 5. {
            let direction = f.velocity.normalized();
            for i in 0..20 {
                let age = (f.time * 1.9 + sample(i, 60)).fract();
                let side = if i % 2 == 0 { 1. } else { -1. };
                let smoke = engine * (-25.)
                    + engine.perp() * (9.6 * side + age * 12. * (sample(i, 8) - 0.5))
                    - direction * (age * f.velocity.length() * 0.45);
                self.dot(smoke, 1.3, cyan().with_alpha((1. - age) * 0.68))?;
            }
        }
        self.sprite(HULL, Vec2::ZERO, Vec2::new(75., 50.), f.angle, Color::WHITE)
    }

    fn cockpit(&mut self, f: &Flight) -> LogicResult {
        for sign in [-1., 1.] {
            self.sprite(
                FADE,
                Vec2::new(0., sign * 198.),
                Vec2::new(1200., 152.),
                if sign < 0. { PI } else { 0. },
                Color::WHITE,
            )?;
        }
        self.sprite(EMBLEM, screen(49., 43.), Vec2::splat(48.), 0., Color::WHITE)?;
        for i in 0..game::TOTAL {
            let x = 405. + (i * 16 + i / 3 * 5) as f32;
            let color = if f.charted[i] {
                mint()
            } else if f.goal().id == i {
                gold()
            } else {
                fog().with_alpha(0.36)
            };
            self.bar(x, 50., 12., 3., color)?;
        }

        let radar = screen(875., 83.);
        self.sprite(RADAR, radar, Vec2::splat(138.), 0., Color::WHITE)?;
        let scale = 56. / BOUNDARY;
        for (i, p) in f.planets.iter().enumerate() {
            let point = radar + p.position * scale;
            let color = if f.charted[p.id] {
                mint()
            } else if i == f.target {
                gold()
            } else {
                fog()
            };
            self.dot(point, 3., color)?;
            if i == f.target {
                self.sprite(RIPPLE, point, Vec2::splat(16.), f.time, color)?;
            }
        }
        self.sprite(
            BEACON,
            radar + f.position * scale,
            Vec2::splat(11.),
            f.angle,
            cyan(),
        )?;
        if f.complete() || f.warp > 0. {
            self.bar(0., 0., 960., 540., Color::rgb8(3, 8, 24).with_alpha(0.58))?;
            self.sprite(
                EMBLEM,
                screen(480., 183.),
                Vec2::splat(72.),
                f.time * 0.17,
                Color::WHITE,
            )?;
            return Ok(());
        }
        for i in 0..20 {
            let ink = if i as f32 * 5. < f.fuel {
                if f.fuel < 25. { gold() } else { cyan() }
            } else {
                fog().with_alpha(0.25)
            };
            self.bar(32. + i as f32 * 10., 459., 8., 5., ink)?;
        }
        if f.scan > 0. {
            self.bar(355., 318., 250., 4., fog().with_alpha(0.36))?;
            self.bar(355., 318., 250. * f.scan, 4., cyan())?;
        }
        if f.notice_time > 0. {
            self.sprite(
                TAG,
                screen(480., 111.),
                Vec2::new(342., 32.),
                0.,
                Color::WHITE,
            )?;
        }
        if let Some(tag) = hud::target_tag(f) {
            self.sprite(TAG, tag, Vec2::new(185., 27.), 0., Color::WHITE)?;
        }
        self.bar(0., 486., 960., 54., Color::rgb8(4, 10, 26).with_alpha(0.87))?;
        self.bar(26., 486., 908., 1., fog().with_alpha(0.22))?;
        for (_, _, x, w) in hud::KEYS {
            self.bar(x, 501., w, 24., fog().with_alpha(0.16))?;
            self.bar(x, 524., w, 1., cyan().with_alpha(0.35))?;
        }
        Ok(())
    }

    fn draw(&mut self, f: &Flight) -> LogicResult {
        self.items.clear();
        self.heavens(f)?;
        if f.warp == 0. {
            self.planets(f)?;
            if !f.complete() {
                self.course(f)?;
            }
        }
        self.craft(f)?;
        self.cockpit(f)?;
        if self.items.len() > SLOTS {
            return Err("Orbit Atlas exceeded its sprite slots".into());
        }
        Ok(())
    }
}

fn animate(
    flight: Res<Flight>,
    mut scene: ResMut<Scene>,
    mut slots: Query<(&Slot, &mut Transform2d, &mut WorldSpriteVisual)>,
) -> LogicResult {
    scene.draw(&flight)?;
    for (slot, mut pose, mut sprite) in &mut slots {
        let Some(&(position, visual)) = scene.items.get(slot.0) else {
            if sprite.tint() != Color::TRANSPARENT {
                sprite.set_tint(Color::TRANSPARENT)?;
            }
            continue;
        };
        // Indices in this painter's list can be reassigned between frames.
        // Never interpolate a dot into the ship or a moon into a label.
        if pose.translation() != position {
            pose.teleport(position)?;
        }
        if *sprite != visual {
            *sprite = visual;
        }
    }
    Ok(())
}

pub fn build() -> LogicResult<(Application<Control>, WorldFactoryId)> {
    let mut config = AppConfig::default();
    config.set_entity_limit(320)?;
    config.update_render_limits(|limits| {
        limits
            .with_max_world_sprites(SLOTS)
            .with_frame_limits(FrameLimits::new(
                128,
                2048,
                48_000,
                32 << 20,
                64 << 20,
                2048,
            ))
    });
    hud::configure(&mut config);
    let mut app = Application::new(config)?;
    game::install(&mut app)?;
    app.approve_component::<Slot>()?;
    let image = app.register_image_rgba8(WIDTH as u32, HEIGHT as u32, &pixels())?;
    let captions = hud::captions(&mut app)?;
    let camera = ActiveCamera2d::centered(1.)?;
    let background = WorldBackground::new(Color::rgb8(3, 8, 24))?;
    let mut scene = Scene {
        image,
        items: Vec::with_capacity(SLOTS),
    };
    scene.draw(&Flight::default())?;
    let mut blank = WorldSpriteVisual::new(image, Vec2::ONE)?;
    blank.set_tint(Color::TRANSPARENT)?;
    let start = app.register_world("Orbit Atlas", move |world| {
        world.spawn(camera)?;
        world.insert_resource(background)?;
        world.insert_resource(Flight::default())?;
        world.insert_resource(Scene {
            image,
            items: Vec::with_capacity(SLOTS),
        })?;
        for slot in 0..SLOTS {
            let (p, sprite) = scene
                .items
                .get(slot)
                .copied()
                .unwrap_or((Vec2::ZERO, blank));
            let pose = Transform2d::new(p).map_err(|e| WorldBuildError::user(e.to_string()))?;
            world.spawn((Slot(slot), pose, sprite))?;
        }
        captions.spawn(world)?;
        Ok(())
    })?;
    app.add_fallible_fixed_system(animate);
    Ok((app, start))
}
