use super::*;
use anyhow::{Context as _, Result, ensure};
use astro3d::scene::Pose;
use glam::Quat;
use std::collections::HashMap;

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Scope {
    #[default]
    Rig,
    Bone,
    Branch,
}

pub struct Clipboard {
    bones: Vec<Bone>,
    scope: Scope,
}

struct Bone {
    name: String,
    rest: Pose,
    pose: Pose,
    basis: Quat,
}

fn ancestors(scene: &Scene, i: usize) -> impl Iterator<Item = usize> + '_ {
    std::iter::successors(Some(i), |&j| scene.objects[j].parent)
}

fn skeleton(scene: &Scene, selected: Option<usize>) -> Result<(usize, Vec<usize>)> {
    let id = selected.context("Selecione um osso ou uma malha com rig")?;
    let obj = &scene.objects[id];
    let joint = if obj.joint {
        id
    } else {
        *obj.skin
            .as_ref()
            .and_then(|s| s.joints.first())
            .context("Selecione um osso ou uma malha com rig")?
    };
    // A skin can span multiple joint roots under an ordinary glTF node.
    // Link those roots without merging unrelated rigs in the same scene.
    let mut links = vec![Vec::new(); scene.objects.len()];
    for (i, node) in scene.objects.iter().enumerate() {
        if node.joint
            && let Some(p) = ancestors(scene, i)
                .skip(1)
                .find(|&j| scene.objects[j].joint)
        {
            links[i].push(p);
            links[p].push(i);
        }
        if let Some(skin) = &node.skin {
            for pair in skin.joints.windows(2) {
                links[pair[0]].push(pair[1]);
                links[pair[1]].push(pair[0]);
            }
        }
    }
    let mut seen = vec![false; links.len()];
    let mut pending = vec![joint];
    let mut ids = Vec::new();
    while let Some(i) = pending.pop() {
        if !seen[i] {
            seen[i] = true;
            ids.push(i);
            pending.extend(&links[i]);
        }
    }
    Ok((id, ids))
}

// Express the parent's bind orientation in the armature's coordinates.
fn parent_basis(scene: &Scene, i: usize) -> Quat {
    let mut basis = Quat::IDENTITY;
    let mut chain = ancestors(scene, i).collect::<Vec<_>>();
    while chain.last().is_some_and(|&j| !scene.objects[j].joint) {
        chain.pop();
    }
    for &j in chain.iter().skip(1).rev() {
        basis *= scene.objects[j].pose.quat();
    }
    basis.normalize()
}

fn opposite(name: &str) -> String {
    for (left, right) in [("Left", "Right"), ("left", "right"), ("LEFT", "RIGHT")] {
        for (side, other) in [(left, right), (right, left)] {
            if let Some(index) = name.find(side) {
                let before = &name[..index];
                let after = &name[index + side.len()..];
                let boundary = |c: char| !c.is_ascii_alphanumeric();
                if before.ends_with(boundary)
                    || before.is_empty()
                    || (side.starts_with(char::is_uppercase)
                        && (after.is_empty()
                            || after.starts_with(boundary)
                            || after.starts_with(char::is_uppercase)))
                {
                    return format!("{before}{other}{after}");
                }
            }
        }
    }
    for (side, other) in [('L', 'R'), ('R', 'L'), ('l', 'r'), ('r', 'l')] {
        if let Some(base) = name.strip_suffix(side)
            && base.ends_with(['.', '_', '-', ' '])
        {
            return format!("{base}{other}");
        }
        if let Some(base) = name.strip_prefix(side)
            && base.starts_with(['.', '_', '-', ' '])
        {
            return format!("{other}{base}");
        }
    }
    name.to_owned()
}

impl Bone {
    fn resolve(&self, target: Pose, parent: Quat, mirror: bool) -> Pose {
        if !mirror && self.rest == target && self.basis == parent {
            return self.pose;
        }
        // Reflect displacement and rotation in the rig's YZ plane. Rotations are
        // axial vectors, so the two tangential quaternion components change sign.
        let mut offset = self.basis * (self.pose.position - self.rest.position);
        let mut turn =
            self.basis * self.pose.quat() * self.rest.quat().inverse() * self.basis.inverse();
        if mirror {
            offset.x = -offset.x;
            turn = Quat::from_xyzw(turn.x, -turn.y, -turn.z, turn.w);
        }
        let local = parent.inverse() * turn * parent;
        Pose {
            position: target.position + parent.inverse() * offset,
            rotation: if local.abs_diff_eq(Quat::IDENTITY, 1e-6) {
                target.rotation
            } else {
                Pose::angles(local * target.quat())
            },
            scale: target.scale * (self.pose.scale / self.rest.scale),
        }
    }
}
impl Clipboard {
    fn capture(scene: &Scene, selected: Option<usize>, frame: u32, scope: Scope) -> Result<Self> {
        let (id, ids) = skeleton(scene, selected)?;
        ensure!(
            scope == Scope::Rig || scene.objects[id].joint,
            "Selecione um osso para copiar este trecho"
        );
        let bones = ids
            .into_iter()
            .filter(|&i| match scope {
                Scope::Rig => true,
                Scope::Bone => i == id,
                Scope::Branch => ancestors(scene, i).any(|j| j == id),
            })
            .map(|i| {
                let o = &scene.objects[i];
                Bone {
                    name: o.name.clone(),
                    rest: o.pose,
                    pose: o.at(frame as f32),
                    basis: parent_basis(scene, i),
                }
            })
            .collect();
        Ok(Self { bones, scope })
    }

    fn apply(
        &self,
        scene: &mut Scene,
        selected: Option<usize>,
        frame: u32,
        mirror: bool,
    ) -> Result<usize> {
        let (selected, ids) = skeleton(scene, selected)?;
        let mut names = HashMap::new();
        for i in ids {
            let key = scene.objects[i].name.as_str();
            ensure!(
                names.insert(key, i).is_none(),
                "Nome de osso repetido no rig • {key}"
            );
        }
        let mut next = scene.clone();
        for bone in &self.bones {
            let mut name = bone.name.clone();
            if mirror {
                name = opposite(&name);
            } else if self.scope == Scope::Bone && scene.objects[selected].joint {
                name = scene.objects[selected].name.clone();
            }
            let &i = names
                .get(name.as_str())
                .with_context(|| format!("Osso ausente no rig • {name}"))?;
            let pose = bone.resolve(scene.objects[i].pose, parent_basis(scene, i), mirror);
            next.objects[i].edit(frame, pose, true);
        }
        next.validate()?;
        *scene = next;
        Ok(self.bones.len())
    }
}

impl Studio {
    pub fn copy_pose(&mut self) {
        self.seek(self.current());
        match Clipboard::capture(&self.scene, self.selected, self.current(), self.pose_scope) {
            Ok(clipboard) => {
                let count = clipboard.bones.len();
                self.notify(if count == 1 {
                    "Pose copiada • 1 osso".to_owned()
                } else {
                    format!("Pose copiada • {count} ossos")
                });
                self.copied_pose = Some(clipboard);
            }
            Err(e) => self.notify(e.to_string()),
        }
    }
    pub fn paste_pose(&mut self, mirror: bool, current: bool) {
        let f = self.current();
        self.seek(f);
        let result = if current {
            Clipboard::capture(&self.scene, self.selected, f, self.pose_scope)
                .and_then(|clip| clip.apply(&mut self.scene, self.selected, f, true))
        } else {
            self.copied_pose
                .as_ref()
                .context("Copie uma pose primeiro")
                .and_then(|clip| clip.apply(&mut self.scene, self.selected, f, mirror))
        };
        match result {
            Ok(_) => self.notify(format!(
                "{} • quadro {f}",
                if mirror {
                    "Pose espelhada"
                } else {
                    "Pose colada"
                }
            )),
            Err(e) => self.notify(e.to_string()),
        }
    }

    pub fn pose_actions(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.pose_scope, Scope::Rig, "Rig inteiro");
            ui.selectable_value(&mut self.pose_scope, Scope::Bone, "Osso");
            ui.selectable_value(&mut self.pose_scope, Scope::Branch, "Ramo")
                .on_hover_text("Osso selecionado e descendentes");
        });
        ui.horizontal(|ui| {
            if ui
                .button("Copiar")
                .on_hover_text("Copiar pose · Alt+C")
                .clicked()
            {
                self.copy_pose();
            }
            let has_copy = self.copied_pose.is_some();
            if ui
                .add_enabled(has_copy, Button::new("Colar"))
                .on_hover_text("Colar pose · Alt+V")
                .clicked()
            {
                self.paste_pose(false, false);
            }
            if ui
                .add_enabled(has_copy, Button::new("Colar espelhada"))
                .on_hover_text("Colar no lado oposto · Alt+Shift+V")
                .clicked()
            {
                self.paste_pose(true, false);
            }
        });
        if ui
            .button("Espelhar pose atual")
            .on_hover_text("Refletir no eixo X do rig · Alt+M")
            .clicked()
        {
            self.paste_pose(true, true);
        }
    }
}
