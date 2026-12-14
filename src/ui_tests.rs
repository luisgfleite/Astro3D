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
