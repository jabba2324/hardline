//! Pointy-top hex grid in axial coordinates, laid out on the XZ plane.
//!
//! One world unit is one hex circumradius. Storage uses "odd-r" offset
//! coordinates (col, row) so the map is a rectangle; logic uses axial (q, r).

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

pub const SQRT3: f32 = 1.732_050_8;
/// Distance between opposite flat sides of a hex.
pub const HEX_WIDTH: f32 = SQRT3;

/// Written as `[q, r]` in messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(from = "(i32, i32)", into = "(i32, i32)")]
pub struct Hex {
    pub q: i32,
    pub r: i32,
}

pub const DIRECTIONS: [Hex; 6] = [
    Hex { q: 1, r: 0 },
    Hex { q: 1, r: -1 },
    Hex { q: 0, r: -1 },
    Hex { q: -1, r: 0 },
    Hex { q: -1, r: 1 },
    Hex { q: 0, r: 1 },
];

impl Hex {
    pub const fn new(q: i32, r: i32) -> Self {
        Self { q, r }
    }

    pub fn s(self) -> i32 {
        -self.q - self.r
    }

    pub fn from_offset(col: i32, row: i32) -> Self {
        let q = col - (row - (row & 1)) / 2;
        Self { q, r: row }
    }

    pub fn to_offset(self) -> (i32, i32) {
        let col = self.q + (self.r - (self.r & 1)) / 2;
        (col, self.r)
    }

    pub fn neighbor(self, dir: usize) -> Hex {
        self + DIRECTIONS[dir % 6]
    }

    pub fn neighbors(self) -> impl Iterator<Item = Hex> {
        DIRECTIONS.iter().map(move |d| self + *d)
    }

    pub fn distance(self, other: Hex) -> i32 {
        let d = self - other;
        (d.q.abs() + d.r.abs() + d.s().abs()) / 2
    }

    /// All hexes within `radius` steps, centre first.
    pub fn spiral(self, radius: i32) -> Vec<Hex> {
        let mut out = vec![self];
        for k in 1..=radius {
            out.extend(self.ring(k));
        }
        out
    }

    pub fn ring(self, radius: i32) -> Vec<Hex> {
        if radius == 0 {
            return vec![self];
        }
        let mut out = Vec::with_capacity(6 * radius as usize);
        let mut h = self + DIRECTIONS[4] * radius;
        for dir in 0..6 {
            for _ in 0..radius {
                out.push(h);
                h = h.neighbor(dir);
            }
        }
        out
    }

    /// Centre of the hex on the ground plane (x, z).
    pub fn to_plane(self) -> Vec2 {
        let x = SQRT3 * (self.q as f32 + self.r as f32 / 2.0);
        let z = 1.5 * self.r as f32;
        Vec2::new(x, z)
    }

    pub fn to_world(self, y: f32) -> Vec3 {
        let p = self.to_plane();
        Vec3::new(p.x, y, p.y)
    }

    pub fn from_plane(p: Vec2) -> Hex {
        let q = (SQRT3 / 3.0 * p.x - p.y / 3.0) as f64;
        let r = (2.0 / 3.0 * p.y) as f64;
        round_axial(q, r)
    }

    /// Corner `i` (0..6) of a pointy-top hex of circumradius `size`, relative
    /// to its centre. Corners sit at 30, 90, ... degrees from +x towards +z.
    pub fn corner_offset(i: usize, size: f32) -> Vec2 {
        let angle = std::f32::consts::PI / 180.0 * (60.0 * i as f32 + 30.0);
        Vec2::new(size * angle.cos(), size * angle.sin())
    }
}

fn round_axial(q: f64, r: f64) -> Hex {
    let s = -q - r;
    let (mut rq, mut rr, rs) = (q.round(), r.round(), s.round());
    let (dq, dr, ds) = ((rq - q).abs(), (rr - r).abs(), (rs - s).abs());
    if dq > dr && dq > ds {
        rq = -rr - rs;
    } else if dr > ds {
        rr = -rq - rs;
    }
    Hex::new(rq as i32, rr as i32)
}

impl From<(i32, i32)> for Hex {
    fn from((q, r): (i32, i32)) -> Hex {
        Hex { q, r }
    }
}

impl From<Hex> for (i32, i32) {
    fn from(h: Hex) -> Self {
        (h.q, h.r)
    }
}

impl std::ops::Add for Hex {
    type Output = Hex;
    fn add(self, o: Hex) -> Hex {
        Hex::new(self.q + o.q, self.r + o.r)
    }
}

impl std::ops::Sub for Hex {
    type Output = Hex;
    fn sub(self, o: Hex) -> Hex {
        Hex::new(self.q - o.q, self.r - o.r)
    }
}

impl std::ops::Mul<i32> for Hex {
    type Output = Hex;
    fn mul(self, k: i32) -> Hex {
        Hex::new(self.q * k, self.r * k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offset_round_trip() {
        for row in -5..20 {
            for col in -5..20 {
                let h = Hex::from_offset(col, row);
                assert_eq!(h.to_offset(), (col, row));
            }
        }
    }

    #[test]
    fn plane_round_trip() {
        for q in -10..10 {
            for r in -10..10 {
                let h = Hex::new(q, r);
                assert_eq!(Hex::from_plane(h.to_plane()), h);
                // a point well inside the hex maps back to it too
                let p = h.to_plane() + Vec2::new(0.4, -0.3);
                assert_eq!(Hex::from_plane(p), h);
            }
        }
    }

    #[test]
    fn neighbours_are_one_apart_and_one_width_away() {
        let h = Hex::new(3, -2);
        for n in h.neighbors() {
            assert_eq!(h.distance(n), 1);
            let d = (n.to_plane() - h.to_plane()).length();
            assert!((d - HEX_WIDTH).abs() < 1e-4);
        }
    }

    #[test]
    fn spiral_counts() {
        assert_eq!(Hex::default().spiral(1).len(), 7);
        assert_eq!(Hex::default().spiral(2).len(), 19);
        let ring = Hex::new(2, 2).ring(3);
        assert_eq!(ring.len(), 18);
        assert!(ring.iter().all(|h| h.distance(Hex::new(2, 2)) == 3));
    }
}
