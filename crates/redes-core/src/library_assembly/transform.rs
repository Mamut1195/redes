//! Where an instance sits: a position and a rotation, composed down the tree in `f64`.

use crate::library_element::Instance;

/// A position in metres and a rotation as the unit quaternion `[x, y, z, w]` of glTF, in the
/// frame of the element that holds the instance or, once composed, in the root's. It stays in
/// `f64` all the way down: the render lowers to `f32` only after subtracting its origin
/// (docs/15: building geometry in `f32` broke the pipes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub pos: [f64; 3],
    pub rotation: [f64; 4],
}

impl Transform {
    pub const IDENTITY: Transform = Transform {
        pos: [0.0; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
    };

    /// An instance of a manifest, its rotation made unit (the validator lets it be 10⁻³ off).
    pub fn of_instance(instance: &Instance) -> Transform {
        let length = instance.rotation.iter().map(|v| v * v).sum::<f64>().sqrt();
        let rotation = if length > 0.0 {
            instance.rotation.map(|v| v / length)
        } else {
            Transform::IDENTITY.rotation
        };
        Transform {
            pos: instance.pos,
            rotation,
        }
    }

    /// `local`, given in this transform's frame, in the frame this one is given in.
    pub fn compose(&self, local: &Transform) -> Transform {
        Transform {
            pos: self.apply(local.pos),
            rotation: multiply(self.rotation, local.rotation),
        }
    }

    /// `point`, given in this transform's frame, in the frame this one is given in.
    pub fn apply(&self, point: [f64; 3]) -> [f64; 3] {
        let turned = rotate(self.rotation, point);
        std::array::from_fn(|i| turned[i] + self.pos[i])
    }
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// `v` turned by the unit quaternion `q`: `v + 2w (u × v) + 2 u × (u × v)`.
fn rotate(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let u = [q[0], q[1], q[2]];
    let t = cross(u, v).map(|c| 2.0 * c);
    let ut = cross(u, t);
    std::array::from_fn(|i| v[i] + q[3] * t[i] + ut[i])
}

/// Hamilton product `a b`: turning by `b` and then by `a`.
fn multiply(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}
