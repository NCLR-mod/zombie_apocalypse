// 由 Zombie Apocalypses 1.3.11 的 5 个模型与动画类 1:1 转换生成（块、UV、层级、PartPose 与关键帧均一致）。
use mod_api::{AnimationHolder, AnimationChannel, AnimationTarget, CubeDeformation, CubeListBuilder, Identifier, Interpolation, Keyframe, LayerDefinition, MeshDefinition, PartPose};

#[derive(Clone, Copy)]
pub(crate) enum AnimTarget { POS, ROT, SCALE }

pub(crate) struct AnimChan {
    pub bone: &'static str,
    pub target: AnimTarget,
    pub keys: &'static [[f32; 4]],
}

pub(crate) struct AnimDef {
    pub name: &'static str,
    pub length: f32,
    pub looping: bool,
    pub channels: &'static [AnimChan],
}

pub(crate) fn model_zombie001() -> MeshDefinition {
    let mut mesh = MeshDefinition::new();
    let p_root = mesh.root();
    let p_0 = mesh.add_or_replace_child(p_root, "Zombie001", CubeListBuilder::create(), PartPose::offset(0.0f32,24.0f32,0.0f32));
    let p_1 = mesh.add_or_replace_child(p_0, "Left Leg", CubeListBuilder::create().tex_offs(32, 32).add_box([-2.0f32,0.0f32,-2.0f32], [4.0f32,12.0f32,4.0f32]), PartPose::offset(1.9f32,-12.0f32,0.0f32));
    let p_2 = mesh.add_or_replace_child(p_0, "Right Leg", CubeListBuilder::create().tex_offs(16, 32).add_box([-2.0f32,0.0f32,-2.0f32], [4.0f32,12.0f32,4.0f32]), PartPose::offset(-1.9f32,-12.0f32,0.0f32));
    let p_3 = mesh.add_or_replace_child(p_0, "Waist", CubeListBuilder::create(), PartPose::offset_and_rotation(0.0f32,-12.0f32,0.0f32,-0.3054f32,0.0f32,0.0f32));
    let p_4 = mesh.add_or_replace_child(p_3, "cube_r1", CubeListBuilder::create().tex_offs(48, 34).add_box([-0.592f32,0.1194f32,-0.5f32], [1.0f32,4.0f32,1.0f32]), PartPose::offset_and_rotation(-0.4343f32,-5.3902f32,0.0f32,0.0f32,0.0f32,1.3526f32));
    let p_5 = mesh.add_or_replace_child(p_3, "cube_r2", CubeListBuilder::create().tex_offs(32, 48).add_box([-0.592f32,0.1194f32,-0.5f32], [1.0f32,4.0f32,1.0f32]), PartPose::offset_and_rotation(-0.4343f32,-7.3902f32,0.0f32,0.0f32,0.0f32,1.3526f32));
    let p_6 = mesh.add_or_replace_child(p_3, "cube_r3", CubeListBuilder::create().tex_offs(48, 29).add_box([-0.592f32,0.1194f32,-0.5f32], [1.0f32,4.0f32,1.0f32]), PartPose::offset_and_rotation(-0.4343f32,-10.3902f32,0.0f32,0.0f32,0.0f32,1.3526f32));
    let p_7 = mesh.add_or_replace_child(p_3, "cube_r4", CubeListBuilder::create().tex_offs(40, 48).add_box([-0.592f32,0.1194f32,-0.5f32], [1.0f32,4.0f32,1.0f32]), PartPose::offset_and_rotation(-0.4343f32,-7.3902f32,0.0f32,0.0f32,0.0f32,-1.3526f32));
    let p_8 = mesh.add_or_replace_child(p_3, "cube_r5", CubeListBuilder::create().tex_offs(48, 39).add_box([-0.592f32,0.1194f32,-0.5f32], [1.0f32,4.0f32,1.0f32]), PartPose::offset_and_rotation(-0.4343f32,-4.3902f32,0.0f32,0.0f32,0.0f32,-1.3526f32));
    let p_9 = mesh.add_or_replace_child(p_3, "cube_r6", CubeListBuilder::create().tex_offs(36, 48).add_box([-0.592f32,0.1194f32,-0.5f32], [1.0f32,4.0f32,1.0f32]), PartPose::offset_and_rotation(-0.4343f32,-10.3902f32,0.0f32,0.0f32,0.0f32,-1.3526f32));
    let p_10 = mesh.add_or_replace_child(p_3, "cube_r7", CubeListBuilder::create().tex_offs(48, 16).add_box([-3.0657f32,-12.0f32,0.5f32], [1.0f32,12.0f32,1.0f32]), PartPose::offset_and_rotation(2.5657f32,-0.3902f32,-1.0f32,0.0f32,0.0f32,-0.0436f32));
    let p_11 = mesh.add_or_replace_child(p_3, "Body", CubeListBuilder::create().tex_offs(0, 0).add_box([-4.0f32,-12.0f32,-2.0f32], [4.0f32,12.0f32,4.0f32]).tex_offs(0, 16).add_box_with([-4.0f32,-12.0f32,-2.0f32], [4.0f32,12.0f32,4.0f32], CubeDeformation::new(0.25f32)), PartPose::offset_and_rotation(0.0f32,0.0f32,0.0f32,0.0f32,0.0f32,-0.3054f32));
    let p_12 = mesh.add_or_replace_child(p_11, "Right Arm", CubeListBuilder::create().tex_offs(16, 0).add_box([-3.0f32,-2.0f32,-2.0f32], [4.0f32,12.0f32,4.0f32]).tex_offs(16, 16).add_box_with([-3.0f32,-2.0f32,-2.0f32], [4.0f32,12.0f32,4.0f32], CubeDeformation::new(0.25f32)), PartPose::offset_and_rotation(-5.0f32,-10.0f32,0.0f32,0.48f32,0.0f32,0.2618f32));
    let p_13 = mesh.add_or_replace_child(p_11, "bone2", CubeListBuilder::create().tex_offs(44, 48).add_box([-1.0f32,-7.0f32,-1.0f32], [2.0f32,1.0f32,1.0f32]).tex_offs(44, 50).add_box([-1.0f32,-12.0f32,-1.0f32], [1.0f32,2.0f32,1.0f32]).tex_offs(52, 31).add_box([-1.0f32,-8.0f32,-1.0f32], [1.0f32,1.0f32,1.0f32]).tex_offs(50, 46).add_box([-1.0f32,-4.0f32,-1.0f32], [1.0f32,2.0f32,1.0f32]), PartPose::offset(1.0f32,0.0f32,-1.0f32));
    let p_14 = mesh.add_or_replace_child(p_11, "bone3", CubeListBuilder::create().tex_offs(48, 44).add_box([-1.0f32,-7.0f32,-1.0f32], [2.0f32,1.0f32,1.0f32]).tex_offs(48, 50).add_box([-1.0f32,-12.0f32,-1.0f32], [1.0f32,2.0f32,1.0f32]).tex_offs(52, 33).add_box([-1.0f32,-8.0f32,-1.0f32], [1.0f32,1.0f32,1.0f32]).tex_offs(52, 16).add_box([-1.0f32,-4.0f32,-1.0f32], [1.0f32,2.0f32,1.0f32]), PartPose::offset(1.0f32,0.0f32,2.0f32));
    let p_15 = mesh.add_or_replace_child(p_3, "Body2", CubeListBuilder::create().tex_offs(48, 0).add_box([0.0f32,-12.0f32,-2.0f32], [4.0f32,12.0f32,4.0f32]).tex_offs(16, 48).add_box_with([0.0f32,-12.0f32,-2.0f32], [4.0f32,12.0f32,4.0f32], CubeDeformation::new(0.25f32)), PartPose::offset_and_rotation(0.0f32,0.0f32,0.0f32,0.0f32,0.0f32,0.3054f32));
    let p_16 = mesh.add_or_replace_child(p_15, "Left Arm", CubeListBuilder::create().tex_offs(0, 32).add_box([-1.0f32,-2.0f32,-2.0f32], [4.0f32,12.0f32,4.0f32]).tex_offs(32, 0).add_box_with([-1.0f32,-2.0f32,-2.0f32], [4.0f32,12.0f32,4.0f32], CubeDeformation::new(0.25f32)), PartPose::offset_and_rotation(5.0f32,-10.0f32,0.0f32,0.3054f32,0.0f32,-0.2618f32));
    let p_17 = mesh.add_or_replace_child(p_15, "bone4", CubeListBuilder::create().tex_offs(52, 19).add_box([-1.0f32,-6.0f32,-2.0f32], [1.0f32,2.0f32,1.0f32]).tex_offs(52, 22).add_box([-1.0f32,-10.0f32,-2.0f32], [1.0f32,2.0f32,1.0f32]).tex_offs(52, 35).add_box([-2.0f32,-10.0f32,-2.0f32], [1.0f32,1.0f32,1.0f32]).tex_offs(52, 37).add_box([-1.0f32,-12.0f32,-2.0f32], [1.0f32,1.0f32,1.0f32]), PartPose::offset(0f32,0f32,0f32));
    let p_18 = mesh.add_or_replace_child(p_15, "bone5", CubeListBuilder::create().tex_offs(52, 25).add_box([-1.0f32,-6.0f32,-2.0f32], [1.0f32,2.0f32,1.0f32]).tex_offs(52, 28).add_box([-1.0f32,-10.0f32,-2.0f32], [1.0f32,2.0f32,1.0f32]).tex_offs(52, 39).add_box([-2.0f32,-10.0f32,-2.0f32], [1.0f32,1.0f32,1.0f32]).tex_offs(52, 41).add_box([-1.0f32,-12.0f32,-2.0f32], [1.0f32,1.0f32,1.0f32]), PartPose::offset(0.0f32,0.0f32,3.0f32));
    mesh
}

pub(crate) fn model_zombie002() -> MeshDefinition {
    let mut mesh = MeshDefinition::new();
    let p_root = mesh.root();
    let p_0 = mesh.add_or_replace_child(p_root, "Zombie002", CubeListBuilder::create(), PartPose::offset(0.0f32,24.0f32,0.0f32));
    let p_1 = mesh.add_or_replace_child(p_0, "Head", CubeListBuilder::create().tex_offs(0, 0).add_box([-4.0f32,-1.0f32,-4.0f32], [8.0f32,5.0f32,8.0f32]).tex_offs(0, 24).add_box([0.0f32,-4.0f32,0.0f32], [4.0f32,3.0f32,4.0f32]).tex_offs(24, 13).add_box([0.0f32,-2.0f32,-3.0f32], [3.0f32,1.0f32,3.0f32]).tex_offs(24, 17).add_box([2.0f32,-3.0f32,-1.0f32], [1.0f32,1.0f32,1.0f32]).tex_offs(16, 24).add_box([0.0f32,-3.0f32,-2.0f32], [2.0f32,1.0f32,2.0f32]).tex_offs(0, 13).add_box([-4.0f32,-4.0f32,-4.0f32], [4.0f32,3.0f32,8.0f32]), PartPose::offset(0.0f32,-4.0f32,0.0f32));
    mesh
}

pub(crate) fn model_zombie003() -> MeshDefinition {
    let mut mesh = MeshDefinition::new();
    let p_root = mesh.root();
    let p_0 = mesh.add_or_replace_child(p_root, "Zombie003", CubeListBuilder::create(), PartPose::offset(0.0f32,12.0f32,0.0f32));
    let p_1 = mesh.add_or_replace_child(p_0, "Left Leg", CubeListBuilder::create().tex_offs(16, 16).add_box([-2.0f32,0.0f32,-2.0f32], [4.0f32,12.0f32,4.0f32]), PartPose::offset(1.9f32,0.0f32,0.0f32));
    let p_2 = mesh.add_or_replace_child(p_0, "Right Leg", CubeListBuilder::create().tex_offs(0, 16).add_box([-2.0f32,0.0f32,-2.0f32], [4.0f32,12.0f32,4.0f32]), PartPose::offset(-1.9f32,0.0f32,0.0f32));
    let p_3 = mesh.add_or_replace_child(p_0, "Body", CubeListBuilder::create().tex_offs(0, 32).add_box([-4.0f32,-1.4016f32,-1.9492f32], [8.0f32,2.0f32,4.0f32]), PartPose::offset(0.0f32,-1.0f32,-3.0f32));
    let p_4 = mesh.add_or_replace_child(p_3, "bone6", CubeListBuilder::create(), PartPose::offset(0.0f32,-3.4016f32,0.0508f32));
    let p_5 = mesh.add_or_replace_child(p_4, "Body_r1", CubeListBuilder::create().tex_offs(24, 34).add_box([-1.5f32,-7.0f32,-2.0f32], [1.0f32,6.0f32,1.0f32]), PartPose::offset_and_rotation(1.0f32,4.0f32,1.0f32,-0.3491f32,0.0f32,0.0f32));
    let p_6 = mesh.add_or_replace_child(p_4, "bone4", CubeListBuilder::create().tex_offs(32, 6).add_box([-3.0f32,-1.0f32,1.0f32], [6.0f32,1.0f32,1.0f32]), PartPose::offset(0.0f32,1.0f32,-1.0f32));
    let p_7 = mesh.add_or_replace_child(p_6, "cube_r1", CubeListBuilder::create().tex_offs(24, 32).add_box([-2.0f32,-1.0f32,0.0f32], [5.0f32,1.0f32,1.0f32]), PartPose::offset_and_rotation(3.0f32,0.0f32,0.0f32,0.0f32,0.8727f32,0.0f32));
    let p_8 = mesh.add_or_replace_child(p_6, "cube_r2", CubeListBuilder::create().tex_offs(32, 22).add_box([-4.0f32,-1.0f32,-1.0f32], [5.0f32,1.0f32,1.0f32]), PartPose::offset_and_rotation(-3.0f32,0.0f32,1.0f32,0.0f32,-0.829f32,0.0f32));
    let p_9 = mesh.add_or_replace_child(p_4, "bone3", CubeListBuilder::create().tex_offs(32, 4).add_box([-3.0f32,-1.0f32,1.0f32], [6.0f32,1.0f32,1.0f32]), PartPose::offset(0.0f32,-2.0f32,0.0f32));
    let p_10 = mesh.add_or_replace_child(p_9, "cube_r3", CubeListBuilder::create().tex_offs(32, 20).add_box([-2.0f32,-1.0f32,0.0f32], [5.0f32,1.0f32,1.0f32]), PartPose::offset_and_rotation(3.0f32,0.0f32,0.0f32,0.0f32,0.8727f32,0.0f32));
    let p_11 = mesh.add_or_replace_child(p_9, "cube_r4", CubeListBuilder::create().tex_offs(32, 18).add_box([-4.0f32,-1.0f32,-1.0f32], [5.0f32,1.0f32,1.0f32]), PartPose::offset_and_rotation(-3.0f32,0.0f32,1.0f32,0.0f32,-0.829f32,0.0f32));
    let p_12 = mesh.add_or_replace_child(p_4, "bone7", CubeListBuilder::create().tex_offs(28, 34).add_box([-0.5f32,-6.0f32,0.5f32], [1.0f32,6.0f32,1.0f32]), PartPose::offset(0.0f32,-3.0f32,1.0f32));
    let p_13 = mesh.add_or_replace_child(p_12, "bone2", CubeListBuilder::create().tex_offs(32, 2).add_box([-3.0f32,-1.0f32,1.0f32], [6.0f32,1.0f32,1.0f32]), PartPose::offset(0.0f32,-2.0f32,-1.0f32));
    let p_14 = mesh.add_or_replace_child(p_13, "cube_r5", CubeListBuilder::create().tex_offs(32, 16).add_box([-2.0f32,-1.0f32,0.0f32], [5.0f32,1.0f32,1.0f32]), PartPose::offset_and_rotation(3.0f32,0.0f32,0.0f32,0.0f32,0.8727f32,0.0f32));
    let p_15 = mesh.add_or_replace_child(p_13, "cube_r6", CubeListBuilder::create().tex_offs(32, 14).add_box([-4.0f32,-1.0f32,-1.0f32], [5.0f32,1.0f32,1.0f32]), PartPose::offset_and_rotation(-3.0f32,0.0f32,1.0f32,0.0f32,-0.829f32,0.0f32));
    let p_16 = mesh.add_or_replace_child(p_12, "bone", CubeListBuilder::create().tex_offs(32, 0).add_box([-3.0f32,-1.0f32,1.0f32], [6.0f32,1.0f32,1.0f32]), PartPose::offset(0.0f32,-5.0f32,-1.0f32));
    let p_17 = mesh.add_or_replace_child(p_16, "cube_r7", CubeListBuilder::create().tex_offs(32, 10).add_box([-2.0f32,-1.0f32,0.0f32], [5.0f32,1.0f32,1.0f32]), PartPose::offset_and_rotation(3.0f32,0.0f32,0.0f32,0.0f32,0.8727f32,0.0f32));
    let p_18 = mesh.add_or_replace_child(p_16, "cube_r8", CubeListBuilder::create().tex_offs(32, 12).add_box([-4.0f32,-1.0f32,-1.0f32], [5.0f32,1.0f32,1.0f32]), PartPose::offset_and_rotation(-3.0f32,0.0f32,1.0f32,0.0f32,-0.829f32,0.0f32));
    let p_19 = mesh.add_or_replace_child(p_12, "bone8", CubeListBuilder::create(), PartPose::offset(0.0f32,-6.0f32,1.0f32));
    let p_20 = mesh.add_or_replace_child(p_19, "Body_r2", CubeListBuilder::create().tex_offs(32, 34).add_box([-0.5f32,1.0f32,-2.0f32], [1.0f32,6.0f32,1.0f32]), PartPose::offset_and_rotation(0.0f32,-7.0f32,-1.0f32,0.3927f32,0.0f32,0.0f32));
    let p_21 = mesh.add_or_replace_child(p_19, "bone5", CubeListBuilder::create().tex_offs(32, 8).add_box([-3.0f32,-1.0f32,1.0f32], [6.0f32,1.0f32,1.0f32]), PartPose::offset(0.0f32,-1.0f32,-3.0f32));
    let p_22 = mesh.add_or_replace_child(p_21, "cube_r9", CubeListBuilder::create().tex_offs(32, 26).add_box([-2.0f32,-1.0f32,0.0f32], [5.0f32,1.0f32,1.0f32]), PartPose::offset_and_rotation(3.0f32,0.0f32,0.0f32,0.0f32,0.8727f32,0.0f32));
    let p_23 = mesh.add_or_replace_child(p_21, "cube_r10", CubeListBuilder::create().tex_offs(32, 24).add_box([-4.0f32,-1.0f32,-1.0f32], [5.0f32,1.0f32,1.0f32]), PartPose::offset_and_rotation(-3.0f32,0.0f32,1.0f32,0.0f32,-0.829f32,0.0f32));
    let p_24 = mesh.add_or_replace_child(p_19, "Head", CubeListBuilder::create().tex_offs(0, 0).add_box([-4.0f32,-8.0f32,-4.0f32], [8.0f32,8.0f32,8.0f32]), PartPose::offset(0.0f32,-4.0f32,-2.0f32));
    mesh
}

pub(crate) fn model_zombie004() -> MeshDefinition {
    let mut mesh = MeshDefinition::new();
    let p_root = mesh.root();
    let p_0 = mesh.add_or_replace_child(p_root, "Zombie004", CubeListBuilder::create(), PartPose::offset(0.0f32,12.0f32,0.0f32));
    let p_1 = mesh.add_or_replace_child(p_0, "Left Leg", CubeListBuilder::create().tex_offs(16, 16).add_box([-2.0f32,0.0f32,-2.0f32], [4.0f32,12.0f32,4.0f32]), PartPose::offset(1.9f32,0.0f32,0.0f32));
    let p_2 = mesh.add_or_replace_child(p_0, "Right Leg", CubeListBuilder::create().tex_offs(0, 16).add_box([-2.0f32,0.0f32,-2.0f32], [4.0f32,12.0f32,4.0f32]), PartPose::offset(-1.9f32,0.0f32,0.0f32));
    let p_3 = mesh.add_or_replace_child(p_0, "Body", CubeListBuilder::create().tex_offs(0, 32).add_box([-4.0f32,-1.4016f32,-1.9492f32], [8.0f32,2.0f32,4.0f32]), PartPose::offset(0.0f32,-1.0f32,0.0f32));
    let p_4 = mesh.add_or_replace_child(p_3, "bone6", CubeListBuilder::create(), PartPose::offset(0.0f32,-3.4016f32,0.0508f32));
    let p_5 = mesh.add_or_replace_child(p_4, "Body_r1", CubeListBuilder::create().tex_offs(24, 34).add_box([-1.5f32,-7.0f32,-2.0f32], [1.0f32,6.0f32,1.0f32]), PartPose::offset_and_rotation(1.0f32,4.0f32,1.0f32,-0.3491f32,0.0f32,0.0f32));
    let p_6 = mesh.add_or_replace_child(p_4, "bone4", CubeListBuilder::create().tex_offs(32, 6).add_box([-3.0f32,-1.0f32,1.0f32], [6.0f32,1.0f32,1.0f32]), PartPose::offset(0.0f32,1.0f32,-1.0f32));
    let p_7 = mesh.add_or_replace_child(p_6, "cube_r1", CubeListBuilder::create().tex_offs(24, 32).add_box([-2.0f32,-1.0f32,0.0f32], [5.0f32,1.0f32,1.0f32]), PartPose::offset_and_rotation(3.0f32,0.0f32,0.0f32,0.0f32,0.8727f32,0.0f32));
    let p_8 = mesh.add_or_replace_child(p_6, "cube_r2", CubeListBuilder::create().tex_offs(32, 22).add_box([-4.0f32,-1.0f32,-1.0f32], [5.0f32,1.0f32,1.0f32]), PartPose::offset_and_rotation(-3.0f32,0.0f32,1.0f32,0.0f32,-0.829f32,0.0f32));
    let p_9 = mesh.add_or_replace_child(p_4, "bone3", CubeListBuilder::create().tex_offs(32, 4).add_box([-3.0f32,-1.0f32,1.0f32], [6.0f32,1.0f32,1.0f32]), PartPose::offset(0.0f32,-2.0f32,0.0f32));
    let p_10 = mesh.add_or_replace_child(p_9, "cube_r3", CubeListBuilder::create().tex_offs(32, 20).add_box([-2.0f32,-1.0f32,0.0f32], [5.0f32,1.0f32,1.0f32]), PartPose::offset_and_rotation(3.0f32,0.0f32,0.0f32,0.0f32,0.8727f32,0.0f32));
    let p_11 = mesh.add_or_replace_child(p_9, "cube_r4", CubeListBuilder::create().tex_offs(32, 18).add_box([-4.0f32,-1.0f32,-1.0f32], [5.0f32,1.0f32,1.0f32]), PartPose::offset_and_rotation(-3.0f32,0.0f32,1.0f32,0.0f32,-0.829f32,0.0f32));
    let p_12 = mesh.add_or_replace_child(p_4, "bone7", CubeListBuilder::create().tex_offs(28, 34).add_box([-0.5f32,-6.0f32,0.5f32], [1.0f32,6.0f32,1.0f32]), PartPose::offset(0.0f32,-3.0f32,1.0f32));
    let p_13 = mesh.add_or_replace_child(p_12, "bone2", CubeListBuilder::create().tex_offs(32, 2).add_box([-3.0f32,-1.0f32,1.0f32], [6.0f32,1.0f32,1.0f32]), PartPose::offset(0.0f32,-2.0f32,-1.0f32));
    let p_14 = mesh.add_or_replace_child(p_13, "cube_r5", CubeListBuilder::create().tex_offs(32, 16).add_box([-2.0f32,-1.0f32,0.0f32], [5.0f32,1.0f32,1.0f32]), PartPose::offset_and_rotation(3.0f32,0.0f32,0.0f32,0.0f32,0.8727f32,0.0f32));
    let p_15 = mesh.add_or_replace_child(p_13, "cube_r6", CubeListBuilder::create().tex_offs(32, 14).add_box([-4.0f32,-1.0f32,-1.0f32], [5.0f32,1.0f32,1.0f32]), PartPose::offset_and_rotation(-3.0f32,0.0f32,1.0f32,0.0f32,-0.829f32,0.0f32));
    let p_16 = mesh.add_or_replace_child(p_12, "bone", CubeListBuilder::create().tex_offs(32, 0).add_box([-3.0f32,-1.0f32,1.0f32], [6.0f32,1.0f32,1.0f32]), PartPose::offset(0.0f32,-5.0f32,-1.0f32));
    let p_17 = mesh.add_or_replace_child(p_16, "cube_r7", CubeListBuilder::create().tex_offs(32, 10).add_box([-2.0f32,-1.0f32,0.0f32], [5.0f32,1.0f32,1.0f32]), PartPose::offset_and_rotation(3.0f32,0.0f32,0.0f32,0.0f32,0.8727f32,0.0f32));
    let p_18 = mesh.add_or_replace_child(p_16, "cube_r8", CubeListBuilder::create().tex_offs(32, 12).add_box([-4.0f32,-1.0f32,-1.0f32], [5.0f32,1.0f32,1.0f32]), PartPose::offset_and_rotation(-3.0f32,0.0f32,1.0f32,0.0f32,-0.829f32,0.0f32));
    let p_19 = mesh.add_or_replace_child(p_12, "bone8", CubeListBuilder::create(), PartPose::offset(0.0f32,-6.0f32,1.0f32));
    let p_20 = mesh.add_or_replace_child(p_19, "Body_r2", CubeListBuilder::create().tex_offs(32, 34).add_box([-0.5f32,1.0f32,-2.0f32], [1.0f32,6.0f32,1.0f32]), PartPose::offset_and_rotation(0.0f32,-7.0f32,-1.0f32,0.3927f32,0.0f32,0.0f32));
    let p_21 = mesh.add_or_replace_child(p_19, "bone5", CubeListBuilder::create().tex_offs(32, 8).add_box([-3.0f32,-1.0f32,1.0f32], [6.0f32,1.0f32,1.0f32]), PartPose::offset(0.0f32,-1.0f32,-3.0f32));
    let p_22 = mesh.add_or_replace_child(p_21, "cube_r9", CubeListBuilder::create().tex_offs(32, 26).add_box([-2.0f32,-1.0f32,0.0f32], [5.0f32,1.0f32,1.0f32]), PartPose::offset_and_rotation(3.0f32,0.0f32,0.0f32,0.0f32,0.8727f32,0.0f32));
    let p_23 = mesh.add_or_replace_child(p_21, "cube_r10", CubeListBuilder::create().tex_offs(32, 24).add_box([-4.0f32,-1.0f32,-1.0f32], [5.0f32,1.0f32,1.0f32]), PartPose::offset_and_rotation(-3.0f32,0.0f32,1.0f32,0.0f32,-0.829f32,0.0f32));
    mesh
}

pub(crate) fn model_worms() -> MeshDefinition {
    let mut mesh = MeshDefinition::new();
    let p_root = mesh.root();
    let p_0 = mesh.add_or_replace_child(p_root, "Zombie", CubeListBuilder::create(), PartPose::offset(0.0f32,24.0f32,0.0f32));
    let p_1 = mesh.add_or_replace_child(p_0, "Head", CubeListBuilder::create().tex_offs(0, 14).add_box([-2.0f32,-1.0f32,-1.0f32], [1.0f32,1.0f32,2.0f32]), PartPose::offset(0f32,0f32,0f32));
    let p_2 = mesh.add_or_replace_child(p_1, "Boby", CubeListBuilder::create(), PartPose::offset(0f32,0f32,0f32));
    let p_3 = mesh.add_or_replace_child(p_2, "group", CubeListBuilder::create().tex_offs(0, 9).add_box([-1.0f32,-2.0f32,-1.5f32], [2.0f32,2.0f32,3.0f32]), PartPose::offset(0f32,0f32,0f32));
    let p_4 = mesh.add_or_replace_child(p_3, "group4", CubeListBuilder::create(), PartPose::offset(0f32,0f32,0f32));
    let p_5 = mesh.add_or_replace_child(p_4, "cube_r3", CubeListBuilder::create().tex_offs(10, 9).add_box([0.0f32,-2.0f32,-2.0f32], [0.0f32,2.0f32,4.0f32]), PartPose::offset_and_rotation(-1.0f32,-2.0f32,0.0f32,0.0f32,0.0f32,1.1781f32));
    let p_6 = mesh.add_or_replace_child(p_3, "group2", CubeListBuilder::create().tex_offs(0, 4).add_box([0.0f32,-1.7f32,-1.2f32], [3.0f32,1.7f32,2.5f32]), PartPose::offset(0f32,0f32,0f32));
    let p_7 = mesh.add_or_replace_child(p_6, "group5", CubeListBuilder::create(), PartPose::offset(0f32,0f32,0f32));
    let p_8 = mesh.add_or_replace_child(p_7, "cube_r2", CubeListBuilder::create().tex_offs(12, 0).add_box([-0.3827f32,-3.0f32,-2.0f32], [0.0f32,2.0f32,4.0f32]), PartPose::offset_and_rotation(0.0f32,-1.0f32,0.0f32,0.0f32,0.0f32,1.1781f32));
    let p_9 = mesh.add_or_replace_child(p_6, "group3", CubeListBuilder::create().tex_offs(12, 6).add_box([2.0f32,-1.4f32,-1.0f32], [3.0f32,1.4f32,2.0f32]), PartPose::offset(0f32,0f32,0f32));
    let p_10 = mesh.add_or_replace_child(p_9, "group6", CubeListBuilder::create(), PartPose::offset(0f32,0f32,0f32));
    let p_11 = mesh.add_or_replace_child(p_10, "cube_r1", CubeListBuilder::create().tex_offs(0, 0).add_box([-0.5f32,1.3f32,-2.0f32], [2.0f32,0.0f32,4.0f32]), PartPose::offset_and_rotation(3.0f32,-3.0f32,0.0f32,0.0f32,0.0f32,-0.3491f32));
    mesh
}

pub(crate) const ANIMS_ZOMBIE001: &[AnimDef] = &[
    AnimDef { name: "WALK", length: 0.9167f32, looping: true, channels: &[
        AnimChan { bone: "Waist", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, -0.218166f32],
            [0.4583f32, 0.0f32, 0.0f32, 0.305433f32],
            [0.9167f32, 0.0f32, 0.0f32, -0.218166f32],
        ] },
        AnimChan { bone: "Right Arm", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.392699f32],
            [0.4583f32, 0.0f32, 0.0f32, -0.261799f32],
            [0.9167f32, 0.0f32, 0.0f32, 0.392699f32],
        ] },
        AnimChan { bone: "Left Arm", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.174533f32],
            [0.4583f32, 0.0f32, 0.0f32, -0.523599f32],
            [0.9167f32, 0.0f32, 0.0f32, 0.174533f32],
        ] },
        AnimChan { bone: "Right Leg", target: AnimTarget::ROT, keys: &[
            [0.0f32, -0.479966f32, 0.0f32, 0.0f32],
            [0.4583f32, 0.479966f32, 0.0f32, 0.0f32],
            [0.9167f32, -0.479966f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "Left Leg", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.392699f32, 0.0f32, 0.0f32],
            [0.4583f32, -0.174533f32, 0.0f32, 0.0f32],
            [0.9167f32, 0.392699f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "Zombie001", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, -0.0872665f32],
            [0.4583f32, 0.0f32, 0.0f32, 0.1309f32],
            [0.9167f32, 0.0f32, 0.0f32, -0.0872665f32],
        ] },
    ] },
    AnimDef { name: "ATTACK", length: 0.4583f32, looping: false, channels: &[
        AnimChan { bone: "Body", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.785398f32, 0.0f32, 0.0f32],
            [0.25f32, 0.73629f32, 0.303474f32, -0.318502f32],
            [0.4167f32, 0.773408f32, -0.15365f32, 0.155497f32],
        ] },
        AnimChan { bone: "Right Arm", target: AnimTarget::ROT, keys: &[
            [0.0f32, -0.829031f32, 0.0f32, 0.0f32],
            [0.25f32, -0.777802f32, 0.184816f32, 0.539427f32],
            [0.4167f32, -0.893987f32, -0.0816884f32, -0.0764507f32],
        ] },
        AnimChan { bone: "Left Arm", target: AnimTarget::ROT, keys: &[
            [0.0f32, -0.916298f32, 0.0f32, 0.0f32],
            [0.25f32, -0.838872f32, -0.313281f32, -0.48098f32],
            [0.4167f32, -0.915849f32, 0.0250193f32, 0.0357513f32],
        ] },
        AnimChan { bone: "Body2", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.741765f32, 0.0f32, 0.0f32],
            [0.25f32, 0.657952f32, -0.371481f32, 0.439114f32],
            [0.4167f32, 0.737489f32, 0.0882962f32, -0.0967611f32],
        ] },
    ] },
    AnimDef { name: "DEATH", length: 0.5f32, looping: false, channels: &[
        AnimChan { bone: "Body", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "Body", target: AnimTarget::POS, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.25f32, -7.0f32, -6.0f32, 0.0f32],
        ] },
        AnimChan { bone: "Right Arm", target: AnimTarget::ROT, keys: &[
            [0.0f32, -0.0872665f32, 0.0f32, 0.0f32],
            [0.25f32, -0.183572f32, -0.261508f32, 0.702504f32],
        ] },
        AnimChan { bone: "Left Arm", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.25f32, 0.0f32, 0.0f32, -1.09083f32],
        ] },
        AnimChan { bone: "Right Leg", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.25f32, 0.0f32, 0.0f32, 0.567232f32],
        ] },
        AnimChan { bone: "Right Leg", target: AnimTarget::POS, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.25f32, -5.0f32, -9.0f32, 0.0f32],
        ] },
        AnimChan { bone: "Left Leg", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.25f32, 0.0f32, 0.0f32, -1.22173f32],
        ] },
        AnimChan { bone: "Left Leg", target: AnimTarget::POS, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.25f32, 0.0f32, -10.0f32, 0.0f32],
        ] },
        AnimChan { bone: "Zombie001", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.25f32, -1.39626f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "Body2", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "Body2", target: AnimTarget::POS, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.25f32, 9.0f32, 0.0f32, 0.0f32],
        ] },
    ] },
    AnimDef { name: "STILL", length: 0.75f32, looping: true, channels: &[
        AnimChan { bone: "Waist", target: AnimTarget::ROT, keys: &[
            [0.0f32, -0.0436332f32, 0.0f32, 0.0f32],
            [0.25f32, -0.349066f32, 0.0f32, 0.0f32],
            [0.5f32, 0.0436332f32, 0.0f32, 0.0f32],
            [0.75f32, -0.0436332f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "Right Arm", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0436332f32, 0.0f32, 0.0f32],
            [0.25f32, 0.349066f32, 0.0f32, 0.0f32],
            [0.5f32, -0.349066f32, 0.0f32, 0.0f32],
            [0.75f32, 0.0436332f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "Left Arm", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.25f32, 0.392699f32, 0.0f32, 0.0f32],
            [0.5f32, -0.174533f32, 0.0f32, 0.0f32],
            [0.75f32, 0.0f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "Zombie001", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.25f32, -0.0436332f32, 0.0f32, 0.0f32],
            [0.5f32, 0.0872665f32, 0.0f32, 0.0f32],
            [0.75f32, 0.0f32, 0.0f32, 0.0f32],
        ] },
    ] },
];

pub(crate) const ANIMS_ZOMBIE002: &[AnimDef] = &[
    AnimDef { name: "WALK", length: 0.75f32, looping: true, channels: &[
        AnimChan { bone: "Head", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.916298f32, 0.0f32, 0.0f32],
            [0.25f32, 2.35619f32, 0.0f32, 0.0f32],
            [0.5f32, 3.92699f32, 0.0f32, 0.0f32],
            [0.75f32, 5.49779f32, 0.0f32, 0.0f32],
        ] },
    ] },
    AnimDef { name: "STILL", length: 0.75f32, looping: true, channels: &[
        AnimChan { bone: "Head", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.375f32, 0.0436332f32, 0.0f32, 0.0f32],
            [0.75f32, 0.0f32, 0.0f32, 0.0f32],
        ] },
    ] },
    AnimDef { name: "ATTACK", length: 0.7083f32, looping: false, channels: &[
        AnimChan { bone: "Head", target: AnimTarget::POS, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.1667f32, 0.0f32, 1.0f32, 0.0f32],
            [0.375f32, 0.0f32, -2.0f32, 0.0f32],
            [0.7083f32, 0.0f32, 10.0f32, 0.0f32],
        ] },
        AnimChan { bone: "Head", target: AnimTarget::SCALE, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.1667f32, 0.0f32, 0.3f32, 0.0f32],
            [0.375f32, 0.0f32, -0.4f32, 0.0f32],
            [0.7083f32, 0.2f32, 0.0f32, 0.0f32],
        ] },
    ] },
    AnimDef { name: "DEATH", length: 0.5f32, looping: false, channels: &[
        AnimChan { bone: "Head", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.25f32, 1.5708f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "Head", target: AnimTarget::POS, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.25f32, 0.0f32, -5.0f32, 0.0f32],
        ] },
    ] },
];

pub(crate) const ANIMS_ZOMBIE003: &[AnimDef] = &[
    AnimDef { name: "WALK", length: 1.3542f32, looping: true, channels: &[
        AnimChan { bone: "Body", target: AnimTarget::ROT, keys: &[
            [0.0f32, -0.261799f32, 0.0f32, 0.0f32],
            [0.625f32, 0.0436332f32, 0.0f32, 0.0f32],
            [1.25f32, -0.218166f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "Body", target: AnimTarget::POS, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 3.0f32],
        ] },
        AnimChan { bone: "Right Leg", target: AnimTarget::ROT, keys: &[
            [0.0f32, -0.479966f32, 0.0f32, 0.0f32],
            [0.625f32, 0.349066f32, 0.0f32, 0.0f32],
            [1.25f32, -0.436332f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "Left Leg", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.305433f32, 0.0f32, 0.0f32],
            [0.625f32, -0.479966f32, 0.0f32, 0.0f32],
            [1.25f32, 0.349066f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "bone6", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.625f32, 0.0f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "bone7", target: AnimTarget::ROT, keys: &[
            [0.0f32, -0.392699f32, 0.0f32, 0.0f32],
            [0.625f32, 0.0198968f32, 0.0f32, 0.0f32],
            [1.25f32, -0.436332f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "bone8", target: AnimTarget::ROT, keys: &[
            [0.0f32, -0.479966f32, 0.0f32, 0.0f32],
            [0.625f32, 0.305433f32, 0.0f32, 0.0f32],
            [1.25f32, -0.479966f32, 0.0f32, 0.0f32],
        ] },
    ] },
    AnimDef { name: "STILL", length: 0.5f32, looping: true, channels: &[
        AnimChan { bone: "Body", target: AnimTarget::POS, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 3.0f32],
        ] },
        AnimChan { bone: "bone", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.174533f32, 0.0f32],
            [0.5f32, 0.0f32, -0.741765f32, 0.0f32],
        ] },
        AnimChan { bone: "bone2", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, -0.741765f32, 0.0f32],
            [0.5f32, 0.0f32, -5.49779f32, 0.0f32],
        ] },
        AnimChan { bone: "bone3", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.610865f32, 0.0f32],
            [0.5f32, 0.0f32, -0.436332f32, 0.0f32],
        ] },
        AnimChan { bone: "bone4", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, -0.479966f32, 0.0f32],
            [0.5f32, 0.0f32, 1.1781f32, 0.0f32],
        ] },
        AnimChan { bone: "bone5", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, -1.22173f32, 0.0f32],
            [0.5f32, 0.0f32, 0.436332f32, 0.0f32],
        ] },
    ] },
    AnimDef { name: "ATTACK", length: 0.3378f32, looping: false, channels: &[
        AnimChan { bone: "Body", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.3378f32, 0.654498f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "Body", target: AnimTarget::POS, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 3.0f32],
        ] },
        AnimChan { bone: "bone6", target: AnimTarget::ROT, keys: &[
            [0.0f32, -0.541387f32, -0.0741259f32, -0.135343f32],
            [0.3378f32, 0.287644f32, -0.0741259f32, -0.135343f32],
        ] },
        AnimChan { bone: "bone7", target: AnimTarget::ROT, keys: &[
            [0.0f32, -0.610865f32, 0.0f32, 0.0f32],
            [0.3378f32, 0.349066f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "bone8", target: AnimTarget::ROT, keys: &[
            [0.0f32, -0.916298f32, 0.0f32, 0.0f32],
            [0.3378f32, 0.261799f32, 0.0f32, 0.0f32],
        ] },
    ] },
];

pub(crate) const ANIMS_ZOMBIE004: &[AnimDef] = &[
    AnimDef { name: "WALK", length: 1.3542f32, looping: true, channels: &[
        AnimChan { bone: "Body", target: AnimTarget::ROT, keys: &[
            [0.0f32, -0.261799f32, 0.0f32, 0.0f32],
            [0.625f32, 0.0436332f32, 0.0f32, 0.0f32],
            [1.25f32, -0.218166f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "Body", target: AnimTarget::POS, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 3.0f32],
        ] },
        AnimChan { bone: "Right Leg", target: AnimTarget::ROT, keys: &[
            [0.0f32, -0.479966f32, 0.0f32, 0.0f32],
            [0.625f32, 0.349066f32, 0.0f32, 0.0f32],
            [1.25f32, -0.436332f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "Left Leg", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.305433f32, 0.0f32, 0.0f32],
            [0.625f32, -0.479966f32, 0.0f32, 0.0f32],
            [1.25f32, 0.349066f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "bone6", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.625f32, 0.0f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "bone7", target: AnimTarget::ROT, keys: &[
            [0.0f32, -0.392699f32, 0.0f32, 0.0f32],
            [0.625f32, 0.0198968f32, 0.0f32, 0.0f32],
            [1.25f32, -0.436332f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "bone8", target: AnimTarget::ROT, keys: &[
            [0.0f32, -0.479966f32, 0.0f32, 0.0f32],
            [0.625f32, 0.305433f32, 0.0f32, 0.0f32],
            [1.25f32, -0.479966f32, 0.0f32, 0.0f32],
        ] },
    ] },
    AnimDef { name: "STILL", length: 0.5f32, looping: true, channels: &[
        AnimChan { bone: "Body", target: AnimTarget::POS, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 3.0f32],
        ] },
        AnimChan { bone: "bone", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.174533f32, 0.0f32],
            [0.5f32, 0.0f32, -0.741765f32, 0.0f32],
        ] },
        AnimChan { bone: "bone2", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, -0.741765f32, 0.0f32],
            [0.5f32, 0.0f32, -5.49779f32, 0.0f32],
        ] },
        AnimChan { bone: "bone3", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.610865f32, 0.0f32],
            [0.5f32, 0.0f32, -0.436332f32, 0.0f32],
        ] },
        AnimChan { bone: "bone4", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, -0.479966f32, 0.0f32],
            [0.5f32, 0.0f32, 1.1781f32, 0.0f32],
        ] },
        AnimChan { bone: "bone5", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, -1.22173f32, 0.0f32],
            [0.5f32, 0.0f32, 0.436332f32, 0.0f32],
        ] },
    ] },
    AnimDef { name: "ATTACK", length: 0.3378f32, looping: false, channels: &[
        AnimChan { bone: "Body", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.3378f32, 0.654498f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "Body", target: AnimTarget::POS, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 3.0f32],
        ] },
        AnimChan { bone: "bone6", target: AnimTarget::ROT, keys: &[
            [0.0f32, -0.541387f32, -0.0741259f32, -0.135343f32],
            [0.3378f32, 0.287644f32, -0.0741259f32, -0.135343f32],
        ] },
        AnimChan { bone: "bone7", target: AnimTarget::ROT, keys: &[
            [0.0f32, -0.610865f32, 0.0f32, 0.0f32],
            [0.3378f32, 0.349066f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "bone8", target: AnimTarget::ROT, keys: &[
            [0.0f32, -0.916298f32, 0.0f32, 0.0f32],
            [0.3378f32, 0.261799f32, 0.0f32, 0.0f32],
        ] },
    ] },
];

pub(crate) const ANIMS_WORMS: &[AnimDef] = &[
    AnimDef { name: "CRAWL_UP", length: 0.5f32, looping: false, channels: &[
        AnimChan { bone: "Zombie", target: AnimTarget::POS, keys: &[
            [0.0f32, 0.0f32, 6.0f32, 0.0f32],
            [0.5f32, 0.0f32, 0.0f32, 0.0f32],
        ] },
    ] },
    AnimDef { name: "STILL", length: 0.0f32, looping: false, channels: &[
        AnimChan { bone: "Head", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 1.0472f32],
        ] },
        AnimChan { bone: "Head", target: AnimTarget::POS, keys: &[
            [0.0f32, 0.0f32, -1.0f32, 0.0f32],
        ] },
    ] },
    AnimDef { name: "ATTACK", length: 0.5f32, looping: false, channels: &[
        AnimChan { bone: "Head", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.523599f32],
        ] },
        AnimChan { bone: "Head", target: AnimTarget::POS, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.25f32, -4.0f32, 4.0f32, 0.0f32],
            [0.5f32, -9.0f32, 4.0f32, 0.0f32],
        ] },
        AnimChan { bone: "group", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, -0.479966f32],
            [0.25f32, 0.0f32, 0.0f32, -1.8326f32],
            [0.5f32, 0.0f32, 0.0f32, 0.0f32],
        ] },
        AnimChan { bone: "group2", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, -0.0436332f32, 0.0f32],
            [0.25f32, -0.0265726f32, -0.0346116f32, 0.654957f32],
            [0.5f32, 0.0112993f32, -0.0421462f32, -0.26204f32],
        ] },
        AnimChan { bone: "group3", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.25f32, 0.0f32, 0.0f32, 0.436332f32],
            [0.5f32, 0.0f32, 0.0f32, -0.567232f32],
        ] },
        AnimChan { bone: "group3", target: AnimTarget::POS, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.25f32, 0.0f32, 1.0f32, 0.0f32],
            [0.5f32, 1.0f32, -1.0f32, 0.0f32],
        ] },
        AnimChan { bone: "group4", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.25f32, 0.0f32, 0.0f32, 0.174533f32],
            [0.5f32, 0.0f32, 0.0f32, -0.0436332f32],
        ] },
        AnimChan { bone: "group5", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.25f32, 0.0f32, 0.0f32, 0.0872665f32],
            [0.5f32, 0.0f32, 0.0f32, -0.0872665f32],
        ] },
        AnimChan { bone: "group6", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, 0.0f32],
            [0.25f32, 0.0f32, 0.0f32, 0.0872665f32],
            [0.5f32, 0.0f32, 0.0f32, 0.0f32],
        ] },
    ] },
    AnimDef { name: "WALK", length: 0.5f32, looping: true, channels: &[
        AnimChan { bone: "Head", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.0f32, -1.09083f32],
        ] },
        AnimChan { bone: "Head", target: AnimTarget::POS, keys: &[
            [0.0f32, 0.0f32, 1.0f32, 0.0f32],
        ] },
        AnimChan { bone: "group", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, -0.349066f32, 0.0f32],
            [0.2917f32, 0.0f32, 0.261799f32, 0.0f32],
            [0.5f32, 0.0f32, -0.305433f32, 0.0f32],
        ] },
        AnimChan { bone: "group2", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, -0.349066f32, 0.0f32],
            [0.2917f32, 0.0f32, 0.349066f32, 0.0f32],
            [0.5f32, 0.0f32, -0.305433f32, 0.0f32],
        ] },
        AnimChan { bone: "group3", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, -0.1309f32, 0.0f32],
            [0.2917f32, 0.0f32, 0.0872665f32, 0.0f32],
            [0.5f32, 0.0f32, -0.0436332f32, 0.0f32],
        ] },
        AnimChan { bone: "group4", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.218166f32, 0.0f32],
            [0.2917f32, -0.0750998f32, -0.0316079f32, -0.0314386f32],
            [0.5f32, -0.0770877f32, 0.229444f32, -0.0513807f32],
        ] },
        AnimChan { bone: "group5", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0f32, 0.261799f32, 0.0f32],
            [0.2917f32, 0.0f32, -0.0436332f32, 0.0f32],
            [0.5f32, 0.0f32, 0.0872665f32, 0.0f32],
        ] },
        AnimChan { bone: "group6", target: AnimTarget::ROT, keys: &[
            [0.0f32, 0.0185424f32, 0.0829956f32, -0.0188338f32],
            [0.2917f32, 0.0186488f32, -0.135134f32, -0.0228848f32],
            [0.5f32, 0.0186279f32, 0.126622f32, -0.0180188f32],
        ] },
    ] },
];
