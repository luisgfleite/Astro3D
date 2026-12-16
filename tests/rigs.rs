use anyhow::Result;
use astro3d::{
    Object, Scene, interchange,
    mesh::{Mesh, Shape},
    rig::Skin,
    roblox,
    scene::Pose,
};
use glam::{Mat4, Vec3};
use std::sync::Arc;

#[test]
fn apply_generic_clip_is_atomic() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut rig = bending();
    rig.objects[0].keys.clear();
    let path = dir.path().join("transfer.glb");
    interchange::write(&bending(), &path)?;
    interchange::apply_clip(&path, &mut rig, 0)?;
    assert!(vertex(&rig, 12.).abs_diff_eq(vertex(&bending(), 12.), 0.0001));
    rig.objects[0].name = "Different".into();
    let saved = rig.clone();
    assert!(interchange::apply_clip(&path, &mut rig, 0).is_err());
    assert_eq!(saved, rig);
    Ok(())
}

fn bending() -> Scene {
    let mut root = Object::new(Shape::Group);
    root.name = "Base".into();
    root.joint = true;
    root.pose.position = Vec3::X;
    let mut tip = Object::new(Shape::Group);
    tip.name = "Hinge".into();
    tip.joint = true;
    tip.parent = Some(2);
    tip.pose.position = Vec3::Y;
    let mut key = tip.pose;
    key.rotation.z = 90.;
    tip.edit(24, key, false);
    let mut body = Object::new(Shape::Mesh);
    body.name = "Cloth".into();
    body.mesh = Some(Arc::new(Mesh {
        vertices: vec![Vec3::X + Vec3::Y * 2., Vec3::ZERO, Vec3::X],
        normals: vec![Vec3::Z; 3],
        faces: vec![[0, 1, 2]],
    }));
    body.skin = Some(Arc::new(Skin {
        joints: vec![2, 0],
        inverse_bind: vec![
            Mat4::from_translation(-Vec3::X),
            Mat4::from_translation(-Vec3::X - Vec3::Y),
        ],
        indices: vec![[0, 1, 0, 0]; 3],
        weights: vec![[0.25, 0.75, 0., 0.], [1., 0., 0., 0.], [1., 0., 0., 0.]],
    }));
    Scene {
        objects: vec![tip, body, root],
        end: 24,
        ..Default::default()
    }
}
fn vertex(s: &Scene, f: f32) -> Vec3 {
    let i = s.objects.iter().position(|o| o.skin.is_some()).unwrap();
    s.geometry(i, &s.worlds(f)).0.vertices[0]
}
#[test]
fn animated_expression_and_texture_round_trip_on_a_skin() -> Result<()> {
    use astro3d::appearance::{Material, Texture};
    let mut scene = bending();
    scene.style.cel = true;
    scene.style.outlines = true;
    let o = &mut scene.objects[1];
    let mut target = (**o.mesh.as_ref().unwrap()).clone();
    target.vertices[0].y += 0.5;
    o.add_morph("Smile".into(), &target)?;
    target.vertices[2].z += 0.75;
    o.add_morph("Blink".into(), &target)?;
    o.key_weights(24, vec![1., 0.5]);
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(2, 2, image::Rgb([225, 11, 39]))
        .write_to(&mut bytes, image::ImageFormat::Png)?;
    o.materials.push(Material {
        texture: Some(Arc::new(Texture::decode(bytes.into_inner())?)),
        ..Default::default()
    });
    let tmp = tempfile::tempdir()?;
    let world = scene.worlds(12.);
    let v = scene.geometry_at(1, &world, 12.).0.vertices[0];
    assert!(!v.abs_diff_eq(vertex(&scene, 12.), 1e-4));
    for ext in ["astro", "glb", "gltf"] {
        let path = tmp.path().join(format!("skin.{ext}"));
        if ext == "astro" {
            scene.save(&path)?
        } else {
            interchange::write(&scene, &path)?
        }
        let result = interchange::open(&path, 0)?;
        let mesh = &result.objects[1];
        assert_eq!(scene.style, result.style);
        assert_eq!(mesh.morphs[1].name, "Blink");
        assert_eq!(mesh.materials, scene.objects[1].materials);
        assert!(result.geometry_at(1, &result.worlds(12.), 12.).0.vertices[0].abs_diff_eq(v, 1e-4));
        assert_eq!(mesh.weights_at(12.), vec![0.5, 0.25]);
    }
    Ok(())
}

#[test]
fn weighted_joint_round_trip() -> Result<()> {
    let s = bending();
    let dir = tempfile::tempdir()?;
    assert!(vertex(&s, 24.).abs_diff_eq(Vec3::new(0.25, 1.25, 0.), 0.00001));
    for ext in ["astro", "glb", "gltf"] {
        let path = dir.path().join(format!("bend.{ext}"));
        if ext == "astro" {
            s.save(&path)?;
        } else {
            interchange::write(&s, &path)?;
        }
        let imported = interchange::open(&path, 0)?;
        assert_eq!((imported.end, imported.fps), (24, 24));
        for f in 0..=24 {
            assert!(vertex(&s, f as f32).abs_diff_eq(vertex(&imported, f as f32), 0.0001));
        }
        assert_eq!(imported.objects[0].parent, Some(2));
        assert_eq!(imported.objects[1].skin, s.objects[1].skin);
    }
    let path = dir.path().join("pose.obj");
    astro3d::export::obj(&s, 24., &path)?;
    let obj = astro3d::import(&path)?;
    assert!(
        (obj[0].pose.position + obj[0].mesh.as_ref().unwrap().vertices[0])
            .abs_diff_eq(vertex(&s, 24.), 0.00001)
    );
    Ok(())
}
#[test]
fn merge_removal_and_corrupt_skins() -> Result<()> {
    let mut s = Scene::default();
    s.objects.push(Object::default());
    s.merge(bending())?;
    assert_eq!(s.objects[1].parent, Some(3));
    assert!(s.remove_object(3).is_err());
    s.remove_object(0)?;
    assert_eq!(s.objects, bending().objects);
    assert_eq!(s.end, 120);
    let mut broken = s.clone();
    broken.objects[2].parent = Some(0);
    assert!(broken.validate().is_err());
    let skin = Arc::make_mut(s.objects[1].skin.as_mut().unwrap());
    skin.indices[0][0] = 40;
    assert!(s.validate().is_err());
    Ok(())
}
#[test]
fn roblox_binary_and_xml_preserve_motion() -> Result<()> {
    let dir = tempfile::tempdir()?;
    for (kind, arm, n) in [("R15", "RightUpperArm", 16), ("R6", "Right Arm", 7)] {
        let mut s = roblox::template(kind)?;
        assert_eq!(s.objects.len(), n + 1);
        let i = s.objects.iter().position(|o| o.name == arm).unwrap();
        let rest = s.objects[i].pose;
        let frame = Pose {
            rotation: rest.rotation + Vec3::new(30., 10., -25.),
            ..rest
        };
        s.objects[i].edit(30, frame, false);
        s.objects[i].edit(60, rest, false);
        for ext in ["rbxm", "rbxmx", "glb"] {
            let path = dir.path().join(format!("{kind}.{ext}"));
            interchange::write(&s, &path)?;
            let back = interchange::open(&path, 0)?;
            assert_eq!((back.fps, back.end), (30, 60));
            for f in [0., 7., 15., 30., 45., 60.] {
                let orig = s.geometry(n, &s.worlds(f)).0;
                let imported = back.geometry(n, &back.worlds(f)).0;
                assert_eq!(orig.vertices.len(), imported.vertices.len());
                for (a, b) in orig.vertices.iter().zip(&imported.vertices) {
                    assert!(
                        a.abs_diff_eq(*b, 0.001),
                        "{kind} {ext} f={f} {a:?} vs {b:?}"
                    );
                }
            }
        }
    }
    Ok(())
}
#[test]
fn last_pose_deletion_restores_bind_transform() {
    let mut s = bending();
    let joint = &mut s.objects[0];
    joint.remove_key(0);
    joint.remove_key(24);
    assert_eq!(joint.at(24.), joint.pose);
    assert_eq!(joint.pose.rotation, Vec3::ZERO);
}
