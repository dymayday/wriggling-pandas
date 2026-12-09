use bevy::asset::uuid_handle;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MATERIAL_BIND_GROUP_INDEX, MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

const _: () = assert!(MATERIAL_BIND_GROUP_INDEX == 3);

const NEBULA_SKY_SHADER: Handle<Shader> = uuid_handle!("8c3f1d90-4a7e-4b2c-9f05-6d1e2a3b4c5d");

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
            deep_color: LinearRgba::rgb(0.0022, 0.0024, 0.012),
            nebula_violet: LinearRgba::rgb(0.038, 0.014, 0.14),
            nebula_cyan: LinearRgba::rgb(0.015, 0.26, 0.38),
            nebula_magenta: LinearRgba::rgb(0.15, 0.016, 0.14),
            params: Vec4::new(1.15, 1.85, 1.1, 0.0),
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
        }
        app.add_plugins(MaterialPlugin::<NebulaSkyMaterial>::default());
    } else {
        app.init_resource::<Assets<NebulaSkyMaterial>>();
    }
}
