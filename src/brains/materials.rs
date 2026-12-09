use bevy::asset::uuid_handle;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MATERIAL_BIND_GROUP_INDEX, MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, CompareFunction, Face, RenderPipelineDescriptor, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

const _: () = assert!(MATERIAL_BIND_GROUP_INDEX == 3);

const NEBULA_SKY_SHADER: Handle<Shader> = uuid_handle!("8c3f1d90-4a7e-4b2c-9f05-6d1e2a3b4c5d");
const CRYSTAL_SHADER: Handle<Shader> = uuid_handle!("4a91e30c-7b52-4d18-a6e4-91c2b3d4e5f6");
const PORTAL_VORTEX_SHADER: Handle<Shader> = uuid_handle!("7e24b8f1-1c93-4e0a-8d72-53a4c6e8f012");
const BOUNDARY_FIELD_SHADER: Handle<Shader> = uuid_handle!("2d68a5c3-9f14-4b7e-b209-84e1d3c5a7b9");
const GLASS_DOME_SHADER: Handle<Shader> = uuid_handle!("9b4e2f71-6d38-4a9c-8e15-3c7f1a2d8b4e");
const THRUSTER_PLUME_SHADER: Handle<Shader> = uuid_handle!("5d8a2c14-3e71-4b9f-9a26-7f4e1c8d3b52");
const BRASS_SHADER: Handle<Shader> = uuid_handle!("6f3b9e21-8c42-4a7d-b513-9e2a6f8c1d40");
const NEURAL_ORB_SHADER: Handle<Shader> = uuid_handle!("3c7a1f48-9e25-4d6b-8a14-5f9e2b7c4a83");
const SMOKE_PUFF_SHADER: Handle<Shader> = uuid_handle!("a41d8c62-5b37-4e91-9f08-2c6b4e8d1a75");
const PLASMA_BEAM_SHADER: Handle<Shader> = uuid_handle!("c7f2a841-9d03-4e6b-8a52-1f9c4e7b3a60");
const TRAIL_RIBBON_SHADER: Handle<Shader> = uuid_handle!("e2a94c17-6b83-4f52-9d04-7a1c3e5f8b26");

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct NebulaSkyMaterial {
    #[uniform(0)]
    pub deep_color: LinearRgba,
    #[uniform(0)]
    pub nebula_violet: LinearRgba,
    #[uniform(0)]
    pub nebula_cyan: LinearRgba,
    #[uniform(0)]
    pub nebula_magenta: LinearRgba,
    #[uniform(0)]
    pub params: Vec4,
}

impl Default for NebulaSkyMaterial {
    fn default() -> Self {
        Self {
            deep_color: LinearRgba::rgb(0.0009, 0.0011, 0.0062),
            nebula_violet: LinearRgba::rgb(0.056, 0.014, 0.195),
            nebula_cyan: LinearRgba::rgb(0.014, 0.28, 0.42),
            nebula_magenta: LinearRgba::rgb(0.195, 0.016, 0.178),
            params: Vec4::new(1.22, 2.28, 0.52, 0.0),
        }
    }
}

impl Material for NebulaSkyMaterial {
    fn fragment_shader() -> ShaderRef {
        NEBULA_SKY_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Opaque
    }

    fn enable_shadows() -> bool {
        false
    }

    fn enable_prepass() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        if let Some(depth_stencil) = descriptor.depth_stencil.as_mut() {
            depth_stencil.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct CrystalMaterial {
    #[uniform(0)]
    pub base_color: LinearRgba,
    #[uniform(0)]
    pub tip_color: LinearRgba,
    #[uniform(0)]
    pub rim_color: LinearRgba,
    #[uniform(0)]
    pub params: Vec4,
}

impl Default for CrystalMaterial {
    fn default() -> Self {
        Self {
            base_color: LinearRgba::rgb(0.008, 0.004, 0.042),
            tip_color: LinearRgba::rgb(0.46, 0.14, 0.92),
            rim_color: LinearRgba::rgb(0.28, 0.88, 1.18),
            params: Vec4::new(2.5, 0.88, 0.72, 0.0),
        }
    }
}

impl Material for CrystalMaterial {
    fn fragment_shader() -> ShaderRef {
        CRYSTAL_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Opaque
    }

    fn enable_shadows() -> bool {
        false
    }

    fn enable_prepass() -> bool {
        false
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct PortalVortexMaterial {
    #[uniform(0)]
    pub core_color: LinearRgba,
    #[uniform(0)]
    pub outer_color: LinearRgba,
    #[uniform(0)]
    pub accent_color: LinearRgba,
    #[uniform(0)]
    pub params: Vec4,
}

impl Default for PortalVortexMaterial {
    fn default() -> Self {
        Self {
            core_color: LinearRgba::rgb(0.22, 1.35, 1.55),
            outer_color: LinearRgba::rgb(0.02, 0.22, 0.54),
            accent_color: LinearRgba::rgb(0.20, 0.12, 0.62),
            params: Vec4::new(0.0, 3.0, 2.25, 0.92),
        }
    }
}

impl Material for PortalVortexMaterial {
    fn fragment_shader() -> ShaderRef {
        PORTAL_VORTEX_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }

    fn enable_shadows() -> bool {
        false
    }

    fn enable_prepass() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        if let Some(depth_stencil) = descriptor.depth_stencil.as_mut() {
            depth_stencil.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct BoundaryFieldMaterial {
    #[uniform(0)]
    pub cool_color: LinearRgba,
    #[uniform(0)]
    pub hot_color: LinearRgba,
    #[uniform(0)]
    pub params: Vec4,
}

impl Default for BoundaryFieldMaterial {
    fn default() -> Self {
        Self {
            cool_color: LinearRgba::rgb(0.10, 0.88, 1.15),
            hot_color: LinearRgba::rgb(1.05, 0.18, 0.96),
            params: Vec4::new(0.0, 0.0, 22.0, 0.34),
        }
    }
}

impl Material for BoundaryFieldMaterial {
    fn fragment_shader() -> ShaderRef {
        BOUNDARY_FIELD_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }

    fn enable_shadows() -> bool {
        false
    }

    fn enable_prepass() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = Some(Face::Back);
        if let Some(depth_stencil) = descriptor.depth_stencil.as_mut() {
            depth_stencil.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct GlassDomeMaterial {
    #[uniform(0)]
    pub tint_color: LinearRgba,
    #[uniform(0)]
    pub rim_color: LinearRgba,
    #[uniform(0)]
    pub edge_color: LinearRgba,
    #[uniform(0)]
    pub params: Vec4,
}

impl Default for GlassDomeMaterial {
    fn default() -> Self {
        Self {
            tint_color: LinearRgba::rgb(0.02, 0.24, 0.92),
            rim_color: LinearRgba::rgb(0.10, 1.55, 2.75),
            edge_color: LinearRgba::rgb(0.14, 1.75, 2.95),
            params: Vec4::new(2.9, 0.020, 0.001, 1.38),
        }
    }
}

impl Material for GlassDomeMaterial {
    fn fragment_shader() -> ShaderRef {
        GLASS_DOME_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }

    fn enable_shadows() -> bool {
        false
    }

    fn enable_prepass() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = Some(Face::Back);
        if let Some(depth_stencil) = descriptor.depth_stencil.as_mut() {
            depth_stencil.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct ThrusterPlumeMaterial {
    #[uniform(0)]
    pub core_color: LinearRgba,
    #[uniform(0)]
    pub mid_color: LinearRgba,
    #[uniform(0)]
    pub tail_color: LinearRgba,
    #[uniform(0)]
    pub params: Vec4,
    #[uniform(0)]
    pub flow: Vec4,
}

impl Default for ThrusterPlumeMaterial {
    fn default() -> Self {
        Self {
            core_color: LinearRgba::rgb(0.45, 2.2, 3.6),
            mid_color: LinearRgba::rgb(0.08, 1.35, 3.1),
            tail_color: LinearRgba::rgb(0.02, 0.32, 1.45),
            params: Vec4::new(1.15, 2.6, 0.24, 0.72),
            flow: Vec4::new(0.0, 0.72, 0.0, 0.0),
        }
    }
}

impl Material for ThrusterPlumeMaterial {
    fn fragment_shader() -> ShaderRef {
        THRUSTER_PLUME_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }

    fn enable_shadows() -> bool {
        false
    }

    fn enable_prepass() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = Some(Face::Back);
        if let Some(depth_stencil) = descriptor.depth_stencil.as_mut() {
            depth_stencil.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct MetallicBrassMaterial {
    #[uniform(0)]
    pub base_metal: LinearRgba,
    #[uniform(0)]
    pub highlight_metal: LinearRgba,
    #[uniform(0)]
    pub rim_tint: LinearRgba,
    #[uniform(0)]
    pub params: Vec4,
}

impl Default for MetallicBrassMaterial {
    fn default() -> Self {
        Self {
            base_metal: LinearRgba::rgb(0.56, 0.34, 0.055),
            highlight_metal: LinearRgba::rgb(1.38, 1.04, 0.36),
            rim_tint: LinearRgba::rgb(1.42, 1.12, 0.48),
            params: Vec4::new(0.18, 1.25, 1.18, 0.54),
        }
    }
}

impl Material for MetallicBrassMaterial {
    fn fragment_shader() -> ShaderRef {
        BRASS_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Opaque
    }

    fn enable_shadows() -> bool {
        false
    }

    fn enable_prepass() -> bool {
        false
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct NeuralOrbMaterial {
    #[uniform(0)]
    pub core_color: LinearRgba,
    #[uniform(0)]
    pub rim_color: LinearRgba,
    #[uniform(0)]
    pub params: Vec4,
}

impl Default for NeuralOrbMaterial {
    fn default() -> Self {
        Self {
            core_color: LinearRgba::rgb(0.12, 5.2, 8.8),
            rim_color: LinearRgba::rgb(0.0, 2.8, 7.2),
            params: Vec4::new(0.95, 1.85, 2.0, 0.0),
        }
    }
}

impl Material for NeuralOrbMaterial {
    fn fragment_shader() -> ShaderRef {
        NEURAL_ORB_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Opaque
    }

    fn enable_shadows() -> bool {
        false
    }

    fn enable_prepass() -> bool {
        false
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct SmokePuffMaterial {
    #[uniform(0)]
    pub smoke_color: LinearRgba,
    #[uniform(0)]
    pub ember_tint: LinearRgba,
    #[uniform(0)]
    pub params: Vec4,
}

impl Default for SmokePuffMaterial {
    fn default() -> Self {
        Self {
            smoke_color: LinearRgba::rgb(0.014, 0.010, 0.028),
            ember_tint: LinearRgba::rgb(0.10, 0.04, 0.22),
            params: Vec4::new(0.82, 0.22, 2.1, 0.02),
        }
    }
}

impl Material for SmokePuffMaterial {
    fn fragment_shader() -> ShaderRef {
        SMOKE_PUFF_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn enable_shadows() -> bool {
        false
    }

    fn enable_prepass() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(depth_stencil) = descriptor.depth_stencil.as_mut() {
            depth_stencil.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct PlasmaBeamMaterial {
    #[uniform(0)]
    pub core_color: LinearRgba,
    #[uniform(0)]
    pub sheath_color: LinearRgba,
    #[uniform(0)]
    pub params: Vec4,
}

impl Default for PlasmaBeamMaterial {
    fn default() -> Self {
        Self {
            core_color: LinearRgba::rgb(16.0, 10.5, 15.5),
            sheath_color: LinearRgba::rgb(9.5, 0.8, 8.8),
            params: Vec4::new(1.0, 2.8, 1.35, 0.0),
        }
    }
}

impl Material for PlasmaBeamMaterial {
    fn fragment_shader() -> ShaderRef {
        PLASMA_BEAM_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }

    fn enable_shadows() -> bool {
        false
    }

    fn enable_prepass() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = Some(Face::Back);
        if let Some(depth_stencil) = descriptor.depth_stencil.as_mut() {
            depth_stencil.depth_write_enabled = Some(false);
            depth_stencil.depth_compare = Some(CompareFunction::Always);
        }
        Ok(())
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct TrailRibbonMaterial {
    #[uniform(0)]
    pub head_color: LinearRgba,
    #[uniform(0)]
    pub tail_color: LinearRgba,
    #[uniform(0)]
    pub params: Vec4,
}

impl Default for TrailRibbonMaterial {
    fn default() -> Self {
        Self {
            head_color: LinearRgba::rgb(0.55, 3.60, 6.40),
            tail_color: LinearRgba::rgb(0.08, 1.15, 3.40),
            params: Vec4::new(1.12, 5.0, 1.7, 0.045),
        }
    }
}

impl Material for TrailRibbonMaterial {
    fn fragment_shader() -> ShaderRef {
        TRAIL_RIBBON_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }

    fn enable_shadows() -> bool {
        false
    }

    fn enable_prepass() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        if let Some(depth_stencil) = descriptor.depth_stencil.as_mut() {
            depth_stencil.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}

pub fn register_materials(app: &mut App) {
    if app.is_plugin_added::<AssetPlugin>() {
        if let Some(mut shaders) = app.world_mut().get_resource_mut::<Assets<Shader>>() {
            let _ = shaders.insert(
                NEBULA_SKY_SHADER.id(),
                Shader::from_wgsl(
                    include_str!("shaders/nebula_sky.wgsl"),
                    "wriggling_pandas/brains/shaders/nebula_sky.wgsl",
                ),
            );
            let _ = shaders.insert(
                CRYSTAL_SHADER.id(),
                Shader::from_wgsl(
                    include_str!("shaders/crystal.wgsl"),
                    "wriggling_pandas/brains/shaders/crystal.wgsl",
                ),
            );
            let _ = shaders.insert(
                PORTAL_VORTEX_SHADER.id(),
                Shader::from_wgsl(
                    include_str!("shaders/portal_vortex.wgsl"),
                    "wriggling_pandas/brains/shaders/portal_vortex.wgsl",
                ),
            );
            let _ = shaders.insert(
                BOUNDARY_FIELD_SHADER.id(),
                Shader::from_wgsl(
                    include_str!("shaders/boundary_field.wgsl"),
                    "wriggling_pandas/brains/shaders/boundary_field.wgsl",
                ),
            );
            let _ = shaders.insert(
                GLASS_DOME_SHADER.id(),
                Shader::from_wgsl(
                    include_str!("shaders/glass_dome.wgsl"),
                    "wriggling_pandas/brains/shaders/glass_dome.wgsl",
                ),
            );
            let _ = shaders.insert(
                THRUSTER_PLUME_SHADER.id(),
                Shader::from_wgsl(
                    include_str!("shaders/thruster_plume.wgsl"),
                    "wriggling_pandas/brains/shaders/thruster_plume.wgsl",
                ),
            );
            let _ = shaders.insert(
                BRASS_SHADER.id(),
                Shader::from_wgsl(
                    include_str!("shaders/brass.wgsl"),
                    "wriggling_pandas/brains/shaders/brass.wgsl",
                ),
            );
            let _ = shaders.insert(
                NEURAL_ORB_SHADER.id(),
                Shader::from_wgsl(
                    include_str!("shaders/neural_orb.wgsl"),
                    "wriggling_pandas/brains/shaders/neural_orb.wgsl",
                ),
            );
            let _ = shaders.insert(
                SMOKE_PUFF_SHADER.id(),
                Shader::from_wgsl(
                    include_str!("shaders/smoke_puff.wgsl"),
                    "wriggling_pandas/brains/shaders/smoke_puff.wgsl",
                ),
            );
            let _ = shaders.insert(
                PLASMA_BEAM_SHADER.id(),
                Shader::from_wgsl(
                    include_str!("shaders/plasma_beam.wgsl"),
                    "wriggling_pandas/brains/shaders/plasma_beam.wgsl",
                ),
            );
            let _ = shaders.insert(
                TRAIL_RIBBON_SHADER.id(),
                Shader::from_wgsl(
                    include_str!("shaders/trail_ribbon.wgsl"),
                    "wriggling_pandas/brains/shaders/trail_ribbon.wgsl",
                ),
            );
        }
        app.add_plugins((
            MaterialPlugin::<NebulaSkyMaterial>::default(),
            MaterialPlugin::<CrystalMaterial>::default(),
            MaterialPlugin::<PortalVortexMaterial>::default(),
            MaterialPlugin::<BoundaryFieldMaterial>::default(),
            MaterialPlugin::<GlassDomeMaterial>::default(),
            MaterialPlugin::<ThrusterPlumeMaterial>::default(),
            MaterialPlugin::<MetallicBrassMaterial>::default(),
            MaterialPlugin::<NeuralOrbMaterial>::default(),
            MaterialPlugin::<SmokePuffMaterial>::default(),
            MaterialPlugin::<PlasmaBeamMaterial>::default(),
            MaterialPlugin::<TrailRibbonMaterial>::default(),
        ));
    } else {
        app.init_resource::<Assets<NebulaSkyMaterial>>()
            .init_resource::<Assets<CrystalMaterial>>()
            .init_resource::<Assets<PortalVortexMaterial>>()
            .init_resource::<Assets<BoundaryFieldMaterial>>()
            .init_resource::<Assets<GlassDomeMaterial>>()
            .init_resource::<Assets<ThrusterPlumeMaterial>>()
            .init_resource::<Assets<MetallicBrassMaterial>>()
            .init_resource::<Assets<NeuralOrbMaterial>>()
            .init_resource::<Assets<SmokePuffMaterial>>()
            .init_resource::<Assets<PlasmaBeamMaterial>>()
            .init_resource::<Assets<TrailRibbonMaterial>>();
    }
}
