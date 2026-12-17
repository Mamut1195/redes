//! The screen a view projects to: the orbital camera, its precomputed projector and the
//! primitives already projected (F15-15b). It knows no project, so the terrain's tiles and contour
//! lines take the camera without naming [`crate::view`], which builds the painter's scene.

/// Cámara orbital alrededor de un objetivo.
#[derive(Clone, Debug, PartialEq)]
pub struct Camera {
    pub target: [f64; 3],
    /// Grados, sentido antihorario desde el este.
    pub azimuth: f32,
    /// Grados sobre el horizonte.
    pub elevation: f32,
    /// Distancia al objetivo (m).
    pub distance: f64,
    /// Campo de visión vertical (grados).
    pub fov: f64,
    /// Tamaño del viewport en puntos.
    pub viewport: [f32; 2],
    /// Exageración vertical (1.0 = escala real). Ayuda a leer el relieve.
    pub z_scale: f64,
}

impl Default for Camera {
    fn default() -> Self {
        Camera {
            target: [0.0, 0.0, 0.0],
            azimuth: -55.0,
            elevation: 32.0,
            distance: 900.0,
            fov: 45.0,
            viewport: [1000.0, 640.0],
            z_scale: 1.0,
        }
    }
}

impl Camera {
    /// Orbita alrededor del objetivo. Ángulos en grados.
    pub fn orbit(&mut self, d_azimuth: f32, d_elevation: f32) {
        self.azimuth = (self.azimuth + d_azimuth) % 360.0;
        self.elevation = (self.elevation + d_elevation).clamp(2.0, 88.0);
    }

    /// Acerca o aleja (factor > 1 aleja).
    pub fn dolly(&mut self, factor: f64) {
        self.distance = (self.distance * factor).clamp(5.0, 200_000.0);
    }

    /// Desplaza el objetivo en el plano de la pantalla (`dx`, `dy` en puntos).
    pub fn pan(&mut self, dx: f32, dy: f32) {
        let (_, right, up) = self.basis();
        let scale = self.distance / self.focal();
        let mx = -dx as f64 * scale;
        let my = dy as f64 * scale;
        for i in 0..3 {
            self.target[i] += right[i] * mx + up[i] * my;
        }
    }

    pub fn eye(&self) -> [f64; 3] {
        let az = (self.azimuth as f64).to_radians();
        let el = (self.elevation as f64).to_radians();
        [
            self.target[0] + self.distance * el.cos() * az.cos(),
            self.target[1] + self.distance * el.cos() * az.sin(),
            self.target[2] + self.distance * el.sin(),
        ]
    }

    fn basis(&self) -> ([f64; 3], [f64; 3], [f64; 3]) {
        let eye = self.eye();
        let f = normalize([
            self.target[0] - eye[0],
            self.target[1] - eye[1],
            self.target[2] - eye[2],
        ]);
        let up = [0.0, 0.0, 1.0];
        let mut right = cross(f, up);
        if len(right) < 1e-9 {
            right = [1.0, 0.0, 0.0];
        }
        right = normalize(right);
        let up2 = cross(right, f);
        (eye, right, up2)
    }

    /// Matriz vista-proyección en columnas (16 floats) para un pase 3D con profundidad.
    ///
    /// Usa la misma base y la misma exageración vertical que [`Camera::project`], así el pase 3D y
    /// el pintor 2D encuadran igual.
    pub fn matriz(&self, aspecto: f32, z_scale: f32) -> [f32; 16] {
        let (eye, right, up) = self.basis();
        let f = self.forward();
        let d = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];

        // Vista (fila por fila).
        let v = [
            [right[0], right[1], right[2], -d(right, eye)],
            [up[0], up[1], up[2], -d(up, eye)],
            [-f[0], -f[1], -f[2], d(f, eye)],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let aspect = aspecto.max(0.05) as f64;
        // `fov` está en grados: sin `to_radians` la tangente sale de un ángulo absurdo y el pase
        // 3D dibujaba el modelo ~1,3× más pequeño que el pintor.
        let tan = (self.fov * 0.5).to_radians().tan().max(1e-3);
        // Rango de profundidad atado a la distancia de la cámara: con far/near gigantes el
        // z-búfer pierde precisión y las caras lejanas ganan a las cercanas.
        let cerca = (self.distance * 0.02).clamp(0.05, 200.0);
        let lejos = (self.distance * 60.0).max(2_000.0);
        let fc = 1.0 / tan;
        let proy = [
            [fc / aspect, 0.0, 0.0, 0.0],
            [0.0, fc, 0.0, 0.0],
            [
                0.0,
                0.0,
                lejos / (cerca - lejos),
                lejos * cerca / (cerca - lejos),
            ],
            [0.0, 0.0, -1.0, 0.0],
        ];
        // Exageración vertical alrededor de la cota del objetivo.
        let k = z_scale as f64;
        let zr = self.target[2];
        let esc = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, k, (1.0 - k) * zr],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let mul = |a: [[f64; 4]; 4], b: [[f64; 4]; 4]| -> [[f64; 4]; 4] {
            let mut m = [[0.0f64; 4]; 4];
            for i in 0..4 {
                for j in 0..4 {
                    m[i][j] = (0..4).map(|q| a[i][q] * b[q][j]).sum();
                }
            }
            m
        };
        let m = mul(mul(proy, v), esc);
        let mut out = [0f32; 16];
        for col in 0..4 {
            for row in 0..4 {
                out[col * 4 + row] = m[row][col] as f32;
            }
        }
        out
    }

    /// Proyecta un punto del mundo local (origen ya restado). `None` si está detrás.
    ///
    /// Para muchos puntos con la misma cámara use [`Camera::proyector`]: esto rehace la base.
    pub fn project(&self, p: [f64; 3]) -> Option<[f32; 2]> {
        self.proyector().project(p)
    }

    fn forward(&self) -> [f64; 3] {
        let eye = self.eye();
        normalize([
            self.target[0] - eye[0],
            self.target[1] - eye[1],
            self.target[2] - eye[2],
        ])
    }

    fn focal(&self) -> f64 {
        (self.viewport[1] as f64 * 0.5) / (self.fov * 0.5).to_radians().tan()
    }

    /// Distancia del punto al plano de la cámara (para ordenar).
    pub fn depth(&self, p: [f64; 3]) -> f64 {
        self.proyector().depth(p)
    }

    /// Proyecta un segmento recortándolo contra el plano cercano.
    pub fn project_segment(&self, a: [f64; 3], b: [f64; 3]) -> Option<([f32; 2], [f32; 2])> {
        self.proyector().project_segment(a, b)
    }

    /// La cámara precalculada (F14-04): ojo, base, eje de visión y focal se calculan una vez y
    /// cada punto cuesta tres productos escalares. Antes cada `project` rehacía la base (seis
    /// llamadas trigonométricas y dos normalizaciones) y cada `depth` el ojo dos veces.
    ///
    /// Da los mismos números que [`Camera::project`] y [`Camera::depth`], bit a bit: es la
    /// misma cuenta en el mismo orden, solo que hecha una vez.
    pub fn proyector(&self) -> Proyector {
        let (eye, right, up) = self.basis();
        Proyector {
            eye,
            right,
            up,
            forward: self.forward(),
            focal: self.focal(),
            viewport: self.viewport,
        }
    }
}

/// Cámara precalculada para proyectar muchos puntos (F14-04). Se obtiene con
/// [`Camera::proyector`] y no se guarda: si la cámara cambia, se pide otro.
#[derive(Clone, Copy, Debug)]
pub struct Proyector {
    eye: [f64; 3],
    right: [f64; 3],
    up: [f64; 3],
    forward: [f64; 3],
    focal: f64,
    viewport: [f32; 2],
}

impl Proyector {
    /// Proyecta un punto del mundo local (origen ya restado). `None` si está detrás.
    #[inline]
    pub fn project(&self, p: [f64; 3]) -> Option<[f32; 2]> {
        self.proyectar(p).map(|(s, _)| s)
    }

    /// Proyección y profundidad de un punto a la vez (la profundidad es la `z` de la
    /// proyección: sale gratis). `None` si está detrás.
    #[inline]
    pub fn proyectar(&self, p: [f64; 3]) -> Option<([f32; 2], f64)> {
        let v = [p[0] - self.eye[0], p[1] - self.eye[1], p[2] - self.eye[2]];
        let z = dot(v, self.forward);
        if z <= 0.05 {
            return None;
        }
        let f = z / self.focal;
        let x = (dot(v, self.right) / f) as f32;
        let y = (dot(v, self.up) / f) as f32;
        Some(([self.viewport[0] * 0.5 + x, self.viewport[1] * 0.5 - y], z))
    }

    /// Distancia del punto al plano de la cámara (para ordenar).
    #[inline]
    pub fn depth(&self, p: [f64; 3]) -> f64 {
        dot(
            [p[0] - self.eye[0], p[1] - self.eye[1], p[2] - self.eye[2]],
            self.forward,
        )
    }

    /// Distancia focal en puntos: un objeto de `r` metros a `d` metros mide `r·focal/d` puntos.
    pub fn focal(&self) -> f64 {
        self.focal
    }

    /// Tamaño del viewport en puntos.
    pub fn viewport(&self) -> [f32; 2] {
        self.viewport
    }

    /// A triangle cut by the near plane, projected and expanded against seams, with its mean
    /// depth. A terrain triangle is tens of metres wide: dropped whole when one corner fell
    /// behind the camera, it left the ground empty in every close view (F20-14).
    pub(crate) fn project_in_front(&self, tri: [[f64; 3]; 3]) -> Option<(Vec<[f32; 2]>, f32)> {
        const NEAR: f64 = 0.06;
        let depths = tri.map(|q| self.depth(q));
        let mut kept: Vec<([f32; 2], f64)> = Vec::with_capacity(4);
        for i in 0..3 {
            let j = (i + 1) % 3;
            let (di, dj) = (depths[i], depths[j]);
            if di >= NEAR {
                kept.push(self.proyectar(tri[i])?);
            }
            if (di >= NEAR) != (dj >= NEAR) {
                let crossing = lerp3(tri[i], tri[j], (NEAR - di) / (dj - di));
                kept.push(self.proyectar(crossing)?);
            }
        }
        let depth = (kept.iter().map(|k| k.1).sum::<f64>() / kept.len().max(1) as f64) as f32;
        let pts = match kept[..] {
            [a, b, c] => expand([a.0, b.0, c.0], 0.6).to_vec(),
            [a, b, c, d] => expand([a.0, b.0, c.0, d.0], 0.6).to_vec(),
            _ => return None,
        };
        Some((pts, depth))
    }

    /// Proyecta un segmento recortándolo contra el plano cercano.
    pub fn project_segment(&self, a: [f64; 3], b: [f64; 3]) -> Option<([f32; 2], [f32; 2])> {
        self.segmento(a, b, self.depth(a), self.depth(b))
    }

    /// [`Proyector::project_segment`] con las profundidades de los extremos ya calculadas.
    pub(crate) fn segmento(
        &self,
        a: [f64; 3],
        b: [f64; 3],
        da: f64,
        db: f64,
    ) -> Option<([f32; 2], [f32; 2])> {
        let (a, b) = if da <= NEAR_CUT_M && db <= NEAR_CUT_M {
            return None;
        } else if da <= NEAR_CUT_M {
            (lerp3(a, b, (NEAR_KEPT_M - da) / (db - da)), b)
        } else if db <= NEAR_CUT_M {
            (a, lerp3(a, b, (NEAR_KEPT_M - da) / (db - da)))
        } else {
            (a, b)
        };
        Some((self.project(a)?, self.project(b)?))
    }

    /// Whether anything inside the local box `lo`–`hi` can land on screen within `margin_px` of
    /// the viewport: false only when the whole box is behind the near cut or beyond one side of
    /// the view widened by the margin (each side is a plane through the eye). A cheap test before
    /// the work of projecting what the box holds.
    pub(crate) fn may_see_box(&self, lo: [f64; 3], hi: [f64; 3], margin_px: f32) -> bool {
        let half_w = (self.viewport[0] * 0.5 + margin_px) as f64;
        let half_h = (self.viewport[1] * 0.5 + margin_px) as f64;
        // Per corner: depth, and how far past each side plane (right, left, top, bottom) it is.
        let mut all_behind = true;
        let mut all_past = [true; 4];
        for i in 0..8 {
            let c = [
                if i & 1 == 0 { lo[0] } else { hi[0] },
                if i & 2 == 0 { lo[1] } else { hi[1] },
                if i & 4 == 0 { lo[2] } else { hi[2] },
            ];
            let v = [c[0] - self.eye[0], c[1] - self.eye[1], c[2] - self.eye[2]];
            let (z, x, y) = (
                dot(v, self.forward),
                dot(v, self.right) * self.focal,
                dot(v, self.up) * self.focal,
            );
            all_behind &= z <= NEAR_CUT_M;
            for (past, beyond) in all_past.iter_mut().zip([
                x - half_w * z,
                -x - half_w * z,
                y - half_h * z,
                -y - half_h * z,
            ]) {
                *past &= beyond > 0.0;
            }
        }
        !all_behind && !all_past.contains(&true)
    }
}

/// A segment end this near the camera, or behind it, is cut ([`Proyector::segmento`]) (m)...
pub(crate) const NEAR_CUT_M: f64 = 0.05;
/// ...at this depth (m).
pub(crate) const NEAR_KEPT_M: f64 = 0.06;

pub(crate) fn lerp3(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}
pub(crate) fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(crate) fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub(crate) fn len(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}
pub(crate) fn normalize(a: [f64; 3]) -> [f64; 3] {
    let l = len(a).max(1e-12);
    [a[0] / l, a[1] / l, a[2] / l]
}

#[derive(Clone, Debug, PartialEq)]
pub enum Prim {
    /// Polígono relleno ya proyectado.
    Poly {
        pts: Vec<[f32; 2]>,
        fill: [f32; 4],
        depth: f32,
    },
    /// Segmento con ancho en puntos.
    Line {
        a: [f32; 2],
        b: [f32; 2],
        w: f32,
        color: [f32; 4],
        depth: f32,
    },
}

/// Etiqueta en pantalla que la app dibuja como texto.
#[derive(Clone, Debug)]
pub struct Etiqueta {
    pub pos: [f32; 2],
    pub texto: String,
    pub seleccion: bool,
    pub depth: f32,
}

/// Gap between an object and its label, which the window draws on its right.
pub const LABEL_GAP_PX: f32 = 8.0;
/// How far above its anchor the window starts an object's label.
pub const LABEL_RISE_PX: f32 = 6.0;
/// How far above the object its label's anchor sits.
pub const LABEL_ANCHOR_ABOVE_OBJECT_PX: f32 = 10.0;
/// Width per character of a label's caption, never narrower than the window's font draws it.
pub const LABEL_CHAR_PX: f32 = 7.2;
/// Height of a label's box: a caption line and its padding, as the window draws it.
pub const LABEL_HEIGHT_PX: f32 = 20.0;
/// Room each side of the label's text.
pub const LABEL_PADDING_PX: f32 = 2.0;

impl Etiqueta {
    /// The width the label takes on the canvas, its padding included.
    pub fn width_px(&self) -> f32 {
        self.texto.chars().count() as f32 * LABEL_CHAR_PX + 2.0 * LABEL_PADDING_PX
    }

    /// Where the object the label names sits on the canvas.
    pub fn object_point(&self) -> [f32; 2] {
        [self.pos[0], self.pos[1] + LABEL_ANCHOR_ABOVE_OBJECT_PX]
    }

    /// The box the window draws the label in (F18-21e): right of its anchor or, when that would
    /// pass `right_edge`, left of it; `[x0, y0, x1, y1]`. Spreading the labels with any other
    /// box let two drawn ones overlap.
    pub fn drawn_box(&self, right_edge: f32) -> [f32; 4] {
        let width = self.width_px();
        let right = self.pos[0] + LABEL_GAP_PX;
        let x = if right + width <= right_edge {
            right
        } else {
            self.pos[0] - LABEL_GAP_PX - width
        };
        let y = self.pos[1] - LABEL_RISE_PX;
        [x, y, x + width, y + LABEL_HEIGHT_PX]
    }
}

/// Dilata un poligono proyectado unas decimas de pixel alrededor de su centroide.
///
/// Los triangulos del terreno se antialiasan por separado y dejarian una costura de un pixel
/// entre vecinos; solaparlos un poco la hace invisible.
///
/// Trabaja en la pila (F14-04): el único `Vec` del triángulo es el de la primitiva que se guarda.
pub(crate) fn expand<const N: usize>(pts: [[f32; 2]; N], px: f32) -> [[f32; 2]; N] {
    let n = N.max(1) as f32;
    let cx = pts.iter().map(|p| p[0]).sum::<f32>() / n;
    let cy = pts.iter().map(|p| p[1]).sum::<f32>() / n;
    pts.map(|p| {
        let (dx, dy) = (p[0] - cx, p[1] - cy);
        let l = (dx * dx + dy * dy).sqrt().max(1e-3);
        [p[0] + dx / l * px, p[1] + dy / l * px]
    })
}
