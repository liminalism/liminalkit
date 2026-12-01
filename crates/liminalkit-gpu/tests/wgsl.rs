//! The shaders, validated by naga: the WGSL front end and validator wgpu 30
//! compiles them with, run without a GPU.

use liminalkit_effects::glyph::{GlyphQuad, TextRun};
use liminalkit_effects::gpu as effects;
use liminalkit_effects::instance::Instance;
use liminalkit_gpu::renderer::PRESENT_WGSL;

fn validate(name: &str, source: &str) -> naga::Module {
    let module = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|error| panic!("{name}:\n{}", error.emit_to_string(source)));
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::default(),
    )
    .validate(&module)
    .unwrap_or_else(|error| panic!("{name}:\n{}", error.emit_to_string(source)));
    module
}

fn entry_points(module: &naga::Module) -> Vec<&str> {
    module
        .entry_points
        .iter()
        .map(|entry| entry.name.as_str())
        .collect()
}

#[test]
fn the_effects_module_is_valid_wgsl_with_every_stage() {
    let source = effects::effects_wgsl();
    let module = validate("effects.wgsl", &source);
    let entries = entry_points(&module);
    for entry in [
        effects::VERTEX_INSTANCE,
        effects::FRAGMENT_INSTANCE,
        effects::FRAGMENT_BACKDROP,
        effects::VERTEX_FULL,
        effects::FRAGMENT_BLUR_SHRINK,
        effects::FRAGMENT_BLUR_BOX,
    ] {
        assert!(entries.contains(&entry), "{entry} in {entries:?}");
    }
}

#[test]
fn the_shader_reads_the_instance_block_at_the_size_rust_packs_it() {
    let source = effects::effects_wgsl();
    let module = validate("effects.wgsl", &source);
    let (_, instance) = module
        .types
        .iter()
        .find(|(_, ty)| ty.name.as_deref() == Some("Instance"))
        .expect("an Instance struct");
    let naga::TypeInner::Struct { members, span } = &instance.inner else {
        panic!("Instance is a struct");
    };
    assert_eq!(*span as usize, Instance::SIZE);
    for (index, member) in members.iter().enumerate() {
        assert_eq!(member.offset as usize, index * 16, "{:?}", member.name);
    }
}

#[test]
fn the_present_module_is_valid_wgsl_with_every_stage() {
    let module = validate("present.wgsl", PRESENT_WGSL);
    let entries = entry_points(&module);
    for entry in [
        "vs_full",
        "fs_copy",
        "fs_opaque",
        "fs_straight",
        "vs_tile",
        "fs_tile",
    ] {
        assert!(entries.contains(&entry), "{entry} in {entries:?}");
    }
}

#[test]
fn the_text_module_is_valid_wgsl_and_its_blocks_are_the_size_rust_packs() {
    let source = effects::text_wgsl();
    let module = validate("text.wgsl", &source);
    let entries = entry_points(&module);
    for entry in [effects::VERTEX_GLYPH, effects::FRAGMENT_GLYPH] {
        assert!(entries.contains(&entry), "{entry} in {entries:?}");
    }
    for (name, size) in [("GlyphQuad", GlyphQuad::SIZE), ("TextRun", TextRun::SIZE)] {
        let (_, block) = module
            .types
            .iter()
            .find(|(_, ty)| ty.name.as_deref() == Some(name))
            .unwrap_or_else(|| panic!("a {name} struct"));
        let naga::TypeInner::Struct { members, span } = &block.inner else {
            panic!("{name} is a struct");
        };
        assert_eq!(*span as usize, size, "{name}");
        for (index, member) in members.iter().enumerate() {
            assert_eq!(member.offset as usize, index * 16, "{:?}", member.name);
        }
    }
}
