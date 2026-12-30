//! Original six-part humanoid mesh and procedural infected gait.
//! All five infected share this small mesh; clothes and faces are unique textures.
use mod_api::{CubeListBuilder, LayerDefinition, MeshDefinition, ModelPart, PartPose};
use std::sync::LazyLock;

pub(crate) const PARTS: [&str; 6] = ["head", "torso", "right_arm", "left_arm", "right_leg", "left_leg"];

static HUMANOID: LazyLock<ModelPart> = LazyLock::new(|| {
    let mut mesh = MeshDefinition::new();
    let root = mesh.root();
    // Model Y=24 is ground level. The face looks towards -Z.
    let specs = [
        ("head", (0,0), [-4.,-8.,-4.], [8.,8.,8.], [0.,0.,0.]),
        ("torso", (16,16), [-4.,0.,-2.], [8.,12.,4.], [0.,0.,0.]),
        ("right_arm", (40,16), [-2.,-2.,-2.], [4.,12.,4.], [-6.,2.,0.]),
        ("left_arm", (32,48), [-2.,-2.,-2.], [4.,12.,4.], [6.,2.,0.]),
        ("right_leg", (0,16), [-2.,0.,-2.], [4.,12.,4.], [-2.,12.,0.]),
        ("left_leg", (16,48), [-2.,0.,-2.], [4.,12.,4.], [2.,12.,0.]),
    ];
    for (name, (u,v), origin, size, pivot) in specs {
        mesh.add_or_replace_child(root, name, CubeListBuilder::create().tex_offs(u,v)
            .add_box(origin,size), PartPose::offset(pivot[0],pivot[1],pivot[2]));
    }
    LayerDefinition::create(mesh,64,64).bake_root()
});

pub(crate) fn root() -> ModelPart { HUMANOID.clone() }

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Gait {
    pub age: f32,
    pub stride: f32,
    pub speed: f32,
    pub head_yaw: f32,
    pub head_pitch: f32,
    pub strike: Option<f32>, // normalized 0..1
    pub dead: bool,
    pub runner: bool,
}

pub(crate) fn pose(model: &mut ModelPart, gait: Gait) {
    let speed = gait.speed.clamp(0.,1.);
    let swing = (gait.stride*0.66).cos() * speed * if gait.runner {1.1} else {0.75};
    let breath = (gait.age*0.12).sin()*0.035;
    let reach = gait.strike.map(|t| (std::f32::consts::PI*t.clamp(0.,1.)).sin()).unwrap_or(0.);
    let arm = -0.95 - (if gait.runner {0.30*speed} else {0.12*speed}) - 0.42*reach;
    let (leg, arm, head_yaw, head_pitch, breath) = if gait.dead {
        (0., -0.45, 0., 0., 0.)
    } else { (swing, arm, gait.head_yaw.clamp(-65.,65.).to_radians(),
        gait.head_pitch.clamp(-40.,40.).to_radians(), breath) };
    let poses = [
        ("head", head_pitch, head_yaw, breath),
        ("torso", if gait.runner && !gait.dead { 0.08*speed } else {0.}, 0.,0.),
        ("right_arm", arm + leg*0.12 + breath, -0.08,0.04),
        ("left_arm", arm - leg*0.12 - breath,0.08,-0.04),
        ("right_leg", leg,0.,0.),
        ("left_leg", -leg,0.,0.),
    ];
    for (name,x,y,z) in poses {
        if let Some(part) = model.get_child_mut(name) { part.set_rotation(x,y,z); }
    }
}
