use std::collections::HashMap;

use windows::{
    Win32::Graphics::Direct3D11::{
        D3D11_BUFFER_DESC, D3D11_TEXTURE2D_DESC, ID3D11Buffer, ID3D11DeviceContext, ID3D11Resource,
        ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11View,
    },
    core::{IUnknown, Interface},
};

use super::{DirectXRenderer, StructuredBuffer, directx_devices::ContextOwnerRegistry};

fn identity<T: Interface>(object: &T) -> Option<usize> {
    let unknown: IUnknown = object.cast().ok()?;
    Some(unknown.as_raw() as usize)
}

fn add_buffer_owner<T>(
    owners: &mut HashMap<usize, String>,
    name: &str,
    buffer: &StructuredBuffer<T>,
) {
    if let Some(id) = identity(&buffer.buffer) {
        owners.insert(id, format!("{name}-buffer"));
    }
}

fn add_owner<T: Interface>(owners: &mut HashMap<usize, String>, name: &str, object: Option<&T>) {
    if let Some(object) = object
        && let Some(id) = identity(object)
    {
        owners
            .entry(id)
            .and_modify(|existing| {
                if existing != name {
                    existing.push('|');
                    existing.push_str(name);
                }
            })
            .or_insert_with(|| name.to_owned());
    }
}

fn owner_ids(renderer: &DirectXRenderer) -> HashMap<usize, String> {
    let mut owners = HashMap::new();
    if let Some(resources) = &renderer.resources {
        for (name, resource) in [
            (
                "resource-render-target-texture",
                resources.render_target.as_ref(),
            ),
            ("resource-scene-prefix-texture", resources.prefix.as_ref()),
            (
                "resource-depth-stencil-texture",
                resources.depth_stencil_texture.as_ref(),
            ),
        ] {
            add_owner(&mut owners, name, resource);
        }
    }
    for (name, texture) in renderer.atlas.context_snapshot_textures() {
        if let Some(id) = identity(&texture) {
            owners.insert(id, format!("resource-{name}"));
        }
    }
    add_owner(
        &mut owners,
        "resource-global-params-buffer",
        renderer.globals.global_params_buffer.as_ref(),
    );
    add_owner(
        &mut owners,
        "resource-batch-legacy-buffer",
        renderer.globals.batch_params.legacy.as_ref(),
    );
    for (index, buffer) in renderer.globals.batch_params.buffers.iter().enumerate() {
        add_owner(
            &mut owners,
            &format!("resource-batch-buffer-{index}"),
            buffer.as_ref(),
        );
    }
    add_buffer_owner(
        &mut owners,
        "resource-shadow-instances",
        &renderer.pipelines.shadow_pipeline.instances,
    );
    add_buffer_owner(
        &mut owners,
        "resource-quad-instances",
        &renderer.pipelines.quad_pipeline.instances,
    );
    add_buffer_owner(
        &mut owners,
        "resource-path-tile-instances",
        &renderer.pipelines.path_tile_pipeline.instances,
    );
    add_buffer_owner(
        &mut owners,
        "resource-path-curves",
        &renderer.pipelines.path_curves,
    );
    add_buffer_owner(
        &mut owners,
        "resource-path-paints",
        &renderer.pipelines.path_paints,
    );
    add_buffer_owner(
        &mut owners,
        "resource-underline-instances",
        &renderer.pipelines.underline_pipeline.instances,
    );
    add_buffer_owner(
        &mut owners,
        "resource-mono-sprite-instances",
        &renderer.pipelines.mono_sprites.instances,
    );
    add_buffer_owner(
        &mut owners,
        "resource-subpixel-sprite-instances",
        &renderer.pipelines.subpixel_sprites.instances,
    );
    add_buffer_owner(
        &mut owners,
        "resource-poly-sprite-instances",
        &renderer.pipelines.poly_sprites.instances,
    );
    add_owner(
        &mut owners,
        "state-replacement-blend",
        Some(&renderer.globals.replacement_blend),
    );
    add_owner(
        &mut owners,
        "state-coverage-blend",
        Some(&renderer.globals.coverage_blend),
    );
    add_owner(
        &mut owners,
        "state-sampler",
        renderer.globals.sampler.as_ref(),
    );
    if let Some(resources) = renderer.resources.as_ref() {
        add_owner(
            &mut owners,
            "state-prefix-rasterizer",
            Some(&resources.prefix_scissor),
        );
        add_owner(&mut owners, "state-rasterizer", Some(&resources.rasterizer));
    }
    macro_rules! pipeline_states {
        ($field:ident, $label:literal) => {
            add_owner(
                &mut owners,
                concat!("state-", $label, "-vertex-shader"),
                Some(&renderer.pipelines.$field.vertex),
            );
            add_owner(
                &mut owners,
                concat!("state-", $label, "-pixel-shader"),
                Some(&renderer.pipelines.$field.fragment),
            );
            add_owner(
                &mut owners,
                concat!("state-", $label, "-blend"),
                Some(&renderer.pipelines.$field.blend_state),
            );
            add_owner(
                &mut owners,
                concat!("state-", $label, "-depth-stencil"),
                Some(&renderer.pipelines.$field.depth_stencil_state),
            );
        };
    }
    pipeline_states!(shadow_pipeline, "shadow");
    pipeline_states!(quad_pipeline, "quad");
    pipeline_states!(path_tile_pipeline, "path-tile");
    pipeline_states!(underline_pipeline, "underline");
    pipeline_states!(mono_sprites, "mono-sprites");
    pipeline_states!(subpixel_sprites, "subpixel-sprites");
    pipeline_states!(poly_sprites, "poly-sprites");
    add_owner(
        &mut owners,
        "state-opaque-quad-vertex-shader",
        Some(&renderer.pipelines.opaque_quad_pipeline.vertex),
    );
    add_owner(
        &mut owners,
        "state-opaque-quad-pixel-shader",
        Some(&renderer.pipelines.opaque_quad_pipeline.fragment),
    );
    add_owner(
        &mut owners,
        "state-opaque-quad-blend",
        Some(&renderer.pipelines.opaque_quad_pipeline.blend_state),
    );
    add_owner(
        &mut owners,
        "state-opaque-quad-depth-stencil",
        Some(&renderer.pipelines.opaque_quad_pipeline.depth_stencil_state),
    );
    if let Some(composition) = renderer.direct_composition.as_ref() {
        add_owner(
            &mut owners,
            "composition-device",
            Some(&composition.comp_device),
        );
        add_owner(
            &mut owners,
            "composition-target",
            Some(&composition.comp_target),
        );
        add_owner(
            &mut owners,
            "composition-swap-visual",
            composition.swap_visual.as_ref(),
        );
        for (name, id) in composition.charts.context_snapshot_filter_owner_ids() {
            owners.insert(id, name.to_owned());
        }
    }
    owners
}

fn registry(renderer: &DirectXRenderer) -> Option<&ContextOwnerRegistry> {
    renderer
        .devices
        .as_ref()
        .and_then(|devices| devices.context_owner_registry.as_ref())
}

pub(super) fn publish(renderer: &DirectXRenderer) {
    let Some(registry) = registry(renderer) else {
        return;
    };
    registry
        .lock()
        .insert(renderer.hwnd.0 as isize, owner_ids(renderer));
}

fn unregister(renderer: &DirectXRenderer) {
    if let Some(registry) = registry(renderer) {
        registry.lock().remove(&(renderer.hwnd.0 as isize));
    }
}

fn describe(resource: &ID3D11Resource) -> String {
    if let Ok(texture) = resource.cast::<ID3D11Texture2D>() {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { texture.GetDesc(&mut desc) };
        let bpp = match desc.Format.0 {
            61 | 62 => 1u64,
            28 | 29 | 87 | 88 => 4,
            _ => 0,
        };
        let bytes = u64::from(desc.Width)
            * u64::from(desc.Height)
            * u64::from(desc.ArraySize)
            * u64::from(desc.SampleDesc.Count)
            * bpp;
        return format!(
            "texture2d:{}x{}:format={}:mips={}:array={}:samples={}:estimatedBaseBytes={bytes}",
            desc.Width,
            desc.Height,
            desc.Format.0,
            desc.MipLevels,
            desc.ArraySize,
            desc.SampleDesc.Count
        );
    }
    if let Ok(buffer) = resource.cast::<ID3D11Buffer>() {
        let mut desc = D3D11_BUFFER_DESC::default();
        unsafe { buffer.GetDesc(&mut desc) };
        return format!(
            "buffer:bytes={}:stride={}",
            desc.ByteWidth, desc.StructureByteStride
        );
    }
    "resource:description=unavailable".to_owned()
}

type LiveOwners = [(isize, HashMap<usize, String>)];

fn owner_label(resource_id: usize, current: &HashMap<usize, String>, live: &LiveOwners) -> String {
    if let Some(owner) = current.get(&resource_id) {
        return owner.clone();
    }
    let mut matches = Vec::new();
    for (hwnd, owners) in live {
        if let Some(owner) = owners.get(&resource_id) {
            matches.push(format!("other-hwnd=0x{hwnd:x}:{owner}"));
        }
    }
    if matches.is_empty() {
        "unmatched".to_owned()
    } else {
        matches.join("|")
    }
}

fn report_view<T: Interface>(
    hwnd: isize,
    owners: &HashMap<usize, String>,
    live: &LiveOwners,
    stage: &str,
    slot: usize,
    view: Option<T>,
) {
    let Some(view) = view else { return };
    let Ok(view_object) = view.cast::<ID3D11View>() else {
        return;
    };
    let Ok(resource) = (unsafe { view_object.GetResource() }) else {
        return;
    };
    let view_id = identity(&view).unwrap_or_default();
    let resource_id = identity(&resource).unwrap_or_default();
    let owner = owner_label(resource_id, owners, live);
    let description = describe(&resource);
    let line = format!(
        "{{\"event\":\"gpu-context-drop-binding\",{},\"category\":\"resource-binding\",\"stage\":\"{}\",\"slot\":{},\"viewId\":\"0x{:x}\",\"resourceId\":\"0x{:x}\",\"owner\":\"{}\",\"description\":\"{}\"}}",
        super::argus_renderer::identity(windows::Win32::Foundation::HWND(hwnd as _)),
        stage,
        slot,
        view_id,
        resource_id,
        owner,
        description
    );
    log::warn!("{line}");
    println!("{line}");
}

fn report_buffer(
    hwnd: isize,
    owners: &HashMap<usize, String>,
    live: &LiveOwners,
    stage: &str,
    slot: usize,
    buffer: Option<ID3D11Buffer>,
) {
    let Some(buffer) = buffer else { return };
    let id = identity(&buffer).unwrap_or_default();
    let owner = owner_label(id, owners, live);
    let mut desc = D3D11_BUFFER_DESC::default();
    unsafe { buffer.GetDesc(&mut desc) };
    log::warn!(
        "{{\"event\":\"gpu-context-drop-binding\",{},\"category\":\"resource-binding\",\"stage\":\"{}\",\"slot\":{},\"resourceId\":\"0x{:x}\",\"owner\":\"{}\",\"description\":\"buffer:bytes={}:stride={}\"}}",
        super::argus_renderer::identity(windows::Win32::Foundation::HWND(hwnd as _)),
        stage,
        slot,
        id,
        owner,
        desc.ByteWidth,
        desc.StructureByteStride
    );
    println!(
        "{{\"event\":\"gpu-context-drop-binding\",{},\"category\":\"resource-binding\",\"stage\":\"{}\",\"slot\":{},\"resourceId\":\"0x{:x}\",\"owner\":\"{}\",\"description\":\"buffer:bytes={}:stride={}\"}}",
        super::argus_renderer::identity(windows::Win32::Foundation::HWND(hwnd as _)),
        stage,
        slot,
        id,
        owner,
        desc.ByteWidth,
        desc.StructureByteStride
    );
}

fn report_buffer_range(
    hwnd: isize,
    owners: &HashMap<usize, String>,
    live: &LiveOwners,
    stage: &str,
    slot: usize,
    buffer: Option<ID3D11Buffer>,
    first_constant: u32,
    num_constants: u32,
) {
    let Some(buffer) = buffer else { return };
    let id = identity(&buffer).unwrap_or_default();
    let owner = owner_label(id, owners, live);
    let mut desc = D3D11_BUFFER_DESC::default();
    unsafe { buffer.GetDesc(&mut desc) };
    let line = format!(
        "{{\"event\":\"gpu-context-drop-binding\",{},\"category\":\"resource-binding\",\"stage\":\"{}\",\"slot\":{},\"resourceId\":\"0x{:x}\",\"owner\":\"{}\",\"description\":\"buffer:bytes={}:stride={}:firstConstant={}:numConstants={}\"}}",
        super::argus_renderer::identity(windows::Win32::Foundation::HWND(hwnd as _)),
        stage,
        slot,
        id,
        owner,
        desc.ByteWidth,
        desc.StructureByteStride,
        first_constant,
        num_constants
    );
    log::warn!("{line}");
    println!("{line}");
}

fn report_state<T: Interface>(
    hwnd: isize,
    owners: &HashMap<usize, String>,
    live: &LiveOwners,
    stage: &str,
    object: Option<T>,
) {
    let Some(object) = object else { return };
    let id = identity(&object).unwrap_or_default();
    let owner = owner_label(id, owners, live);
    let line = format!(
        "{{\"event\":\"gpu-context-drop-binding\",{},\"category\":\"bound-state-object\",\"stage\":\"{}\",\"objectId\":\"0x{:x}\",\"owner\":\"{}\"}}",
        super::argus_renderer::identity(windows::Win32::Foundation::HWND(hwnd as _)),
        stage,
        id,
        owner
    );
    log::warn!("{line}");
    println!("{line}");
}

pub(super) fn snapshot(renderer: &DirectXRenderer, context: &ID3D11DeviceContext) {
    // D3D getters AddRef returned interfaces. Keep them in these local arrays/options only.
    // Each value is consumed by its reporter, so all getter references are released on return.
    let owners = owner_ids(renderer);
    let live = registry(renderer)
        .map(|registry| {
            let mut all = registry.lock();
            all.insert(renderer.hwnd.0 as isize, owners.clone());
            all.iter()
                .filter(|(hwnd, _)| **hwnd != renderer.hwnd.0 as isize)
                .map(|(hwnd, owners)| (*hwnd, owners.clone()))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let context_id = identity(context).unwrap_or_default();
    log::warn!(
        "{{\"event\":\"gpu-context-drop-snapshot\",{},\"contextId\":\"0x{:x}\",\"resourceCandidateCount\":{},\"bindingStateObjectCandidateCount\":{},\"compositionOuterObjectCandidateCount\":{},\"liveRendererCount\":{},\"liveOwnerCandidateCount\":{},\"readOnly\":true}}",
        super::argus_renderer::identity(renderer.hwnd),
        context_id,
        owners
            .values()
            .filter(|owner| owner_category(owner) == "resource-candidate")
            .count(),
        owners
            .keys()
            .filter(|id| owner_category(&owners[id]) == "binding-state-object")
            .count(),
        owners
            .keys()
            .filter(|id| owner_category(&owners[id]) == "composition-outer-object")
            .count(),
        live.len(),
        live.iter().map(|(_, owners)| owners.len()).sum::<usize>()
    );
    println!(
        "{{\"event\":\"gpu-context-drop-snapshot\",{},\"contextId\":\"0x{:x}\",\"resourceCandidateCount\":{},\"bindingStateObjectCandidateCount\":{},\"compositionOuterObjectCandidateCount\":{},\"liveRendererCount\":{},\"liveOwnerCandidateCount\":{},\"readOnly\":true}}",
        super::argus_renderer::identity(renderer.hwnd),
        context_id,
        owners
            .values()
            .filter(|owner| owner_category(owner) == "resource-candidate")
            .count(),
        owners
            .keys()
            .filter(|id| owner_category(&owners[id]) == "binding-state-object")
            .count(),
        owners
            .keys()
            .filter(|id| owner_category(&owners[id]) == "composition-outer-object")
            .count(),
        live.len(),
        live.iter().map(|(_, owners)| owners.len()).sum::<usize>()
    );
    report_candidates(renderer.hwnd.0 as isize, &owners);
    for (hwnd, candidates) in &live {
        report_candidates(*hwnd, candidates);
    }
    macro_rules! stage {
        ($name:literal, $get:ident) => {{
            let mut views: [Option<ID3D11ShaderResourceView>; 128] = std::array::from_fn(|_| None);
            unsafe { context.$get(0, Some(&mut views)) };
            for (slot, view) in views.into_iter().enumerate() {
                report_view(renderer.hwnd.0 as isize, &owners, &live, $name, slot, view);
            }
        }};
    }
    stage!("vs-srv", VSGetShaderResources);
    stage!("ps-srv", PSGetShaderResources);
    stage!("gs-srv", GSGetShaderResources);
    stage!("hs-srv", HSGetShaderResources);
    stage!("ds-srv", DSGetShaderResources);
    stage!("cs-srv", CSGetShaderResources);

    macro_rules! constant_buffers {
        ($name:literal, $get:ident) => {{
            let mut buffers: [Option<ID3D11Buffer>; 14] = std::array::from_fn(|_| None);
            unsafe { context.$get(0, Some(&mut buffers)) };
            for (slot, buffer) in buffers.into_iter().enumerate() {
                report_buffer(
                    renderer.hwnd.0 as isize,
                    &owners,
                    &live,
                    $name,
                    slot,
                    buffer,
                );
            }
        }};
    }
    let context1 = renderer
        .devices
        .as_ref()
        .and_then(|devices| devices.device_context1.as_ref());
    if context1.is_none() {
        constant_buffers!("vs-cb", VSGetConstantBuffers);
        constant_buffers!("ps-cb", PSGetConstantBuffers);
    }
    constant_buffers!("gs-cb", GSGetConstantBuffers);
    constant_buffers!("hs-cb", HSGetConstantBuffers);
    constant_buffers!("ds-cb", DSGetConstantBuffers);
    constant_buffers!("cs-cb", CSGetConstantBuffers);

    if let Some(context1) = context1 {
        macro_rules! constant_buffers1 {
            ($name:literal, $get:ident) => {{
                let mut buffers: [Option<ID3D11Buffer>; 14] = std::array::from_fn(|_| None);
                let mut first = [0u32; 14];
                let mut count = [0u32; 14];
                unsafe {
                    context1.$get(
                        0,
                        buffers.len() as u32,
                        Some(buffers.as_mut_ptr()),
                        Some(first.as_mut_ptr()),
                        Some(count.as_mut_ptr()),
                    )
                };
                for (slot, buffer) in buffers.into_iter().enumerate() {
                    report_buffer_range(
                        renderer.hwnd.0 as isize,
                        &owners,
                        &live,
                        $name,
                        slot,
                        buffer,
                        first[slot],
                        count[slot],
                    );
                }
            }};
        }
        constant_buffers1!("vs-cb1", VSGetConstantBuffers1);
        constant_buffers1!("ps-cb1", PSGetConstantBuffers1);
    }

    macro_rules! shader_state {
        ($name:literal, $get:ident, $type:ty) => {{
            let mut shader: Option<$type> = None;
            unsafe { context.$get(&mut shader, None, None) };
            report_state(renderer.hwnd.0 as isize, &owners, &live, $name, shader);
        }};
    }
    shader_state!(
        "vs-shader",
        VSGetShader,
        windows::Win32::Graphics::Direct3D11::ID3D11VertexShader
    );
    shader_state!(
        "ps-shader",
        PSGetShader,
        windows::Win32::Graphics::Direct3D11::ID3D11PixelShader
    );
    shader_state!(
        "gs-shader",
        GSGetShader,
        windows::Win32::Graphics::Direct3D11::ID3D11GeometryShader
    );
    shader_state!(
        "hs-shader",
        HSGetShader,
        windows::Win32::Graphics::Direct3D11::ID3D11HullShader
    );
    shader_state!(
        "ds-shader",
        DSGetShader,
        windows::Win32::Graphics::Direct3D11::ID3D11DomainShader
    );
    shader_state!(
        "cs-shader",
        CSGetShader,
        windows::Win32::Graphics::Direct3D11::ID3D11ComputeShader
    );

    let mut samplers: [Option<windows::Win32::Graphics::Direct3D11::ID3D11SamplerState>; 16] =
        std::array::from_fn(|_| None);
    unsafe { context.PSGetSamplers(0, Some(&mut samplers)) };
    for (slot, sampler) in samplers.into_iter().enumerate() {
        report_state(
            renderer.hwnd.0 as isize,
            &owners,
            &live,
            &format!("ps-sampler-{slot}"),
            sampler,
        );
    }
    let mut blend = None;
    let mut blend_factor = [0.; 4];
    let mut sample_mask = 0;
    unsafe {
        context.OMGetBlendState(
            Some(&mut blend),
            Some(&mut blend_factor),
            Some(&mut sample_mask),
        )
    };
    report_state(renderer.hwnd.0 as isize, &owners, &live, "om-blend", blend);
    let mut depth_state = None;
    let mut stencil_ref = 0;
    unsafe { context.OMGetDepthStencilState(Some(&mut depth_state), Some(&mut stencil_ref)) };
    report_state(
        renderer.hwnd.0 as isize,
        &owners,
        &live,
        "om-depth-stencil",
        depth_state,
    );
    report_state(
        renderer.hwnd.0 as isize,
        &owners,
        &live,
        "rs-rasterizer",
        unsafe { context.RSGetState().ok() },
    );

    let mut render_targets: [Option<windows::Win32::Graphics::Direct3D11::ID3D11RenderTargetView>;
        8] = std::array::from_fn(|_| None);
    let mut depth: Option<windows::Win32::Graphics::Direct3D11::ID3D11DepthStencilView> = None;
    unsafe { context.OMGetRenderTargets(Some(&mut render_targets), Some(&mut depth)) };
    for (slot, view) in render_targets.into_iter().enumerate() {
        report_view(
            renderer.hwnd.0 as isize,
            &owners,
            &live,
            "om-rtv",
            slot,
            view,
        );
    }
    report_view(renderer.hwnd.0 as isize, &owners, &live, "om-dsv", 0, depth);

    let mut vertex_buffers: [Option<ID3D11Buffer>; 32] = std::array::from_fn(|_| None);
    unsafe {
        context.IAGetVertexBuffers(
            0,
            vertex_buffers.len() as u32,
            Some(vertex_buffers.as_mut_ptr()),
            None,
            None,
        )
    };
    for (slot, buffer) in vertex_buffers.into_iter().enumerate() {
        report_buffer(
            renderer.hwnd.0 as isize,
            &owners,
            &live,
            "ia-vb",
            slot,
            buffer,
        );
    }
    unregister(renderer);
}

fn owner_category(owner: &str) -> &'static str {
    if owner.starts_with("state-") {
        "binding-state-object"
    } else if owner.starts_with("composition-") {
        "composition-outer-object"
    } else {
        "resource-candidate"
    }
}

fn report_candidates(hwnd: isize, owners: &HashMap<usize, String>) {
    for (id, owner) in owners {
        let line = format!(
            "{{\"event\":\"gpu-context-drop-owner-candidate\",{},\"category\":\"{}\",\"objectId\":\"0x{:x}\",\"owner\":\"{}\"}}",
            super::argus_renderer::identity(windows::Win32::Foundation::HWND(hwnd as _)),
            owner_category(owner),
            id,
            owner
        );
        log::warn!("{line}");
        println!("{line}");
    }
}
