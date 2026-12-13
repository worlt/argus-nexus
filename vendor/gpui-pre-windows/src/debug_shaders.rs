//! Debug builds compile from disk. Share bytecode across windows on the UI
//! thread without keeping a renderer, device or window alive.
use super::shader_resources::{ShaderModule, ShaderTarget, build_shader_blob};
use std::{cell::RefCell, path::Path, time::SystemTime};
use windows::Win32::Graphics::Direct3D::ID3DBlob;

#[derive(Default)]
struct Cache {
    sources: Option<[(SystemTime, u64); 3]>,
    entries: Vec<(ShaderModule, ShaderTarget, ID3DBlob)>,
}

fn sources() -> std::io::Result<[(SystemTime, u64); 3]> {
    let stamp = |name: &str| -> std::io::Result<_> {
        let file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join(name)
            .metadata()?;
        Ok((file.modified()?, file.len()))
    };
    Ok([
        stamp("shaders.hlsl")?,
        stamp("alpha_correction.hlsl")?,
        stamp("argus_sprites.hlsl")?,
    ])
}

pub(super) fn compiled(module: ShaderModule, target: ShaderTarget) -> anyhow::Result<ID3DBlob> {
    thread_local! { static CACHE: RefCell<Cache> = RefCell::default(); }
    CACHE.with_borrow_mut(|cache| {
        let Ok(current) = sources() else {
            cache.entries.clear();
            return build_shader_blob(module, target);
        };
        if cache.sources != Some(current) {
            cache.entries.clear();
            cache.sources = Some(current);
        }
        if let Some((_, _, blob)) = cache
            .entries
            .iter()
            .find(|(m, t, _)| *m == module && *t == target)
        {
            return Ok(blob.clone());
        }
        let blob = build_shader_blob(module, target)?;
        cache.entries.push((module, target, blob.clone()));
        Ok(blob)
    })
}
