//! A small box modeler. Vertex colors give the top and two sides separate
//! shades. A static collection of boxes costs one mesh instance.
use crate::model::Point;
use sim_logic::prelude::*;

pub fn color(rgb: u32) -> Color {
    let [_, r, g, b] = rgb.to_be_bytes();
    Color::rgb8(r, g, b)
}

pub fn transform([x, y, z]: Point, pitch: f32, yaw: f32, size: f32) -> LogicResult<Transform3d> {
    Ok(Transform3d::new(
        Vec3::new(x, y, z)?,
        Rotation3d::from_euler_xyz(pitch, yaw, 0.0)?,
        Vec3::new(size, size, size)?,
    )?)
}

#[derive(Default)]
pub struct Model {
    vertices: Vec<Vec3>,
    indices: Vec<u32>,
    colors: Vec<Color>,
}

impl Model {
    /// A strip of sky between two heights. Angles increase toward +Z, so
    /// the four vertices wind toward the camera at the center of the strip.
    pub fn sky_strip(
        &mut self,
        radius: f32,
        arc: [f32; 2],
        heights: [f32; 2],
        tints: [u32; 2],
    ) -> LogicResult {
        let i = self.vertices.len() as u32;
        for (side, level) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
            let (s, c) = arc[side].sin_cos();
            self.vertices
                .push(Vec3::new(c * radius, heights[level], s * radius)?);
            self.colors.push(color(tints[level]));
        }
        self.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
        Ok(())
    }

    pub fn brick(&mut self, center: Point, size: Point, rgb: u32) -> LogicResult {
        let [x, y, z] = center;
        let [a, b, c] = size.map(|v| v * 0.5);
        let corners = [
            Vec3::new(x - a, y - b, z - c)?,
            Vec3::new(x + a, y - b, z - c)?,
            Vec3::new(x - a, y + b, z - c)?,
            Vec3::new(x + a, y + b, z - c)?,
            Vec3::new(x - a, y - b, z + c)?,
            Vec3::new(x + a, y - b, z + c)?,
            Vec3::new(x - a, y + b, z + c)?,
            Vec3::new(x + a, y + b, z + c)?,
        ];
        let paint = color(rgb);
        for (face, shade) in [
            ([2, 6, 7, 3], 1.0),
            ([4, 5, 7, 6], 0.72),
            ([5, 1, 3, 7], 0.41),
            ([0, 4, 6, 2], 0.53),
            ([1, 0, 2, 3], 0.43),
            ([0, 1, 5, 4], 0.31),
        ] {
            let tint = Color::rgb(
                paint.red() * shade,
                paint.green() * shade,
                paint.blue() * shade,
            );
            let i = self.vertices.len() as u32;
            self.vertices.extend(face.map(|n| corners[n]));
            self.colors.extend([tint; 4]);
            self.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
        }
        Ok(())
    }

    pub fn asset(self) -> LogicResult<MeshAsset3d> {
        let attributes = Mesh3dAttributes::new().with_vertex_colors(self.colors)?;
        let mesh = Mesh3d::with_attributes(self.vertices, self.indices, Vec::new(), attributes)?;
        Ok(MeshAsset3d::new(mesh)?)
    }

    pub fn finish(self) -> LogicResult<MeshVisual3d> {
        Ok(MeshVisual3d::new(
            self.asset()?,
            Transform3d::IDENTITY,
            Color::WHITE,
        )?)
    }
}
