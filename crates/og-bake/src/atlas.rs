//! Lightmap UVs: xatlas (third_party/xatlas) charts every static mesh in
//! world space and packs the charts into one or more square-ish pages.
//!
//! xatlas splits vertices along chart seams, so each mesh comes back with
//! its own vertices ([`AtlasVertex::xref`]: the input vertex each copies)
//! and triangles over them. The texel density is world units: a metre of
//! surface gets `texels_per_unit` texels whatever the mesh, so a wall and a
//! cup are lit at one resolution.

use std::os::raw::{c_char, c_void};

/// One mesh to chart: world-space positions, normals (seams follow hard
/// normals) and triangles.
#[derive(Clone, Debug, Default)]
pub struct UnwrapMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
}

/// How the charts are packed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PackSettings {
    /// Texels per world unit (metre) of surface.
    pub texels_per_unit: f32,
    /// The largest page side; more pages are made when the charts need them.
    pub max_size: u32,
    /// Empty texels around each chart (bilinear filtering and dilation).
    pub padding: u32,
    /// Chart growth/merge iterations after greedy seeding. Zero keeps
    /// greedy charts, avoiding iterative merging for small LOD surfaces.
    pub chart_iterations: u32,
}

impl Default for PackSettings {
    fn default() -> Self {
        PackSettings {
            texels_per_unit: 16.0,
            max_size: 1024,
            padding: 2,
            chart_iterations: 1,
        }
    }
}

/// Extended charting and packing options for general-purpose `xatlas` UV
/// unwrapping (lightmaps and organic/imported meshes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnwrapSettings {
    /// Texels per world unit (metre) of surface; `0.0` auto-scales to fit `max_size`.
    pub texels_per_unit: f32,
    /// Largest page side in texels.
    pub max_size: u32,
    /// Empty texels around each chart (bilinear filtering and dilation).
    pub padding: u32,
    /// Chart growth/merge iterations after greedy seeding.
    pub chart_iterations: u32,
    /// Angle deviation weight when growing charts (higher = more planar charts).
    pub normal_deviation_weight: f32,
    /// Chart roundness weight.
    pub roundness_weight: f32,
    /// Chart boundary straightness weight.
    pub straightness_weight: f32,
    /// Penalty for crossing hard normal seams.
    pub normal_seam_weight: f32,
    /// Penalty for crossing texture seams.
    pub texture_seam_weight: f32,
    /// Maximum cost threshold before splitting a new chart.
    pub max_cost: f32,
    /// Fix inverted triangle winding during parameterization.
    pub fix_winding: bool,
    /// Rotate charts for tighter raster packing.
    pub rotate_charts: bool,
    /// Brute-force packer search (slower, tighter utilization).
    pub brute_force: bool,
    /// Force single-page output sized to `max_size` (rather than auto-spilling pages).
    pub single_page: bool,
}

impl Default for UnwrapSettings {
    fn default() -> Self {
        Self {
            texels_per_unit: 0.0,
            max_size: 1024,
            padding: 2,
            chart_iterations: 1,
            normal_deviation_weight: 2.0,
            roundness_weight: 0.01,
            straightness_weight: 6.0,
            normal_seam_weight: 4.0,
            texture_seam_weight: 0.5,
            max_cost: 2.0,
            fix_winding: true,
            rotate_charts: true,
            brute_force: false,
            single_page: true,
        }
    }
}

impl From<&PackSettings> for UnwrapSettings {
    fn from(s: &PackSettings) -> Self {
        Self {
            texels_per_unit: s.texels_per_unit,
            max_size: s.max_size,
            padding: s.padding,
            chart_iterations: s.chart_iterations,
            fix_winding: false,
            rotate_charts: true,
            brute_force: false,
            single_page: false,
            ..Self::default()
        }
    }
}

/// One output vertex: the input vertex it copies, its page, its chart index
/// within the mesh, and its uv in texels of that page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AtlasVertex {
    pub xref: u32,
    pub page: u32,
    pub chart: u32,
    pub uv: [f32; 2],
}

/// One charted mesh.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AtlasMesh {
    pub vertices: Vec<AtlasVertex>,
    pub indices: Vec<u32>,
}

/// The packed atlas: every page `width` × `height` texels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Atlas {
    pub width: u32,
    pub height: u32,
    pub pages: u32,
    pub meshes: Vec<AtlasMesh>,
}

#[repr(C)]
struct XChart {
    face_array: *mut u32,
    atlas_index: u32,
    face_count: u32,
    ty: u32,
    material: u32,
}

#[repr(C)]
struct XVertex {
    atlas_index: i32,
    chart_index: i32,
    uv: [f32; 2],
    xref: u32,
}

#[repr(C)]
struct XMesh {
    chart_array: *mut XChart,
    index_array: *mut u32,
    vertex_array: *mut XVertex,
    chart_count: u32,
    index_count: u32,
    vertex_count: u32,
}

#[repr(C)]
struct XAtlas {
    image: *mut u32,
    meshes: *mut XMesh,
    utilization: *mut f32,
    width: u32,
    height: u32,
    atlas_count: u32,
    chart_count: u32,
    mesh_count: u32,
    texels_per_unit: f32,
}

#[repr(C)]
struct XMeshDecl {
    vertex_position_data: *const c_void,
    vertex_normal_data: *const c_void,
    vertex_uv_data: *const c_void,
    index_data: *const c_void,
    face_ignore_data: *const bool,
    face_material_data: *const u32,
    face_vertex_count: *const u8,
    vertex_count: u32,
    vertex_position_stride: u32,
    vertex_normal_stride: u32,
    vertex_uv_stride: u32,
    index_count: u32,
    index_offset: i32,
    face_count: u32,
    index_format: u32,
    epsilon: f32,
}

#[repr(C)]
struct XUvMeshDecl {
    vertex_uv_data: *const c_void,
    index_data: *const c_void,
    face_material_data: *const u32,
    vertex_count: u32,
    vertex_stride: u32,
    index_count: u32,
    index_offset: i32,
    index_format: u32,
}

#[repr(C)]
struct XChartOptions {
    param_func: *const c_void,
    max_chart_area: f32,
    max_boundary_length: f32,
    normal_deviation_weight: f32,
    roundness_weight: f32,
    straightness_weight: f32,
    normal_seam_weight: f32,
    texture_seam_weight: f32,
    max_cost: f32,
    max_iterations: u32,
    use_input_mesh_uvs: bool,
    fix_winding: bool,
}

#[repr(C)]
struct XPackOptions {
    max_chart_size: u32,
    padding: u32,
    texels_per_unit: f32,
    resolution: u32,
    bilinear: bool,
    block_align: bool,
    brute_force: bool,
    create_image: bool,
    rotate_charts_to_axis: bool,
    rotate_charts: bool,
}

const INDEX_FORMAT_UINT32: u32 = 1;

unsafe extern "C" {
    fn xatlasCreate() -> *mut XAtlas;
    fn xatlasDestroy(atlas: *mut XAtlas);
    fn xatlasAddMesh(atlas: *mut XAtlas, decl: *const XMeshDecl, hint: u32) -> u32;
    fn xatlasAddMeshErrorString(error: u32) -> *const c_char;
    fn xatlasGenerate(atlas: *mut XAtlas, chart: *const XChartOptions, pack: *const XPackOptions);
    fn xatlasMeshDeclInit(decl: *mut XMeshDecl);
    fn xatlasChartOptionsInit(options: *mut XChartOptions);
    fn xatlasPackOptionsInit(options: *mut XPackOptions);
    fn xatlasAddUvMesh(atlas: *mut XAtlas, decl: *const XUvMeshDecl) -> u32;
    fn xatlasUvMeshDeclInit(decl: *mut XUvMeshDecl);
}

// What xatlas.cpp calls in place of the host's libm, so that a mesh's charts
// are the same whichever machine cooks it.
#[unsafe(no_mangle)]
extern "C" fn og_xatlas_sin(x: f32) -> f32 {
    og_core::math::sin(x)
}
#[unsafe(no_mangle)]
extern "C" fn og_xatlas_cos(x: f32) -> f32 {
    og_core::math::cos(x)
}
#[unsafe(no_mangle)]
extern "C" fn og_xatlas_acos(x: f32) -> f32 {
    og_core::math::acos(x)
}
#[unsafe(no_mangle)]
extern "C" fn og_xatlas_atan2(y: f32, x: f32) -> f32 {
    og_core::math::atan2(y, x)
}

/// Repack existing charts without reparameterizing or rotating them. Input
/// coordinates are in texels; shared vertex indices define chart connectivity.
/// A single page is returned at its fitted size, not stretched to a fixed page.
pub fn repack(
    uvs: &[[f32; 2]],
    indices: &[u32],
    charts: &[u32],
    padding: u32,
) -> Result<Atlas, String> {
    if indices.is_empty()
        || !indices.len().is_multiple_of(3)
        || charts.len() != indices.len() / 3
        || indices.iter().any(|&i| i as usize >= uvs.len())
        || uvs.iter().flatten().any(|v| !v.is_finite())
    {
        return Err("xatlas: invalid UV triangle mesh".into());
    }
    // SAFETY: inputs remain alive through AddUvMesh, which copies them;
    // output is copied before destroying the atlas. The ABI is xatlas_c.h.
    unsafe {
        let atlas = xatlasCreate();
        if atlas.is_null() {
            return Err("xatlas: out of memory".into());
        }
        let mut decl = std::mem::zeroed::<XUvMeshDecl>();
        xatlasUvMeshDeclInit(&mut decl);
        decl.vertex_uv_data = uvs.as_ptr().cast();
        decl.vertex_stride = 8;
        decl.vertex_count = uvs.len() as u32;
        decl.index_data = indices.as_ptr().cast();
        decl.index_count = indices.len() as u32;
        decl.index_format = INDEX_FORMAT_UINT32;
        decl.face_material_data = charts.as_ptr();
        let err = xatlasAddUvMesh(atlas, &decl);
        if err != 0 {
            let why = std::ffi::CStr::from_ptr(xatlasAddMeshErrorString(err))
                .to_string_lossy()
                .into_owned();
            xatlasDestroy(atlas);
            return Err(format!("xatlas: {why}"));
        }
        let mut pack = std::mem::zeroed::<XPackOptions>();
        xatlasPackOptionsInit(&mut pack);
        pack.padding = padding;
        pack.texels_per_unit = 1.0;
        pack.rotate_charts_to_axis = false;
        pack.rotate_charts = false;
        let mut chart = std::mem::zeroed::<XChartOptions>();
        xatlasChartOptionsInit(&mut chart);
        xatlasGenerate(atlas, &chart, &pack);
        let a = &*atlas;
        let mut out = Atlas {
            width: a.width,
            height: a.height,
            pages: a.atlas_count,
            meshes: Vec::new(),
        };
        for i in 0..a.mesh_count as usize {
            let m = &*a.meshes.add(i);
            let verts = if m.vertex_count == 0 || m.vertex_array.is_null() {
                &[]
            } else {
                std::slice::from_raw_parts(m.vertex_array, m.vertex_count as usize)
            };
            let indices = if m.index_count == 0 || m.index_array.is_null() {
                &[]
            } else {
                std::slice::from_raw_parts(m.index_array, m.index_count as usize)
            };
            out.meshes.push(AtlasMesh {
                vertices: verts
                    .iter()
                    .map(|v| AtlasVertex {
                        xref: v.xref,
                        page: v.atlas_index.max(0) as u32,
                        chart: v.chart_index.max(0) as u32,
                        uv: v.uv,
                    })
                    .collect(),
                indices: indices.to_vec(),
            });
        }
        xatlasDestroy(atlas);
        if out.width == 0 || out.height == 0 || out.meshes.len() != 1 {
            return Err("xatlas: UV charts did not pack".into());
        }
        Ok(out)
    }
}

/// Charts `meshes` and packs them at `settings`' density: one page sized to
/// fit when the charts fit in `max_size`, else pages of `max_size`.
pub fn unwrap(meshes: &[UnwrapMesh], settings: &PackSettings) -> Result<Atlas, String> {
    unwrap_with_options(meshes, &UnwrapSettings::from(settings))
}

/// Charts and packs `meshes` with full `xatlas` chart & pack options.
pub fn unwrap_with_options(
    meshes: &[UnwrapMesh],
    settings: &UnwrapSettings,
) -> Result<Atlas, String> {
    if meshes.is_empty() {
        return Ok(Atlas::default());
    }
    let texels = surface_texels(meshes, settings.texels_per_unit);
    let page = (settings.max_size.max(64) as f64).powi(2);
    if texels > page * MAX_PAGES {
        return Err(format!(
            "atlas: the surface covers {:.0} pages of {} texels a side at {} texels per unit",
            (texels / page).ceil(),
            settings.max_size.max(64),
            settings.texels_per_unit,
        ));
    }
    if settings.single_page {
        return generate(meshes, settings, settings.max_size.max(64));
    }
    // Without a page size xatlas sizes each chart's bitmap by the density
    // alone, in 32 bits: only a surface that can fit the page goes that way.
    if texels <= page {
        let first = generate(meshes, settings, 0)?;
        if first.width <= settings.max_size && first.height <= settings.max_size && first.pages <= 1
        {
            return Ok(first);
        }
    }
    generate(meshes, settings, settings.max_size)
}

/// The most pages a surface may cover at its density. xatlas keeps a bitmap
/// for every page, and a density far past this is a caller's error, not a
/// lightmap.
const MAX_PAGES: f64 = 1024.0;

/// The texels the meshes' triangles cover at `texels_per_unit`; 0 when
/// xatlas chooses the density to fit the page itself.
fn surface_texels(meshes: &[UnwrapMesh], texels_per_unit: f32) -> f64 {
    if texels_per_unit.is_nan() || texels_per_unit <= 0.0 {
        return 0.0;
    }
    let mut area = 0.0f64;
    for m in meshes {
        for t in m.indices.as_chunks::<3>().0 {
            let Some([a, b, c]) = [t[0], t[1], t[2]]
                .map(|i| m.positions.get(i as usize))
                .map(|p| p.map(|p| p.map(f64::from)))
                .into_iter()
                .collect::<Option<Vec<_>>>()
                .and_then(|v| <[[f64; 3]; 3]>::try_from(v).ok())
            else {
                continue;
            };
            let (u, v) = (
                [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
            );
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            area += 0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        }
    }
    area * (texels_per_unit as f64).powi(2)
}

fn generate(
    meshes: &[UnwrapMesh],
    settings: &UnwrapSettings,
    resolution: u32,
) -> Result<Atlas, String> {
    for (i, m) in meshes.iter().enumerate() {
        if m.indices.len() % 3 != 0 || m.indices.is_empty() {
            return Err(format!(
                "mesh {i}: {} indices is not a list of triangles",
                m.indices.len()
            ));
        }
        if !m.normals.is_empty() && m.normals.len() != m.positions.len() {
            return Err(format!(
                "mesh {i}: {} normals for {} positions",
                m.normals.len(),
                m.positions.len()
            ));
        }
        if let Some(&bad) = m.indices.iter().find(|&&x| x as usize >= m.positions.len()) {
            return Err(format!(
                "mesh {i}: index {bad} past its {} vertices",
                m.positions.len()
            ));
        }
    }
    // SAFETY: the declarations point into `meshes`, which outlives the atlas;
    // xatlas copies what it needs in xatlasAddMesh and every output array is
    // read before xatlasDestroy.
    unsafe {
        let atlas = xatlasCreate();
        if atlas.is_null() {
            return Err("xatlas: out of memory".into());
        }
        for (i, m) in meshes.iter().enumerate() {
            let mut decl = std::mem::zeroed::<XMeshDecl>();
            xatlasMeshDeclInit(&mut decl);
            decl.vertex_position_data = m.positions.as_ptr().cast();
            decl.vertex_position_stride = 12;
            decl.vertex_count = m.positions.len() as u32;
            if !m.normals.is_empty() {
                decl.vertex_normal_data = m.normals.as_ptr().cast();
                decl.vertex_normal_stride = 12;
            }
            decl.index_data = m.indices.as_ptr().cast();
            decl.index_count = m.indices.len() as u32;
            decl.index_format = INDEX_FORMAT_UINT32;
            let err = xatlasAddMesh(atlas, &decl, meshes.len() as u32);
            if err != 0 {
                let why = std::ffi::CStr::from_ptr(xatlasAddMeshErrorString(err))
                    .to_string_lossy()
                    .into_owned();
                xatlasDestroy(atlas);
                return Err(format!("xatlas: mesh {i}: {why}"));
            }
        }
        let mut chart = std::mem::zeroed::<XChartOptions>();
        xatlasChartOptionsInit(&mut chart);
        chart.max_iterations = settings.chart_iterations;
        chart.normal_deviation_weight = settings.normal_deviation_weight;
        chart.roundness_weight = settings.roundness_weight;
        chart.straightness_weight = settings.straightness_weight;
        chart.normal_seam_weight = settings.normal_seam_weight;
        chart.texture_seam_weight = settings.texture_seam_weight;
        chart.max_cost = settings.max_cost;
        chart.fix_winding = settings.fix_winding;
        let mut pack = std::mem::zeroed::<XPackOptions>();
        xatlasPackOptionsInit(&mut pack);
        pack.padding = settings.padding;
        pack.texels_per_unit = settings.texels_per_unit;
        pack.resolution = resolution;
        pack.bilinear = true;
        pack.block_align = false;
        pack.brute_force = settings.brute_force;
        pack.rotate_charts = settings.rotate_charts;
        pack.rotate_charts_to_axis = settings.rotate_charts;
        pack.create_image = false;
        xatlasGenerate(atlas, &chart, &pack);
        let a = &*atlas;
        let mut out = Atlas {
            width: a.width,
            height: a.height,
            pages: a.atlas_count,
            meshes: Vec::with_capacity(a.mesh_count as usize),
        };
        for mi in 0..a.mesh_count as usize {
            let m = &*a.meshes.add(mi);
            let verts = if m.vertex_count == 0 || m.vertex_array.is_null() {
                &[]
            } else {
                std::slice::from_raw_parts(m.vertex_array, m.vertex_count as usize)
            };
            let indices = if m.index_count == 0 || m.index_array.is_null() {
                &[]
            } else {
                std::slice::from_raw_parts(m.index_array, m.index_count as usize)
            };
            out.meshes.push(AtlasMesh {
                vertices: verts
                    .iter()
                    .map(|v| AtlasVertex {
                        xref: v.xref,
                        page: v.atlas_index.max(0) as u32,
                        chart: v.chart_index.max(0) as u32,
                        uv: v.uv,
                    })
                    .collect(),
                indices: indices.to_vec(),
            });
        }
        xatlasDestroy(atlas);
        if out.meshes.len() != meshes.len() {
            return Err(format!(
                "xatlas: {} meshes out of {}",
                out.meshes.len(),
                meshes.len()
            ));
        }
        if out.pages == 0 || out.width == 0 || out.height == 0 {
            return Err("xatlas: the charts did not pack (degenerate meshes?)".into());
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uv_sphere(stacks: u32, slices: u32) -> UnwrapMesh {
        let mut positions = Vec::new();
        let mut normals = Vec::new();
        let mut indices = Vec::new();
        for i in 0..=stacks {
            let v = i as f32 / stacks as f32;
            let phi = v * std::f32::consts::PI;
            let (sp, cp) = (phi.sin(), phi.cos());
            for j in 0..=slices {
                let u = j as f32 / slices as f32;
                let theta = u * std::f32::consts::TAU;
                let p = [sp * theta.cos(), cp, sp * theta.sin()];
                positions.push(p);
                normals.push(p);
            }
        }
        let stride = slices + 1;
        for i in 0..stacks {
            for j in 0..slices {
                let a = i * stride + j;
                let b = a + stride;
                if i > 0 {
                    indices.extend_from_slice(&[a, b, a + 1]);
                }
                if i + 1 < stacks {
                    indices.extend_from_slice(&[a + 1, b, b + 1]);
                }
            }
        }
        UnwrapMesh {
            positions,
            normals,
            indices,
        }
    }

    #[test]
    fn a_density_no_page_can_hold_is_refused() {
        let pane = UnwrapMesh {
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            normals: Vec::new(),
            indices: vec![0, 1, 2, 0, 2, 3],
        };
        let settings = PackSettings {
            texels_per_unit: 4.0e6,
            max_size: 4096,
            padding: 0,
            chart_iterations: 1,
        };
        let refused = unwrap(std::slice::from_ref(&pane), &settings).unwrap_err();
        assert!(refused.contains("texels per unit"), "{refused}");
    }

    #[test]
    fn xatlas_unwrap_with_options_produces_deterministic_bounded_uvs() {
        let mesh = uv_sphere(16, 24);
        let settings = UnwrapSettings {
            max_size: 512,
            padding: 2,
            ..Default::default()
        };
        let a = unwrap_with_options(std::slice::from_ref(&mesh), &settings).expect("unwrap a");
        let b = unwrap_with_options(std::slice::from_ref(&mesh), &settings).expect("unwrap b");
        assert_eq!(a, b, "xatlas output must be deterministic");
        assert_eq!(a.pages, 1);
        assert!(a.width > 0 && a.height > 0);
        let m = &a.meshes[0];
        assert_eq!(m.indices.len(), mesh.indices.len());
        for v in &m.vertices {
            assert!(v.uv[0].is_finite() && v.uv[1].is_finite());
            assert!(v.uv[0] >= -1e-3 && v.uv[0] <= a.width as f32 + 1e-3);
            assert!(v.uv[1] >= -1e-3 && v.uv[1] <= a.height as f32 + 1e-3);
        }
    }
}
