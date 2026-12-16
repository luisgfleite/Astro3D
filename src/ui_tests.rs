use super::*;
#[test]
fn rig_pose_and_undo() {
    let mut h = Harness::new();
    h.app.perform(Action::New);
    h.app.insert_scene(astro3d::roblox::template("R15"));
    let id = h
        .app
        .scene
        .objects
        .iter()
        .position(|o| o.name == "RightLowerArm")
        .unwrap();
    h.app.selected = Some(id);
    h.app.seek(30);
    h.step(vec![], Modifiers::NONE);
    h.press(Key::B, Modifiers::NONE);
    assert!(!h.app.bones);
    h.press(Key::R, Modifiers::NONE);
    h.press(Key::Z, Modifiers::NONE);
    let rest = h.app.scene.objects[id].pose;
    h.mouse(pos2(500., 410.), pos2(565., 410.));
    let o = &h.app.scene.objects[id];
    assert_eq!(o.pose, rest);
    assert_eq!(o.keys[&0], rest);
    assert_ne!(o.keys[&30].rotation.z, rest.rotation.z);
    h.app.restore(false);
    assert!(h.app.scene.objects[id].keys.is_empty());
}
struct Harness {
    app: Studio,
    ctx: Context,
}
impl Harness {
    fn new() -> Self {
        let ctx = Context::default();
        let app = Studio::new(&ctx, std::iter::empty());
        let mut harness = Self { app, ctx };
        for _ in 0..3 {
            harness.step(vec![], Modifiers::NONE);
        }
        harness
    }
    fn step(&mut self, events: Vec<Event>, modifiers: Modifiers) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 920.))),
            events,
            modifiers,
            ..Default::default()
        };
        let _ = self.ctx.run(input, |ctx| self.app.show(ctx));
    }
    fn press(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.step(
                vec![Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers,
                }],
                modifiers,
            );
        }
    }
    fn mouse(&mut self, from: Pos2, to: Pos2) {
        self.step(vec![Event::PointerMoved(from)], Modifiers::NONE);
        for pressed in [true, false] {
            let pos = if pressed { from } else { to };
            self.step(
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
                Modifiers::NONE,
            );
            if pressed && from != to {
                self.step(vec![Event::PointerMoved(to)], Modifiers::NONE);
            }
        }
    }
    fn click(&mut self, pos: Pos2) {
        self.mouse(pos, pos);
    }
}
#[test]
fn select_scrub_and_edit() {
    let mut h = Harness::new();
    h.click(pos2(1210., 181.));
    assert_eq!(h.app.selected, Some(2));
    h.click(pos2(651., 751.));
    assert_eq!(h.app.current(), 60);
    h.press(Key::I, Modifiers::NONE);
    assert!(h.app.scene.objects[2].keys.contains_key(&60));
    h.press(Key::ArrowRight, Modifiers::NONE);
    h.press(Key::G, Modifiers::NONE);
    h.mouse(pos2(577., 515.), pos2(648., 505.));
    let obj = &h.app.scene.objects[2];
    assert!(obj.keys.contains_key(&61));
    assert!(obj.at(61.).position.x > obj.at(60.).position.x);
    h.press(Key::Z, Modifiers::COMMAND);
    assert!(!h.app.scene.objects[2].keys.contains_key(&61));
    h.press(Key::Y, Modifiers::COMMAND);
    assert!(h.app.scene.objects[2].keys.contains_key(&61));
}
#[test]
fn camera_keys_drag_and_undo_independently_of_the_free_view() {
    let mut h = Harness::new();
    let original = h.app.scene.camera;
    let object_keys = h.app.scene.objects[0].keys.clone();
    h.press(Key::C, Modifiers::NONE);
    assert!(h.app.camera_view);
    h.press(Key::I, Modifiers::NONE);
    h.app.seek(30);
    let from = pos2(500., 410.);
    h.step(vec![Event::PointerMoved(from)], Modifiers::NONE);
    for pressed in [true, false] {
        let pos = if pressed { from } else { from + vec2(65., 10.) };
        h.step(
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Secondary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
            Modifiers::NONE,
        );
        if pressed {
            h.step(
                vec![Event::PointerMoved(from + vec2(65., 10.))],
                Modifiers::NONE,
            );
        }
    }
    assert_ne!(h.app.scene.camera_keys[&30].yaw, original.yaw);
    h.mouse(pos2(421., 779.), pos2(498., 779.));
    assert!(h.app.scene.camera_keys.contains_key(&40));
    h.press(Key::I, Modifiers::SHIFT);
    assert!(!h.app.scene.camera_keys.contains_key(&40));
    h.press(Key::Z, Modifiers::COMMAND);
    assert!(h.app.scene.camera_keys.contains_key(&40));
    h.press(Key::C, Modifiers::NONE);
    assert!(!h.app.camera_view);
    assert_eq!(h.app.scene.camera, original);
    assert_eq!(h.app.scene.objects[0].keys, object_keys);
}

#[test]
fn playback_and_retime() {
    let mut h = Harness::new();
    h.click(pos2(556., 715.));
    assert!(h.app.playing);
    h.press(Key::Space, Modifiers::NONE);
    assert!(!h.app.playing);
    h.mouse(pos2(421., 779.), pos2(498., 779.));
    assert!(h.app.scene.objects[0].keys.contains_key(&40));
    assert!(!h.app.scene.objects[0].keys.contains_key(&30));
}

#[test]
fn pull_a_face_and_undo() {
    let mut h = Harness::new();
    h.app.perform(Action::New);
    h.app.add(Object::default());
    h.press(Key::E, Modifiers::NONE);
    h.mouse(pos2(568., 372.), pos2(568., 282.));
    assert_eq!(h.app.scene.objects[0].shape, Primitive::Mesh);
    h.press(Key::Z, Modifiers::COMMAND);
    assert_eq!(h.app.scene.objects[0].shape, Primitive::Cube);
}
#[test]
fn mirror_rig_and_branch_at_another_frame() {
    let mut h = Harness::new();
    h.app.perform(Action::New);
    h.app.insert_scene(astro3d::roblox::template("R15"));
    let index = |name: &str| {
        h.app
            .scene
            .objects
            .iter()
            .position(|o| o.name == name)
            .unwrap()
    };
    let (right, left, hand, foot) = (
        index("RightUpperArm"),
        index("LeftUpperArm"),
        index("LeftHand"),
        index("RightFoot"),
    );
    let mut pose = h.app.scene.objects[right].pose;
    pose.rotation.z = 58.;
    pose.position.x += 0.2;
    let rest = h.app.scene.objects[left].pose;
    h.app.scene.objects[right].edit(0, pose, true);
    h.app.selected = Some(right);
    h.app.pose_scope = poses::Scope::Branch;
    h.press(Key::C, Modifiers::ALT);
    h.app.seek(20);
    h.press(Key::V, Modifiers::ALT | Modifiers::SHIFT);
    let reflected = h.app.scene.objects[left].keys[&20];
    assert!((reflected.rotation.z + 58.).abs() < 0.001);
    assert!((reflected.position.x - rest.position.x + 0.2).abs() < 0.0001);
    assert!(h.app.scene.objects[hand].keys.contains_key(&20));
    assert!(h.app.scene.objects[foot].keys.is_empty());
    h.press(Key::Z, Modifiers::COMMAND);
    assert!(h.app.scene.objects[left].keys.is_empty());
    h.press(Key::V, Modifiers::ALT);
    assert_eq!(h.app.scene.objects[right].keys[&20], pose);
    h.app.pose_scope = poses::Scope::Rig;
    h.press(Key::M, Modifiers::ALT);
    assert!(
        h.app.scene.objects[left]
            .at(20.)
            .matrix()
            .abs_diff_eq(reflected.matrix(), 0.0001)
    );
    assert!(
        h.app.scene.objects[right]
            .at(20.)
            .matrix()
            .abs_diff_eq(h.app.scene.objects[right].pose.matrix(), 0.0001)
    );
    h.press(Key::M, Modifiers::ALT);
    assert!(
        h.app.scene.objects[right]
            .at(20.)
            .matrix()
            .abs_diff_eq(pose.matrix(), 0.0001)
    );
}

#[test]
fn combined_gizmo_drags_each_tool() {
    let mut h = Harness::new();
    h.app.perform(Action::New);
    h.app.add(Object::default());
    h.app.scene.camera.yaw = 0.;
    h.app.scene.camera.pitch = 0.;
    h.press(Key::Q, Modifiers::NONE);
    let center = pos2(568., 372.);
    h.mouse(center + vec2(82., 0.), center + vec2(112., 0.));
    let scale = h.app.scene.objects[0].pose.scale;
    assert!(scale.x > 1.2 && scale.y == 1. && scale.z == 1.);
    h.mouse(center + vec2(0., -191.), center + vec2(0., -222.));
    assert!(h.app.scene.objects[0].pose.position.y > 0.1);
    h.app.restore(false);
    h.mouse(center + vec2(102., -102.), center + vec2(-102., -102.));
    assert!((h.app.scene.objects[0].pose.rotation.z - 90.).abs() < 2.);
}

#[test]
fn mirror_separate_joint_roots_on_one_skin_only() {
    let mut h = Harness::new();
    let mut scene =
        astro3d::interchange::open(std::path::Path::new("examples/reed.glb"), 0).unwrap();
    let mesh = scene.objects.iter().position(|o| o.skin.is_some()).unwrap();
    let joints = scene.objects[mesh].skin.as_ref().unwrap().joints.clone();
    for &i in &joints {
        scene.objects[i].parent = None;
        scene.objects[i].keys.clear();
    }
    let (left, right) = (joints[0], joints[1]);
    scene.objects[left].name = "wing_L".into();
    scene.objects[right].name = "wing_R".into();
    let mut pose = scene.objects[left].pose;
    pose.scale.y *= 1.5;
    scene.objects[left].edit(0, pose, true);
    let other = scene.objects[right].clone();
    scene.objects.push(other.clone());
    scene.validate().unwrap();
    h.app.scene = scene;
    h.app.selected = Some(mesh);
    h.app.paste_pose(true, true);
    let wing = &h.app.scene.objects[right];
    assert_eq!(wing.keys[&0].scale.y, wing.pose.scale.y * 1.5);
    assert_eq!(h.app.scene.objects.last().unwrap(), &other);
}

#[test]
fn r6_mirror_uses_rest_axes_and_rolls_back_missing_pairs() {
    let mut scene = astro3d::roblox::template("R6").unwrap();
    let id = |name: &str| scene.objects.iter().position(|o| o.name == name).unwrap();
    let (right, left) = (id("Right Arm"), id("Left Arm"));
    scene.objects[right].name = "arm.R".into();
    scene.objects[left].name = "arm.L".into();
    let mut pose = scene.objects[right].pose;
    pose.rotation += glam::Vec3::new(15., 22., 39.);
    pose.position.x += 0.15;
    scene.objects[right].edit(0, pose, true);
    let mut h = Harness::new();
    h.app.scene = scene;
    h.app.selected = Some(right);
    h.app.pose_scope = poses::Scope::Bone;
    h.app.copy_pose();
    h.app.seek(13);
    h.app.paste_pose(true, false);
    let world = h.app.scene.worlds(13.);
    let mirror = glam::Mat4::from_scale(glam::Vec3::new(-1., 1., 1.));
    assert!(world[left].abs_diff_eq(mirror * world[right] * mirror, 0.0001));
    h.app.pose_scope = poses::Scope::Rig;
    h.app.copy_pose();
    h.app.scene.objects[left].name = "Unpaired".into();
    h.app.seek(27);
    let before = h.app.scene.clone();
    h.app.paste_pose(true, false);
    assert_eq!(before, h.app.scene);
    assert!(h.app.message.as_ref().unwrap().0.contains("ausente"));
}
