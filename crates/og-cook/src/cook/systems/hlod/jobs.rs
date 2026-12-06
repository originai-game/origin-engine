use super::*;

/// A scene's tree: `<scene>#hlod`.
pub(super) struct TreeJob<'a>(pub(super) Arc<Shared<'a>>);

impl Job for TreeJob<'_> {
    fn cook(&self, p: &Planned, _: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let TreeJob(shared) = self;
        let mut rows = Vec::with_capacity(shared.nodes.len());
        let (mut triangles, mut texels, mut levels) = (0usize, 0u64, 0u32);
        let mut worst: Option<(usize, f32, f32)> = None;
        for (n, node) in shared.nodes.iter().enumerate() {
            let proxy = shared.proxy(n).map_err(CookError)?;
            triangles += proxy.indices.len() / 3;
            texels += proxy.width as u64 * proxy.height as u64;
            levels = levels.max(node.level + 1);
            let budget = shared.budget(n);
            if proxy.error() > budget * 1.001
                && worst.is_none_or(|w| proxy.error() / budget > w.1 / w.2)
            {
                worst = Some((n, proxy.error(), budget));
            }
            rows.push(HlodNodeRow {
                parent: node.parent.map_or(NONE, |p| p as u32),
                end: node.end as u32,
                member_first: node.first as u32,
                member_count: node.count as u32,
                level: node.level,
                center_x: node.center.x,
                center_y: node.center.y,
                center_z: node.center.z,
                radius: node.radius,
                error: proxy.error(),
            });
        }
        let members: Vec<HlodMemberRow> = shared
            .members
            .iter()
            .map(|m| {
                let c = m.matrix.to_cols_array_2d();
                HlodMemberRow {
                    entity: m.entity,
                    xx: c[0][0],
                    xy: c[1][0],
                    xz: c[2][0],
                    xt: c[3][0],
                    yx: c[0][1],
                    yy: c[1][1],
                    yz: c[2][1],
                    yt: c[3][1],
                    zx: c[0][2],
                    zy: c[1][2],
                    zz: c[2][2],
                    zt: c[3][2],
                }
            })
            .collect();
        // Each node over cells' cells: the cell entity and its sub-scene's
        // root, drawn at the cell.
        let cells: Vec<HlodCellRow> = shared
            .nodes
            .iter()
            .enumerate()
            .flat_map(|(n, node)| {
                node.cells.iter().map(move |&c| {
                    let cell = &shared.cells[c];
                    let m = cell.matrix.to_cols_array_2d();
                    HlodCellRow {
                        node: n as u32,
                        entity: cell.entity,
                        root: cell.root as u32,
                        xx: m[0][0],
                        xy: m[1][0],
                        xz: m[2][0],
                        xt: m[3][0],
                        yx: m[0][1],
                        yy: m[1][1],
                        yz: m[2][1],
                        yt: m[3][1],
                        zx: m[0][2],
                        zy: m[1][2],
                        zz: m[2][2],
                        zt: m[3][2],
                    }
                })
            })
            .collect();
        let mut w = BlobWriter::new(format::Hlod::type_hash(), p.stamp);
        w.table(
            "meta",
            &[HlodMeta {
                node_count: rows.len() as u32,
                member_count: members.len() as u32,
                size: shared.settings.size,
                error: shared.settings.error,
            }],
            row_hash::<HlodMeta>(),
        )
        .table("nodes", &rows, row_hash::<HlodNodeRow>())
        .table("members", &members, row_hash::<HlodMemberRow>())
        .table("cells", &cells, row_hash::<HlodCellRow>());
        let source: usize = shared
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.parent.is_none())
            .map(|(n, _)| shared.proxy(n).map_or(0, |p| p.source_triangles))
            .sum();
        let mut notes = vec![if rows.is_empty() {
            format!(
                "hlod: no proxy ({} static model(s) to merge; a node needs two within its cell)",
                shared.members.len()
            )
        } else {
            format!(
                "hlod: {} proxies over {} models in {levels} level(s) ({} m cells, {} m error): {source} triangles as {triangles}, {texels} texels a texture",
                rows.len(),
                members.len(),
                shared.settings.size,
                shared.settings.error,
            )
        }];
        if !shared.left.is_empty() {
            notes.push(format!(
                "hlod: {} static model(s) draw themselves: {}",
                shared.left.values().sum::<usize>(),
                shared
                    .left
                    .iter()
                    .map(|(why, n)| format!("{n} {why}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if let Some((n, error, budget)) = worst {
            notes.push(format!(
                "hlod: node {n}'s proxy stands {error:.3} m off its models, over its {budget:.3} m; it is drawn from that much farther (a larger `texels`, or a model too intricate to simplify within the error)"
            ));
        }
        Ok((w.finish(), notes))
    }

    fn action(&self) -> crate::cook::ActionKey {
        crate::cook::ActionKey::source(self.0.source, false)
    }
}

/// A node's proxy model: `<scene>#hlod-<n>`.
pub(super) struct ProxyJob<'a>(pub(super) Arc<Shared<'a>>, pub(super) usize);

impl Job for ProxyJob<'_> {
    fn cook(&self, p: &Planned, ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let ProxyJob(shared, n) = self;
        let proxy = shared.proxy(*n).map_err(CookError)?;
        let glb = shared.glb(*n, &proxy).map_err(CookError)?;
        let src = model::load(&glb, std::path::Path::new("."))
            .map_err(|e| CookError(format!("hlod node {n}: {e}")))?;
        let ids: Vec<String> = src
            .textures
            .iter()
            .map(|u| page_id(&shared.scene, *n, u.image.min(PAGES.len() - 1)))
            .collect();
        // A proxy is no ray's target and no collider, and is made to the
        // art contract's models already.
        let options = MeshOptions {
            raycast: false,
            collider: false,
            conform: None,
            impostor: None,
            // Its own, which its normal page was drawn in.
            tangents: true,
            // The tree is its levels of detail.
            lods: Some(vec![1.0]),
            ..ex.options.mesh.clone()
        };
        let mut derived = Vec::new();
        let (blob, _) = model::cook(&src, &ids, &options, p.stamp, false, &p.id, &mut derived)?;
        debug_assert!(derived.is_empty(), "an HLOD proxy has only LOD0");
        Ok((
            blob,
            vec![format!(
                "{}: {} models' {} triangles as {}, {}×{} texels of {:.3} m, {:.3} m off them",
                p.id,
                shared.nodes[*n].count,
                proxy.source_triangles,
                proxy.indices.len() / 3,
                proxy.width,
                proxy.height,
                proxy.texel,
                proxy.geometry,
            )],
        ))
    }

    fn action(&self) -> crate::cook::ActionKey {
        let idx = (self.1 as u64).to_le_bytes();
        crate::cook::ActionKey::input_set(
            &[("source", &self.0.source.bytes), ("node", &idx)],
            false,
        )
    }
}

/// One of a proxy's textures: base colour, surface, normals or emission.
/// Whole, or its mip tail and its whole chain (`#mips`): one encode of
/// the chain serves both (`Source::whole_texture` on the scene).
pub(super) struct PageJob<'a>(
    pub(super) Arc<Shared<'a>>,
    pub(super) usize,
    pub(super) usize,
    pub(super) Split,
);

impl Job for PageJob<'_> {
    fn cook(&self, p: &Planned, ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let PageJob(shared, n, page, split) = self;
        let image = n * PAGES.len() + page;
        texture::split_texture(shared.source, image, split, p, |stamp| {
            self.whole(ex, stamp)
        })
    }

    fn action(&self) -> crate::cook::ActionKey {
        let node = (self.1 as u64).to_le_bytes();
        let page = (self.2 as u64).to_le_bytes();
        crate::cook::ActionKey::input_set(
            &[
                ("source", &self.0.source.bytes),
                ("node", &node),
                ("page", &page),
            ],
            true,
        )
    }
}

impl PageJob<'_> {
    fn whole(&self, ex: &Exec, stamp: u64) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let PageJob(shared, n, page, _) = self;
        let proxy = shared.proxy(*n).map_err(CookError)?;
        let (rgba, k) = match page {
            0 => (&proxy.base, kind::COLOR),
            1 => (&proxy.surface, kind::LINEAR),
            2 => (&proxy.normal, kind::NORMAL),
            _ => (&proxy.emissive, kind::COLOR),
        };
        let img = Image {
            width: proxy.width,
            height: proxy.height,
            rgba: rgba.clone(),
        };
        texture::cook(&img, k, &ex.options.texture, stamp).map(|t| (t, Vec::new()))
    }
}
