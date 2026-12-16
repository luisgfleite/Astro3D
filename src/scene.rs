use crate::mesh::{Mesh, Shape};
use anyhow::{Context, Result, ensure};
use glam::{EulerRot, Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::Path, sync::Arc};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Pose {
    pub position: Vec3,
    pub rotation: Vec3,
    pub scale: Vec3,
}
impl Default for Pose {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
        }
    }
}
impl Pose {
    pub fn from_matrix(m: Mat4) -> Self {
        let (scale, q, position) = m.to_scale_rotation_translation();
        Self {
            position,
            rotation: Self::angles(q),
            scale,
        }
    }
    pub fn angles(q: Quat) -> Vec3 {
        let (y, x, z) = q.normalize().to_euler(EulerRot::YXZ);
        Vec3::new(x, y, z) * (180. / std::f32::consts::PI)
    }
    pub fn quat(self) -> Quat {
        let r = self.rotation * std::f32::consts::PI / 180.;
        Quat::from_euler(EulerRot::YXZ, r.y, r.x, r.z)
    }
    pub fn matrix(self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.quat(), self.position)
    }
    fn lerp(self, b: Self, t: f32) -> Self {
        Self {
            position: self.position.lerp(b.position, t),
            rotation: self.rotation.lerp(b.rotation, t),
            scale: self.scale.lerp(b.scale, t),
        }
    }
    fn valid(self) -> bool {
        self.position.abs().max_element() <= 1e5
            && self.rotation.abs().max_element() <= 1e6
            && self.scale.min_element() >= 0.001
            && self.scale.max_element() <= 1e4
            && self.position.is_finite()
            && self.scale.is_finite()
            && self.rotation.is_finite()
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Curve {
    #[default]
    Linear,
    Smooth,
    Step,
}
impl Curve {
    pub fn label(self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::Smooth => "Suave",
            Self::Step => "Constante",
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Object {
    pub name: String,
    pub shape: Shape,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<usize>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub joint: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skin: Option<Arc<crate::rig::Skin>>,
    pub pose: Pose,
    pub keys: BTreeMap<u32, Pose>,
    pub curve: Curve,
    pub hidden: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub materials: Vec<crate::appearance::Material>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uv: Option<Arc<Vec<glam::Vec2>>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub morphs: Vec<crate::appearance::Morph>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub morph_keys: BTreeMap<u32, Vec<f32>>,
    pub tone: f32,
    pub metal: f32,
    pub thickness: f32,
    pub twist: f32,
    pub taper: f32,
    pub segments: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mesh: Option<Arc<Mesh>>,
}
impl Default for Object {
    fn default() -> Self {
        Self {
            name: "Cubo".into(),
            shape: Shape::Cube,
            parent: None,
            joint: false,
            skin: None,
            pose: Pose::default(),
            keys: BTreeMap::new(),
            curve: Curve::Linear,
            hidden: false,
            materials: vec![],
            uv: None,
            morphs: vec![],
            morph_keys: BTreeMap::new(),
            tone: 0.78,
            metal: 0.35,
            thickness: 0.32,
            twist: 0.,
            taper: 0.,
            segments: 48,
            mesh: None,
        }
    }
}
impl Object {
    pub fn new(shape: Shape) -> Self {
        Self {
            name: shape.label().into(),
            shape,
            ..Self::default()
        }
    }
    pub fn at(&self, f: f32) -> Pose {
        let mut before = self.keys.range(..=f.floor() as u32);
        let mut after = self.keys.range(f.floor() as u32 + 1..);
        match (before.next_back(), after.next()) {
            (Some((&a, &one)), Some((&b, &two))) => {
                let t = ((f - a as f32) / (b - a) as f32).clamp(0., 1.);
                let t = match self.curve {
                    Curve::Linear => t,
                    Curve::Step => 0.,
                    Curve::Smooth => t * t * (3. - 2. * t),
                };
                if t == 0. {
                    return one;
                }
                let mut p = one.lerp(two, t);
                if self.joint {
                    p.rotation = Pose::angles(one.quat().slerp(two.quat(), t));
                }
                p
            }
            (Some((_, &p)), _) | (_, Some((_, &p))) => p,
            _ => self.pose,
        }
    }
    pub fn edit(&mut self, frame: u32, pose: Pose, auto: bool) {
        if self.joint && frame > 0 && self.keys.is_empty() {
            self.keys.insert(0, self.pose);
        }
        if self.joint || auto || !self.keys.is_empty() {
            self.keys.insert(frame, pose);
        } else {
            self.pose = pose;
        }
    }
    pub fn remove_key(&mut self, frame: u32) {
        self.morph_keys.remove(&frame);
        if let Some(p) = self.keys.remove(&frame)
            && self.keys.is_empty()
            && !self.joint
        {
            self.pose = p;
        }
    }
    fn validate(&self, end: u32) -> Result<()> {
        ensure!(
            !self.name.trim().is_empty() && self.name.len() <= 256,
            "Nome de objeto inválido"
        );
        ensure!(
            self.pose.valid() && self.keys.iter().all(|(f, p)| *f <= end && p.valid()),
            "Pose ou quadro inválido em {}",
            self.name
        );
        ensure!(
            (3..=128).contains(&self.segments)
                && (0.01..=1.).contains(&self.thickness)
                && (-720.0..=720.).contains(&self.twist)
                && (-0.95..=0.95).contains(&self.taper)
                && (0.0..=1.).contains(&self.tone)
                && (0.0..=1.).contains(&self.metal),
            "Parâmetro inválido em {}",
            self.name
        );
        ensure!(
            (self.shape == Shape::Mesh) == self.mesh.is_some(),
            "Malha incompatível em {}",
            self.name
        );
        self.validate_appearance(end)?;
        if let Some(m) = &self.mesh {
            m.validate()?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Camera {
    pub target: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
    pub distance: f32,
    pub ortho: bool,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            target: Vec3::new(0., 1.55, 0.),
            yaw: 0.34,
            pitch: 0.29,
            roll: 0.,
            fov: Self::default_fov(),
            distance: 8.8,
            ortho: false,
        }
    }
}
impl Camera {
    pub fn default_fov() -> f32 {
        2. * (0.5_f32 / 1.37).atan().to_degrees()
    }
    pub fn rotation(self) -> Quat {
        Quat::from_rotation_y(self.yaw)
            * Quat::from_rotation_x(-self.pitch)
            * Quat::from_rotation_z(self.roll)
    }
    pub fn position(self) -> Vec3 {
        self.target + self.rotation() * Vec3::Z * self.distance
    }
    fn valid(self) -> bool {
        self.target.is_finite()
            && self.target.abs().max_element() <= 1e5
            && self.yaw.is_finite()
            && self.pitch.is_finite()
            && self.roll.is_finite()
            && (1.0..=179.).contains(&self.fov)
            && (0.1..=100000.).contains(&self.distance)
    }
    fn lerp(self, other: Self, t: f32) -> Self {
        // Keep angles unwrapped so an authored 360-degree orbit survives.
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self {
            target: self.target.lerp(other.target, t),
            yaw: mix(self.yaw, other.yaw),
            pitch: mix(self.pitch, other.pitch),
            roll: mix(self.roll, other.roll),
            distance: mix(self.distance, other.distance),
            fov: mix(self.fov, other.fov),
            ortho: self.ortho,
        }
    }
    pub fn basis(self) -> [Vec3; 3] {
        let q = self.rotation();
        [q * Vec3::X, q * Vec3::Y, q * Vec3::Z]
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Scene {
    pub style: crate::appearance::Style,
    pub version: u32,
    pub camera: Camera,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub camera_keys: BTreeMap<u32, Camera>,
    pub camera_curve: Curve,
    pub fps: u32,
    pub end: u32,
    pub objects: Vec<Object>,
}
impl Default for Scene {
    fn default() -> Self {
        Self {
            style: Default::default(),
            version: 1,
            camera: Camera::default(),
            camera_keys: BTreeMap::new(),
            camera_curve: Curve::Smooth,
            fps: 24,
            end: 120,
            objects: vec![],
        }
    }
}
impl Scene {
    pub fn camera_at(&self, frame: f32) -> Camera {
        let f = frame.floor() as u32;
        let Some((&a, &cam)) = self.camera_keys.range(..=f).next_back() else {
            return self
                .camera_keys
                .values()
                .next()
                .copied()
                .unwrap_or(self.camera);
        };
        let Some((&b, &next)) = self
            .camera_keys
            .range((std::ops::Bound::Excluded(f), std::ops::Bound::Unbounded))
            .next()
        else {
            return cam;
        };
        let t = (frame - a as f32) / (b - a) as f32;
        match self.camera_curve {
            Curve::Step => cam,
            Curve::Linear => cam.lerp(next, t),
            Curve::Smooth => cam.lerp(next, t * t * (3. - 2. * t)),
        }
    }
    pub fn demo() -> Self {
        let mut knot = Object::new(Shape::Knot);
        knot.name = "Nó orbital".into();
        knot.thickness = 0.39;
        knot.tone = 0.91;
        knot.metal = 0.62;
        knot.pose.position.y = 1.98;
        knot.pose.rotation = Vec3::new(-12., 0., -12.);
        for f in [0, 30, 60, 90, 120] {
            let mut p = knot.pose;
            p.rotation.y += f as f32 * 3.;
            p.position.y += 0.10 * (1. - (f as f32 * std::f32::consts::TAU / 120.).cos());
            knot.keys.insert(f, p);
        }
        let mut base = Object::new(Shape::Cylinder);
        base.name = "Pedestal".into();
        base.segments = 112;
        base.tone = 0.21;
        base.metal = 0.68;
        base.pose.scale = Vec3::new(1.63, 0.135, 1.63);
        base.pose.position.y = 0.14;
        let mut trim = base.clone();
        trim.name = "Aro de prata".into();
        trim.pose.scale = Vec3::new(1.636, 0.012, 1.636);
        trim.pose.position.y = 0.095;
        trim.tone = 0.84;
        trim.metal = 0.87;
        let mut moon = Object::new(Shape::Sphere);
        moon.name = "Satélite".into();
        moon.tone = 0.84;
        moon.metal = 0.84;
        moon.curve = Curve::Smooth;
        moon.pose.scale = Vec3::splat(0.235);
        moon.pose.position = Vec3::new(1.98, 2.8, 0.2);
        for (f, x, y, z) in [
            (0, 1.98, 2.8, 0.2),
            (30, 0.25, 3.68, -1.54),
            (60, -2., 1.8, -0.4),
            (90, -0.45, 0.88, 1.72),
            (120, 1.98, 2.8, 0.2),
        ] {
            moon.keys.insert(
                f,
                Pose {
                    position: Vec3::new(x, y, z),
                    ..moon.pose
                },
            );
        }
        Self {
            objects: vec![knot, moon, base, trim],
            ..Self::default()
        }
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(self.version == 1, "Versão de projeto incompatível");
        ensure!(
            (1..=120).contains(&self.fps) && (1..=36000).contains(&self.end),
            "FPS ou duração inválida"
        );
        ensure!(
            self.camera.valid()
                && self
                    .camera_keys
                    .iter()
                    .all(|(&f, c)| f <= self.end && c.valid()),
            "Câmera inválida"
        );
        ensure!(self.objects.len() <= 1024, "Limite de 1024 objetos");
        ensure!(
            (2..=6).contains(&self.style.bands) && (1..=5).contains(&self.style.width),
            "Estilo inválido"
        );
        self.validate_rig()?;
        for o in &self.objects {
            o.validate(self.end)?;
        }
        Ok(())
    }
    pub fn load(path: &Path) -> Result<Self> {
        let scene: Self = serde_json::from_reader(std::io::BufReader::new(fs::File::open(path)?))
            .context("Projeto inválido")?;
        scene.validate()?;
        Ok(scene)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        self.validate()?;
        let data = serde_json::to_vec_pretty(self)?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut output = fs::File::create_new(&tmp)?;
        use std::io::Write;
        let result = (|| -> std::io::Result<()> {
            output.write_all(&data)?;
            output.sync_all()?;
            drop(output);
            fs::rename(&tmp, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result?;
        Ok(())
    }
}
