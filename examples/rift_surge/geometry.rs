//! Tiny model builder. Each facet owns its colors, so a hard edge stays sharp
//! even where two adjacent panels share the same model-space coordinates.
use sim_logic::prelude::*;

pub type Point = [f32; 3];
pub type Paint = [u8; 3];

pub const DARK: Paint = [15, 16, 21];
pub const STEEL: Paint = [58, 66, 70];
pub const SILVER: Paint = [159, 190, 204];
pub const ICE: Paint = [148, 242, 223];
pub const TEAL: Paint = [29, 121, 119];
pub const EMBER: Paint = [255, 79, 22];
pub const GOLD: Paint = [255, 221, 114];

pub fn tint(c: Paint, amount: f32) -> Paint {
    c.map(|v| (amount * v as f32) as u8)
}

pub fn mix(a: Paint, b: Paint, t: f32) -> Paint {
    std::array::from_fn(|i| (a[i] as f32 * (1. - t) + b[i] as f32 * t) as u8)
}

#[derive(Default)]
pub struct Shape {
    positions: Vec<Point>,
    colors: Vec<Paint>,
    indices: Vec<u32>,
}

impl Shape {
    pub fn finish(self) -> LogicResult<MeshAsset3d> {
        let positions = self
            .positions
            .into_iter()
            .map(|[x, y, z]| Vec3::new(x, y, z))
            .collect::<Result<_, _>>()?;
        let colors = self
            .colors
            .into_iter()
            .map(|[r, g, b]| Color::rgb8(r, g, b))
            .collect();
        let attributes = Mesh3dAttributes::new().with_vertex_colors(colors)?;
        Ok(MeshAsset3d::new(Mesh3d::with_attributes(
            positions,
            self.indices,
            vec![],
            attributes,
        )?)?)
    }

    pub fn facet(&mut self, points: [Point; 4], paints: [Paint; 4]) {
        let base = self.positions.len() as u32;
        self.positions.extend(points);
        self.colors.extend(paints);
        self.indices.extend([0, 1, 2, 0, 2, 3].map(|n| base + n));
    }

    // Join two rings of vertices. Local face shading is baked at construction.
    pub fn hull(&mut self, front: [Point; 4], back: [Point; 4], paint: Paint) {
        self.facet(front, [paint; 4]);
        self.facet(back, [tint(paint, 0.7); 4]);
        for (i, amount) in [0.42, 0.67, 1.36, 0.83].into_iter().enumerate() {
            let next = (i + 1) % 4;
            let lit = tint(paint, amount);
            let far = tint(lit, 0.79);
            self.facet(
                [front[i], front[next], back[next], back[i]],
                [lit, lit, far, far],
            );
        }
    }

    pub fn block(&mut self, [x, y, z]: Point, [w, h, d]: Point, paint: Paint) {
        let face = |z| {
            [
                [x - w * 0.5, y - h * 0.5, z],
                [x + w * 0.5, y - h * 0.5, z],
                [x + w * 0.5, y + h * 0.5, z],
                [x - w * 0.5, y + h * 0.5, z],
            ]
        };
        self.hull(face(z + d * 0.5), face(z - d * 0.5), paint);
    }

    pub fn brace(
        &mut self,
        a: [f32; 2],
        b: [f32; 2],
        z: f32,
        width: f32,
        depth: f32,
        paint: Paint,
    ) {
        let dir = Vec2::new(b[0] - a[0], b[1] - a[1]).normalized().perp() * (width * 0.5);
        let face = |z| {
            [
                [a[0] - dir.x(), a[1] - dir.y(), z],
                [b[0] - dir.x(), b[1] - dir.y(), z],
                [b[0] + dir.x(), b[1] + dir.y(), z],
                [a[0] + dir.x(), a[1] + dir.y(), z],
            ]
        };
        self.hull(face(z + depth * 0.5), face(z - depth * 0.5), paint);
    }

    pub fn ring(&mut self, center: Point, radii: [f32; 2], colors: [Paint; 2], parts: usize) {
        for i in 0..parts {
            self.arc(
                center,
                radii,
                colors,
                [i as f32 / parts as f32, (i + 1) as f32 / parts as f32],
            );
        }
    }

    // Angles are in turns. Each quadrilateral spans just one ring segment.
    pub fn arc(
        &mut self,
        [x, y, z]: Point,
        [inside, outside]: [f32; 2],
        [a, b]: [Paint; 2],
        angles: [f32; 2],
    ) {
        let point = |t: f32, radius: f32| {
            let (s, c) = (t * std::f32::consts::TAU).sin_cos();
            [x + c * radius, y + s * radius, z]
        };
        self.facet(
            [
                point(angles[0], inside),
                point(angles[1], inside),
                point(angles[1], outside),
                point(angles[0], outside),
            ],
            [a, a, b, b],
        );
    }
}

// Lathed metal about the model's Z axis. A narrow reflection along each
// bevel separates the barrel rings in silhouette, even under recoil.
impl Shape {
    pub fn sleeve(&mut self, [x, y, z]: Point, radius: f32, length: f32, base: Paint) {
        let point = |step: usize, depth: f32| {
            let (sn, cs) = (std::f32::consts::TAU * step as f32 / 24.).sin_cos();
            [x + radius * cs, y + radius * sn, z + depth]
        };
        for i in 0..24 {
            let a = i as f32 * std::f32::consts::TAU / 24.;
            let key = (a - 2.24).cos().max(0.);
            let rim = (a - 0.5).cos().max(0.).powi(10);
            let light = tint(base, 0.29 + 0.55 * key + 0.98 * key.powi(18));
            let reflection = mix(light, [253, 137, 80], rim * 0.57);
            let back = tint(reflection, 0.66);
            self.facet(
                [
                    point(i, 0.),
                    point(i + 1, 0.),
                    point(i + 1, -length),
                    point(i, -length),
                ],
                [back, back, reflection, reflection],
            );
        }
        self.ring(
            [x, y, z],
            [0.001, radius],
            [tint(base, 0.35), tint(base, 0.65)],
            24,
        );
        self.ring(
            [x, y, z + 0.0003],
            [radius * 0.94, radius],
            [tint(base, 0.66), tint(base, 1.6)],
            24,
        );
    }
}
