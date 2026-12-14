"""Optional, isolated Blender bridge. Native GLB handles all editor data."""
import bpy
import sys

source, dest, fps, end = sys.argv[sys.argv.index("--") + 1:]
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.frame_start = 0
if source.lower().endswith(".fbx"):
    bpy.ops.import_scene.fbx(filepath=source, anim_offset=0, use_anim=True)
    scene.frame_end = max([1] + [round(a.frame_range[1]) for a in bpy.data.actions])
    bpy.ops.export_scene.gltf(filepath=dest, export_format="GLB", export_skins=True,
        export_animations=True, export_animation_mode="ACTIONS",
        export_force_sampling=True, export_frame_range=False, export_materials="NONE")
else:
    scene.render.fps = int(fps)
    scene.render.fps_base = 1
    scene.frame_end = int(end)
    bpy.ops.import_scene.gltf(filepath=source, bone_heuristic="BLENDER")
    scene.frame_set(0)
    # Blender's glTF importer adds a hidden bone display mesh. Keep it out of FBX.
    shapes = {bone.custom_shape for obj in scene.objects if obj.type == "ARMATURE"
              for bone in obj.pose.bones if bone.custom_shape}
    for shape in shapes:
        bpy.data.objects.remove(shape, do_unlink=True)
    bpy.ops.export_scene.fbx(filepath=dest, add_leaf_bones=False,
        bake_anim=bool(bpy.data.actions), bake_anim_use_all_actions=False,
        bake_anim_use_nla_strips=False, bake_anim_simplify_factor=0.0,
        use_custom_props=False, use_mesh_modifiers=False)
