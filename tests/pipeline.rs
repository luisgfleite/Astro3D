use astro3d::{
    Object, Scene, export,
    mesh::{Mesh, Shape},
    render::*,
    scene::{Curve, Pose},
};
use glam::Vec3;

#[test]
fn camera_motion_survives_render_and_interchange() -> anyhow::Result<()> {
    use astro3d::interchange;
    let mut scene = Scene::demo();
    for o in &mut scene.objects {
        o.keys.clear();
    }
    let mut renderer = Renderer::default();
    let render = |r: &mut Renderer, s: &Scene, f| r.render(s, f, Options::output(320, 180)).pixels;
    let initial = render(&mut renderer, &scene, 0.);
    scene.camera_keys.insert(0, scene.camera);
    let mut end = scene.camera;
    end.yaw += std::f32::consts::TAU;
    end.distance = 6.;
    end.roll = 0.4;
    end.fov = 52.;
    scene.camera_keys.insert(120, end);
    assert_eq!(initial, render(&mut renderer, &scene, 0.));
    assert!((scene.camera_at(60.).yaw - scene.camera.yaw - std::f32::consts::PI).abs() < 0.0001);
    let middle = render(&mut renderer, &scene, 60.);
    assert_ne!(initial, middle);
    scene.camera_curve = Curve::Step;
    assert_eq!(scene.camera_at(119.), scene.camera);
    assert_eq!(scene.camera_at(120.), end);
    scene.camera_curve = Curve::Smooth;
    let folder = tempfile::tempdir()?;
    for ext in ["astro", "glb", "gltf"] {
        let path = folder.path().join(format!("orbit.{ext}"));
        if ext == "astro" {
            scene.save(&path)?;
        } else {
            interchange::write(&scene, &path)?;
            let file = gltf::Gltf::open(&path)?;
            assert_eq!(file.cameras().len(), 1);
            assert_eq!(file.animations().next().unwrap().channels().count(), 2);
        }
        let restored = interchange::open(&path, 0)?;
        assert_eq!(restored.camera_keys, scene.camera_keys);
        assert_eq!(restored.objects.len(), scene.objects.len());
        assert_eq!(restored.camera_at(60.), scene.camera_at(60.));
    }
    scene.end = 119;
    assert!(scene.validate().is_err());
    Ok(())
}

#[test]
fn extruding_a_cube_face_keeps_the_cap_and_animation() {
    use astro3d::{
        extrude::{Extrusion, pick_face},
        scene::Camera,
    };
    let mut o = Object::default();
    o.edit(15, Pose::default(), true);
    let camera = Camera {
        target: Vec3::ZERO,
        yaw: 0.,
        pitch: 0.,
        ..Default::default()
    };
    let view = View::new(camera, 800, 600);
    let m = Mesh::generate(&o);
    let i = pick_face(&m, &view, glam::Mat4::IDENTITY, glam::vec2(400., 300.)).unwrap();
    let op = Extrusion::begin(m, i).unwrap();
    op.apply(&mut o, 0.75);
    let out = Mesh::generate(&o);
    out.validate().unwrap();
    assert_eq!(out.faces.len(), 20);
    assert_eq!(out.bounds().1.z, 1.75);
    assert!(o.keys.contains_key(&15));
    assert_eq!(o.shape, Shape::Mesh);
}

#[test]
fn animation_interpolates_and_survives_deleting_keys() {
    let mut o = Object::default();
    o.edit(0, Pose::default(), true);
    o.edit(
        20,
        Pose {
            rotation: Vec3::Y * 360.,
            scale: Vec3::splat(3.),
            ..Default::default()
        },
        false,
    );
    assert_eq!(o.at(5.).rotation.y, 90.);
    assert_eq!(o.at(10.).scale, Vec3::splat(2.));
    o.curve = Curve::Step;
    assert_eq!(o.at(19.).rotation.y, 0.);
    o.curve = Curve::Smooth;
    assert_eq!(o.at(5.).rotation.y, 56.25);
    assert_eq!(o.at(21.).rotation.y, 360.);
    o.remove_key(0);
    o.remove_key(20);
    assert_eq!(o.at(0.).rotation.y, 360.);
}

#[test]
fn procedural_geometry_has_valid_indices_and_normals() {
    for shape in Shape::BUILTINS {
        for n in [3, 12, 48] {
            let mut o = Object::new(shape);
            o.segments = n;
            let m = Mesh::generate(&o);
            m.validate().unwrap();
            assert!(m.normals.iter().all(|n| n.is_normalized()), "{shape:?}");
            for f in m.faces {
                let [a, b, c] = f.map(|i| m.vertices[i as usize]);
                assert!((b - a).cross(c - a).length() > 0.);
            }
        }
    }
}

#[test]
fn serialized_scene_and_validation() {
    let s = Scene::demo();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("scene.astro");
    s.save(&path).unwrap();
    s.save(&path).unwrap();
    let mut loaded = Scene::load(&path).unwrap();
    assert_eq!(s, loaded);
    loaded.end = 20;
    assert!(loaded.validate().is_err());
    loaded.end = 120;
    loaded.objects[0].pose.scale.y = 0.;
    assert!(loaded.save(&path).is_err());
    assert_eq!(Scene::load(&path).unwrap(), s);
}

#[test]
fn glb_has_a_real_turn_and_correct_duration() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("scene.glb");
    let scene = Scene::demo();
    export::glb(&scene, &path).unwrap();
    let g = gltf::Gltf::open(path).unwrap();
    assert_eq!(g.nodes().count(), 4);
    let anim = g.animations().next().unwrap();
    assert_eq!(anim.channels().count(), 6);
    let ch = anim
        .channels()
        .find(|c| c.target().property() == gltf::animation::Property::Rotation)
        .unwrap();
    let reader = ch.reader(|_| g.blob.as_deref());
    let times: Vec<_> = reader.read_inputs().unwrap().collect();
    assert_eq!(times.len(), 121);
    assert_eq!(times[120], 5.);
    let gltf::animation::util::ReadOutputs::Rotations(rot) = reader.read_outputs().unwrap() else {
        panic!()
    };
    for (i, r) in rot.into_f32().enumerate() {
        assert!(
            glam::Quat::from_array(r)
                .dot(scene.objects[0].at(i as f32).quat())
                .abs()
                > 0.9999
        );
    }
}

#[test]
fn obj_roundtrip_keeps_objects_and_skips_hidden() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("scene.obj");
    let mut scene = Scene::demo();
    scene.objects[0].hidden = true;
    export::obj(&scene, 42., &path).unwrap();
    let imported = astro3d::import(&path).unwrap();
    assert_eq!(imported.len(), 3);
    assert!(
        imported[0]
            .pose
            .position
            .distance(scene.objects[1].at(42.).position)
            < 0.002
    );
}

#[test]
fn cel_bands_and_ink_affect_output_without_changing_picking() {
    use astro3d::appearance::Material;
    let mut scene = Scene::demo();
    scene.objects.truncate(1);
    scene.objects[0].materials.push(Material {
        tint: [255, 120, 55],
        ..Default::default()
    });
    let mut renderer = Renderer::default();
    let opts = || Options::output(321, 199);
    let studio = renderer.render(&scene, 0., opts());
    scene.style.cel = true;
    let cel = renderer.render(&scene, 0., opts());
    assert_ne!(studio.pixels, cel.pixels);
    assert!(cel.rgb && cel.pixels.len() == 321 * 199 * 3);
    assert!(cel.pixels.last().copied().unwrap() > 0);
    let mut mono = scene.clone();
    mono.objects[0].materials.clear();
    assert_eq!(renderer.render(&mono, 0., opts()).ids, cel.ids);
    assert!(
        cel.pixels
            .as_chunks::<3>()
            .0
            .iter()
            .any(|[r, g, b]| r > g && g > b)
    );
    scene.style.outlines = true;
    let ink = renderer.render(&scene, 0., opts());
    assert_eq!(ink.ids, studio.ids);
    assert_ne!(ink.pixels, cel.pixels);
    assert!(ink.pixels.as_chunks::<3>().0.contains(&[9; 3]));
}

#[test]
fn render_changes_and_picking_respects_depth() {
    let mut scene = Scene::demo();
    let mut renderer = Renderer::default();
    let opts = || Options::output(240, 180);
    let a = renderer.render(&scene, 0., opts());
    let b = renderer.render(&scene, 20., opts());
    assert_ne!(a.pixels, b.pixels);
    assert_eq!(a.pick(0., 0.), None);
    assert!(a.ids.contains(&1));
    scene.objects[0].hidden = true;
    assert!(!renderer.render(&scene, 0., opts()).ids.contains(&1));
}
