//! A body that falls: points joined by sticks (Verlet integration), which drag the
//! joints of the model along.

use crate::men::Places;
use crate::men::joint::*;
use bevy::prelude::*;

/// The points, and the joints they start from.
const HIP_L: usize = 0;
const HIP_R: usize = 1;
const SHOULDER_L: usize = 2;
const SHOULDER_R: usize = 3;
const SKULL: usize = 4;
const ELBOW_L: usize = 5;
const ELBOW_R: usize = 6;
const WRIST_L: usize = 7;
const WRIST_R: usize = 8;
const KNEE_L: usize = 9;
const KNEE_R: usize = 10;
const ANKLE_L: usize = 11;
const ANKLE_R: usize = 12;
/// The weapon, which goes its own way.
const STOCK: usize = 13;
const BARREL: usize = 14;
const POINTS: usize = 15;

const FROM: [usize; 13] = [L_THIGH, R_THIGH, L_ARM, R_ARM, HEAD, L_FORE, R_FORE, L_HAND, R_HAND, L_SHIN, R_SHIN, L_FOOT, R_FOOT];

/// How thick the body is at each point, in the model's units (1 is 3.8 m).
const THICK: [f32; POINTS] = [0.03, 0.03, 0.026, 0.026, 0.034, 0.014, 0.014, 0.012, 0.012, 0.02, 0.02, 0.024, 0.024, 0.01, 0.006];

/// Point, point and how firmly they keep their distance.
const STICKS: [(usize, usize, f32); 17] = [
    (HIP_L, HIP_R, 1.0),
    (SHOULDER_L, SHOULDER_R, 1.0),
    (HIP_L, SHOULDER_L, 0.8),
    (HIP_R, SHOULDER_R, 0.8),
    // The waist gives a little.
    (HIP_L, SHOULDER_R, 0.35),
    (HIP_R, SHOULDER_L, 0.35),
    (SKULL, SHOULDER_L, 0.9),
    (SKULL, SHOULDER_R, 0.9),
    (SHOULDER_L, ELBOW_L, 1.0),
    (SHOULDER_R, ELBOW_R, 1.0),
    (ELBOW_L, WRIST_L, 1.0),
    (ELBOW_R, WRIST_R, 1.0),
    (HIP_L, KNEE_L, 1.0),
    (HIP_R, KNEE_R, 1.0),
    (KNEE_L, ANKLE_L, 1.0),
    (KNEE_R, ANKLE_R, 1.0),
    (STOCK, BARREL, 1.0),
];

/// The ends of two lengths that meet in the point between, and how close together
/// they can come, as a part of both lengths; 0 for what only must not go through
/// each other.
const APART: [(usize, usize, usize, f32); 8] = [
    (HIP_L, KNEE_L, ANKLE_L, 0.45),
    (HIP_R, KNEE_R, ANKLE_R, 0.45),
    (SHOULDER_L, ELBOW_L, WRIST_L, 0.4),
    (SHOULDER_R, ELBOW_R, WRIST_R, 0.4),
    (KNEE_L, HIP_L, KNEE_R, 0.0),
    (ANKLE_L, HIP_L, ANKLE_R, 0.0),
    (SHOULDER_L, HIP_L, KNEE_L, 0.55),
    (SHOULDER_R, HIP_R, KNEE_R, 0.55),
];

const STEP: f32 = 1.0 / 120.0;
/// A little more than there is, or a fall would look slow from up here.
const GRAVITY: f32 = 14.0;

pub struct Ragdoll {
    now: [Vec3; POINTS],
    before: [Vec3; POINTS],
    lengths: [f32; STICKS.len()],
    first: Places,
    start: [Vec3; POINTS],
    size: f32,
    left: f32,
    age: f32,
    calm: f32,
}

/// The rotation that takes X to `right` and Y as near as can be to `up`.
fn frame(right: Vec3, up: Vec3) -> Quat {
    let x = right.normalize_or(Vec3::X);
    let y = (up - x * up.dot(x)).normalize_or(x.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)))
}

impl Ragdoll {
    /// From where the joints are in the world. `way` and `damage` are of the shot
    /// that did it: a rifle's round pushes, a rocket throws.
    pub fn new(places: &Places, size: f32, velocity: Vec3, way: Vec3, damage: f32) -> Self {
        let mut now = [Vec3::ZERO; POINTS];
        for (p, j) in now.iter_mut().zip(FROM) {
            *p = places[j].translation;
        }
        now[SKULL] += places[HEAD].rotation * Vec3::Y * 0.022 * size;
        now[STOCK] = places[GUN].transform_point(Vec3::new(0.0, 0.0, 0.06) * size);
        now[BARREL] = places[GUN].transform_point(Vec3::new(0.0, 0.0, -0.15) * size);
        let lengths = STICKS.map(|(a, b, _)| now[a].distance(now[b]));

        let chance = || rand::random_range(-1.0..1.0f32);
        let thrown = ((damage - 20.0) / 35.0).clamp(0.0, 1.3);
        let flat = way.with_y(0.0).normalize_or_zero();
        let push = flat * (1.1 + thrown * 3.2) + Vec3::Y * thrown * 4.6;
        let side = Vec3::new(chance(), 0.0, chance()) * 0.7;
        let spin = Vec3::new(chance(), chance() * 1.5, chance()) * (0.6 + thrown * 5.0);
        let middle = (now[HIP_L] + now[HIP_R]) / 2.0;
        let mut before = now;
        for i in 0..POINTS {
            // Hit in the chest, the feet stay behind.
            let k = match i {
                SHOULDER_L | SHOULDER_R | SKULL => 1.0,
                HIP_L | HIP_R | ELBOW_L | ELBOW_R | WRIST_L | WRIST_R => 0.65,
                STOCK | BARREL => 0.5,
                _ => 0.12 + thrown * 0.7,
            };
            let mut v = velocity * 0.8 + push * k + side * k + spin.cross(now[i] - middle);
            v += Vec3::new(chance(), chance() * 0.5, chance()) * 0.35;
            if i == BARREL {
                v += Vec3::new(chance(), 0.6, chance()) * 1.2;
            }
            before[i] = now[i] - v * STEP;
        }
        Self { now, before, lengths, first: *places, start: now, size, left: 0.0, age: 0.0, calm: 0.0 }
    }

    /// Has it come to rest?
    pub fn still(&self) -> bool {
        self.calm > 0.6 || self.age > 9.0
    }

    pub fn middle(&self) -> Vec3 {
        (self.now[HIP_L] + self.now[HIP_R]) / 2.0
    }

    pub fn advance(&mut self, dt: f32, ground: &dyn Fn(Vec2) -> f32) {
        self.left = (self.left + dt).min(0.1);
        while self.left >= STEP {
            self.left -= STEP;
            self.age += STEP;
            self.step(ground);
        }
    }

    fn step(&mut self, ground: &dyn Fn(Vec2) -> f32) {
        let mut fastest = 0.0f32;
        for (p, was) in self.now.iter_mut().zip(&mut self.before) {
            let v = (*p - *was) * 0.996;
            fastest = fastest.max(v.length());
            *was = *p;
            *p += v.clamp_length_max(0.12) + Vec3::NEG_Y * GRAVITY * STEP * STEP;
        }
        self.calm = if fastest < 0.35 * STEP { self.calm + STEP } else { 0.0 };
        // What he carries on his back keeps him off the ground when he lies on it.
        let chest = self.chest();
        let pack = (chest * Vec3::NEG_Z).y.max(0.0) * 0.022;
        for round in 0..10 {
            for ((a, b, firm), length) in STICKS.iter().zip(self.lengths) {
                self.pull(*a, *b, length, *firm);
            }
            for (a, by, b, part) in APART {
                let least = if part == 0.0 { 0.045 * self.size } else { part * (self.start[a].distance(self.start[by]) + self.start[by].distance(self.start[b])) };
                if self.now[a].distance(self.now[b]) < least {
                    self.pull(a, b, least, 0.7);
                }
            }
            // The neck and the waist only bend so far.
            for hip in [HIP_L, HIP_R] {
                let least = 0.86 * self.start[hip].distance(self.start[SKULL]).max(0.16 * self.size);
                if self.now[hip].distance(self.now[SKULL]) < least {
                    self.pull(hip, SKULL, least, 0.6);
                }
            }
            // Knees bend forwards and elbows back.
            let forward = self.pelvis() * Vec3::NEG_Z;
            for (a, k, b, way) in [(HIP_L, KNEE_L, ANKLE_L, 1.0), (HIP_R, KNEE_R, ANKLE_R, 1.0), (SHOULDER_L, ELBOW_L, WRIST_L, -1.0), (SHOULDER_R, ELBOW_R, WRIST_R, -1.0)] {
                let out = (self.now[k] - (self.now[a] + self.now[b]) / 2.0).dot(forward * way);
                if out < 0.0 {
                    let d = forward * way * out * 0.3;
                    self.now[k] -= d;
                    self.now[a] += d * 0.5;
                    self.now[b] += d * 0.5;
                }
            }
            for i in 0..POINTS {
                let thick = (THICK[i] + if matches!(i, SHOULDER_L | SHOULDER_R) { pack } else { 0.0 }) * self.size;
                let floor = ground(self.now[i].xz()) + thick;
                if self.now[i].y < floor {
                    self.now[i].y = floor;
                    if round == 9 {
                        // The ground holds on to what lies on it, and takes the bounce.
                        let v = self.now[i] - self.before[i];
                        self.before[i] = self.now[i] - Vec3::new(v.x * 0.72, v.y.min(0.0) * 0.2, v.z * 0.72);
                    }
                }
            }
        }
    }

    fn pull(&mut self, a: usize, b: usize, length: f32, firm: f32) {
        let d = self.now[b] - self.now[a];
        let have = d.length().max(1e-5);
        let by = d * ((have - length) / have * 0.5 * firm);
        self.now[a] += by;
        self.now[b] -= by;
    }

    fn pelvis(&self) -> Quat {
        torso(&self.now, self.now[HIP_R] - self.now[HIP_L])
    }

    fn chest(&self) -> Quat {
        torso(&self.now, self.now[SHOULDER_R] - self.now[SHOULDER_L])
    }

    /// Where that leaves the joints, in the world.
    pub fn places(&self) -> Places {
        let (now, start) = (&self.now, &self.start);
        let mut out = self.first;
        let low = self.pelvis() * torso(start, start[HIP_R] - start[HIP_L]).inverse();
        let high = self.chest() * torso(start, start[SHOULDER_R] - start[SHOULDER_L]).inverse();
        let mut put = |j: usize, turn: Quat, at: Vec3| {
            out[j].rotation = turn * self.first[j].rotation;
            out[j].translation = at;
        };
        let first = |j: usize| self.first[j].translation;
        let middle = |p: &[Vec3; POINTS], a: usize, b: usize| (p[a] + p[b]) / 2.0;
        let (hips, hips0) = (middle(now, HIP_L, HIP_R), middle(start, HIP_L, HIP_R));
        let (top, top0) = (middle(now, SHOULDER_L, SHOULDER_R), middle(start, SHOULDER_L, SHOULDER_R));
        put(HIPS, low, hips + low * (first(HIPS) - hips0));
        let waist = low.slerp(high, 0.5);
        put(SPINE, waist, (hips + low * (first(SPINE) - hips0)).lerp(top + high * (first(SPINE) - top0), 0.5));
        for j in [CHEST, NECK, L_CLAV, R_CLAV] {
            put(j, high, top + high * (first(j) - top0));
        }
        // The rest turn with what they hang on, and then point where they should.
        let limb = |a: usize, b: usize, with: Quat| Quat::from_rotation_arc((with * (start[b] - start[a])).normalize_or(Vec3::Y), (now[b] - now[a]).normalize_or(Vec3::Y)) * with;
        let neck = top + high * (first(NECK) - top0);
        let was = high * (start[SKULL] - first(NECK));
        let nod = Quat::from_rotation_arc(was.normalize_or(Vec3::Y), (now[SKULL] - neck).normalize_or(Vec3::Y)) * high;
        put(HEAD, nod, neck + nod * (first(HEAD) - first(NECK)));
        for (upper, lower, end, a, b, c, with) in [
            (L_ARM, L_FORE, L_HAND, SHOULDER_L, ELBOW_L, WRIST_L, high),
            (R_ARM, R_FORE, R_HAND, SHOULDER_R, ELBOW_R, WRIST_R, high),
            (L_THIGH, L_SHIN, L_FOOT, HIP_L, KNEE_L, ANKLE_L, low),
            (R_THIGH, R_SHIN, R_FOOT, HIP_R, KNEE_R, ANKLE_R, low),
        ] {
            let up = limb(a, b, with);
            let down = limb(b, c, up);
            put(upper, up, now[a]);
            put(lower, down, now[b]);
            put(end, down, now[c]);
        }
        // The weapon ends up on its side.
        let along = (now[BARREL] - now[STOCK]).normalize_or(Vec3::X);
        let roll = Quat::from_axis_angle(along, 1.45 * (self.age * 2.2).min(1.0));
        let turn = roll * Quat::from_rotation_arc((start[BARREL] - start[STOCK]).normalize_or(Vec3::X), along);
        put(GUN, turn, now[STOCK] + turn * (first(GUN) - start[STOCK]));
        out
    }
}

fn torso(p: &[Vec3; POINTS], right: Vec3) -> Quat {
    frame(right, p[SHOULDER_L] + p[SHOULDER_R] - p[HIP_L] - p[HIP_R])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::men::Moves;

    fn standing() -> Places {
        let m = Moves::read(&crate::assets::assets_dir().join("data/men.bin"));
        std::array::from_fn(|j| Transform::from_translation(m.rest[j] * 1.6 + Vec3::Y * 0.02).with_scale(Vec3::splat(1.6)))
    }

    /// Let a body fall on a slope; how long it took, and where it is then.
    fn drop(damage: f32) -> (Ragdoll, f32) {
        let mut body = Ragdoll::new(&standing(), 1.6, Vec3::new(1.5, 0.0, 0.0), Vec3::X, damage);
        let slope = |p: Vec2| p.x * 0.15;
        let mut t = 0.0;
        while !body.still() {
            body.advance(1.0 / 60.0, &slope);
            t += 1.0 / 60.0;
            for (a, b, firm) in STICKS {
                let (is, was) = (body.now[a].distance(body.now[b]), body.start[a].distance(body.start[b]));
                assert!(is.is_finite() && (firm < 1.0 || (is - was).abs() < was * 0.35), "{a}-{b}: {is}, was {was}, after {t}");
            }
        }
        (body, t)
    }

    #[test]
    fn bodies_end_up_lying_on_the_ground() {
        for _ in 0..40 {
            for damage in [4.0, 55.0] {
                let (body, t) = drop(damage);
                assert!((0.5..8.9).contains(&t), "it took {t} s");
                for (i, p) in body.now.iter().enumerate() {
                    let above = p.y - p.x * 0.15;
                    assert!((-0.01..0.3).contains(&above), "point {i} is {above} above the ground");
                }
                for place in body.places() {
                    assert!(place.is_finite() && place.rotation.is_normalized());
                }
            }
        }
    }

    #[test]
    fn a_rocket_throws_further_than_a_rifle() {
        let far = |damage| (0..30).map(|_| drop(damage).0.middle().x).sum::<f32>() / 30.0;
        let (rifle, rocket) = (far(4.0), far(55.0));
        assert!(rocket > rifle + 0.5, "{rifle} and {rocket}");
        assert!(rocket < 5.0, "{rocket} is too far");
    }

    #[test]
    fn nothing_jumps_when_the_fall_begins() {
        let first = standing();
        let body = Ragdoll::new(&first, 1.6, Vec3::ZERO, Vec3::X, 4.0);
        for (a, b) in first.iter().zip(body.places()) {
            assert!(a.translation.distance(b.translation) < 0.01 && a.rotation.angle_between(b.rotation) < 0.05, "{a:?} became {b:?}");
        }
    }
}
