use super::*;

impl CookedWorldSemantics {
    /// Encodes this world semantics table into a deterministic `.ogb` blob.
    pub fn to_blob(&self, cook_stamp: u64) -> Vec<u8> {
        let mut meta = self.meta;
        meta.site_count = self.sites.len() as u32;
        meta.road_count = self.roads.len() as u32;
        meta.road_station_count = self.road_stations.len() as u32;
        meta.plot_count = self.plots.len() as u32;
        meta.portal_count = self.portals.len() as u32;
        meta.volume_count = self.volumes.len() as u32;

        let mut biome_pool = StringPool::new();
        let mut biome_refs = Vec::with_capacity(self.biome_names.len());
        for name in &self.biome_names {
            biome_refs.push(biome_pool.push(name));
        }

        let biome_bytes: Vec<u8> = self.biomes.iter().flat_map(|&b| b.to_le_bytes()).collect();
        let biome_compressed = og_blob::lz4::compress(&biome_bytes);

        let mut w = BlobWriter::new(WorldSemantics::type_hash(), cook_stamp);
        w.table("meta", &[meta], row_hash::<WorldSemanticsMeta>())
            .table("sites", &self.sites, row_hash::<WorldSiteRow>())
            .table("roads", &self.roads, row_hash::<WorldRoadRow>())
            .table(
                "road_stations",
                &self.road_stations,
                row_hash::<WorldRoadStationRow>(),
            )
            .table("plots", &self.plots, row_hash::<WorldPlotRow>())
            .table("portals", &self.portals, row_hash::<WorldPortalRow>())
            .table("volumes", &self.volumes, row_hash::<WorldVolumeRow>())
            .table("biome_refs", &biome_refs, manifest::STR_REF_HASH)
            .raw("biome_strings", biome_pool.into_bytes(), 1)
            .raw("biomes", biome_compressed, 4)
            .raw("strings", self.strings.clone(), 1);
        w.finish()
    }

    /// Decodes a validated `og.WorldSemantics` blob.
    pub fn from_blob(blob: &Blob<'_>) -> Result<Self, String> {
        let metas = blob
            .table::<WorldSemanticsMeta>("meta", row_hash::<WorldSemanticsMeta>())
            .map_err(|e| e.to_string())?;
        let meta = *metas
            .first()
            .ok_or_else(|| "world semantics meta missing".to_string())?;
        let sites = blob
            .table::<WorldSiteRow>("sites", row_hash::<WorldSiteRow>())
            .map_err(|e| e.to_string())?
            .into_owned();
        let roads = blob
            .table::<WorldRoadRow>("roads", row_hash::<WorldRoadRow>())
            .map_err(|e| e.to_string())?
            .into_owned();
        let road_stations = blob
            .table::<WorldRoadStationRow>("road_stations", row_hash::<WorldRoadStationRow>())
            .map_err(|e| e.to_string())?
            .into_owned();
        let plots = blob
            .table::<WorldPlotRow>("plots", row_hash::<WorldPlotRow>())
            .map_err(|e| e.to_string())?
            .into_owned();
        let portals = blob
            .table::<WorldPortalRow>("portals", row_hash::<WorldPortalRow>())
            .map_err(|e| e.to_string())?
            .into_owned();
        let volumes = blob
            .table::<WorldVolumeRow>("volumes", row_hash::<WorldVolumeRow>())
            .map_err(|e| e.to_string())?
            .into_owned();
        let strings = blob.raw_opt("strings").unwrap_or(&[]).to_vec();

        let expected_cells = (meta.biome_cols as usize).saturating_mul(meta.biome_rows as usize);
        let biomes = if expected_cells == 0 {
            Vec::new()
        } else {
            let compressed = blob.raw_opt("biomes").unwrap_or(&[]);
            let raw = og_blob::lz4::decompress(compressed, expected_cells * 2)?;
            raw.as_chunks::<2>()
                .0
                .iter()
                .map(|&c| u16::from_le_bytes(c))
                .collect()
        };

        let mut biome_names = Vec::new();
        if let Ok(refs) = blob.table::<og_blob::StrRef>("biome_refs", manifest::STR_REF_HASH) {
            let pool = blob.raw_opt("biome_strings").unwrap_or(&[]);
            for r in refs.iter() {
                let name = pool_str(pool, r.offset, r.len).unwrap_or("");
                biome_names.push(name.to_string());
            }
        }

        Ok(Self {
            meta,
            sites,
            roads,
            road_stations,
            plots,
            portals,
            volumes,
            biomes,
            biome_names,
            strings,
        })
    }

    /// 64-bit world generation seed.
    #[inline]
    pub const fn seed(&self) -> u64 {
        manifest::join_u64(self.meta.seed_lo, self.meta.seed_hi)
    }

    /// Resolves a string slice in `self.strings`.
    pub fn str_at(&self, offset: u32, len: u32) -> &str {
        pool_str(&self.strings, offset, len).unwrap_or("")
    }

    /// Returns all sites matching an optional `site_kind::*` filter.
    pub fn sites(&self, kind: Option<u32>) -> Vec<&WorldSiteRow> {
        self.sites
            .iter()
            .filter(|s| kind.is_none_or(|k| s.kind == k))
            .collect()
    }

    /// Returns the nearest site to `(x, z)` and its horizontal distance in metres.
    pub fn nearest_site(&self, x: f32, z: f32) -> Option<(&WorldSiteRow, f32)> {
        let mut best: Option<(&WorldSiteRow, f32)> = None;
        for s in &self.sites {
            let dx = s.x - x;
            let dz = s.z - z;
            let d2 = dx * dx + dz * dz;
            if best.is_none_or(|(_, bd2)| d2 < bd2) {
                best = Some((s, d2));
            }
        }
        best.map(|(s, d2)| (s, d2.sqrt()))
    }

    /// Returns all roads matching an optional bitmask of `road_flag::*`.
    pub fn roads(&self, required_flags: u32) -> Vec<&WorldRoadRow> {
        self.roads
            .iter()
            .filter(|r| (r.flags & required_flags) == required_flags)
            .collect()
    }

    /// Returns the stations slice for a given road row.
    pub fn stations_of(&self, road: &WorldRoadRow) -> &[WorldRoadStationRow] {
        let start = road.station_first as usize;
        let end = start.saturating_add(road.station_count as usize);
        self.road_stations.get(start..end).unwrap_or(&[])
    }

    /// Returns the nearest road and its nearest station + horizontal distance to `(x, z)`.
    pub fn nearest_road(
        &self,
        x: f32,
        z: f32,
    ) -> Option<(&WorldRoadRow, WorldRoadStationRow, f32)> {
        let mut best: Option<(&WorldRoadRow, WorldRoadStationRow, f32)> = None;
        for road in &self.roads {
            for &st in self.stations_of(road) {
                let dx = st.x - x;
                let dz = st.z - z;
                let d2 = dx * dx + dz * dz;
                if best.is_none_or(|(_, _, bd2)| d2 < bd2) {
                    best = Some((road, st, d2));
                }
            }
        }
        best.map(|(r, st, d2)| (r, st, d2.sqrt()))
    }

    /// Returns all plots, optionally filtered by `site_id`.
    pub fn plots(&self, site_id: Option<u32>) -> Vec<&WorldPlotRow> {
        self.plots
            .iter()
            .filter(|p| site_id.is_none_or(|sid| p.site_id == sid))
            .collect()
    }

    /// Returns the plot containing `(x, z)` via deterministic 2D quad point-in-polygon.
    pub fn plot_at(&self, x: f32, z: f32) -> Option<&WorldPlotRow> {
        self.plots.iter().find(|p| {
            let poly = [(p.x0, p.z0), (p.x1, p.z1), (p.x2, p.z2), (p.x3, p.z3)];
            point_in_convex_quad(x, z, poly)
        })
    }

    /// Returns portals filtered by optional `owner_kind` and `owner_id`.
    pub fn portals(&self, owner_kind: Option<u32>, owner_id: Option<u32>) -> Vec<&WorldPortalRow> {
        self.portals
            .iter()
            .filter(|p| {
                owner_kind.is_none_or(|k| p.owner_kind == k)
                    && owner_id.is_none_or(|id| p.owner_id == id)
            })
            .collect()
    }

    /// Returns `(biome_id, biome_name)` at world `(x, z)`.
    pub fn biome_at(&self, x: f32, z: f32) -> Option<(u16, &str)> {
        let cols = self.meta.biome_cols as usize;
        let rows = self.meta.biome_rows as usize;
        if cols == 0 || rows == 0 || self.biomes.len() < cols * rows {
            return None;
        }
        let span_x = (self.meta.max_x - self.meta.min_x).max(1e-6);
        let span_z = (self.meta.max_z - self.meta.min_z).max(1e-6);
        let u = ((x - self.meta.min_x) / span_x).clamp(0.0, 0.999_999);
        let v = ((z - self.meta.min_z) / span_z).clamp(0.0, 0.999_999);
        let c = (u * cols as f32) as usize;
        let r = (v * rows as f32) as usize;
        let id = self.biomes[r * cols + c];
        let name = self
            .biome_names
            .get(id as usize)
            .map(String::as_str)
            .unwrap_or("unknown");
        Some((id, name))
    }

    /// Builds the Seam 5 `WorldSemanticsFact` response for `og-probe` `world_semantics`.
    pub fn query_facts(
        &self,
        terrain_id: &str,
        params: &WorldSemanticsParams,
    ) -> WorldSemanticsFact {
        let allow_kind = |k: &str| -> bool {
            params
                .kind
                .as_ref()
                .is_none_or(|list| list.is_empty() || list.iter().any(|item| item == k))
        };
        let in_radius = |pos: [f32; 3]| -> bool {
            match &params.near {
                None => true,
                Some(near) => {
                    let dx = pos[0] - near.center[0];
                    let dy = pos[1] - near.center[1];
                    let dz = pos[2] - near.center[2];
                    dx * dx + dy * dy + dz * dz <= near.radius * near.radius
                }
            }
        };

        let mut features = Vec::new();
        for site in &self.sites {
            let (kind_str, id_prefix, tag) = match site.kind {
                site_kind::SETTLEMENT => ("town", "town", "settlement"),
                site_kind::OUTPOST => ("poi", "outpost", "outpost"),
                site_kind::CAVE_MOUTH => ("cave", "cave", "cave_mouth"),
                _ => ("poi", "poi", "landmark"),
            };
            if !allow_kind(kind_str) {
                continue;
            }
            let pos = [site.x, site.y, site.z];
            if !in_radius(pos) {
                continue;
            }
            let name = self.str_at(site.name_offset, site.name_len);
            let mut links = Vec::new();
            for r in &self.roads {
                if r.from_site == site.id || r.to_site == site.id {
                    links.push(format!("road:{}", r.id));
                }
            }
            for p in &self.plots {
                if p.site_id == site.id {
                    links.push(format!("plot:{}", p.id));
                }
            }
            features.push(WorldSemanticsFeature {
                id: format!("{id_prefix}:{}", site.id),
                kind: kind_str.to_string(),
                name: if name.is_empty() {
                    format!("site_{}", site.id)
                } else {
                    name.to_string()
                },
                position: pos,
                bounds: WorldBoundsFact {
                    min: [site.x - site.radius, site.y - 2.0, site.z - site.radius],
                    max: [site.x + site.radius, site.y + 16.0, site.z + site.radius],
                },
                tags: vec![tag.to_string()],
                links,
            });
        }

        for road in &self.roads {
            let stations = self.stations_of(road);
            if stations.is_empty() {
                continue;
            }
            if allow_kind("road") {
                let mid = stations[stations.len() / 2];
                let pos = [mid.x, mid.y, mid.z];
                if in_radius(pos) {
                    let (mut mn, mut mx) = ([f32::MAX; 3], [f32::MIN; 3]);
                    for st in stations {
                        mn[0] = mn[0].min(st.x);
                        mn[1] = mn[1].min(st.y);
                        mn[2] = mn[2].min(st.z);
                        mx[0] = mx[0].max(st.x);
                        mx[1] = mx[1].max(st.y);
                        mx[2] = mx[2].max(st.z);
                    }
                    let mut tags = Vec::new();
                    if road.flags & road_flag::PAVED != 0 {
                        tags.push("paved".to_string());
                    }
                    if road.flags & road_flag::HAS_BRIDGE != 0 {
                        tags.push("has_bridge".to_string());
                    }
                    if road.flags & road_flag::HAS_FORD != 0 {
                        tags.push("has_ford".to_string());
                    }
                    let mut links = Vec::new();
                    if road.from_site != NONE {
                        links.push(format!("town:{}", road.from_site));
                    }
                    if road.to_site != NONE {
                        links.push(format!("town:{}", road.to_site));
                    }
                    features.push(WorldSemanticsFeature {
                        id: format!("road:{}", road.id),
                        kind: "road".to_string(),
                        name: format!("road_{}", road.id),
                        position: pos,
                        bounds: WorldBoundsFact { min: mn, max: mx },
                        tags,
                        links,
                    });
                }
            }
            if allow_kind("bridge") && (road.flags & road_flag::HAS_BRIDGE != 0) {
                let mut bridge_idx = 0u32;
                let mut i = 0usize;
                while i < stations.len() {
                    if stations[i].crossing != crossing_kind::BRIDGE {
                        i += 1;
                        continue;
                    }
                    let start = i;
                    while i < stations.len() && stations[i].crossing == crossing_kind::BRIDGE {
                        i += 1;
                    }
                    let span = &stations[start..i];
                    let mid = span[span.len() / 2];
                    let pos = [mid.x, mid.y, mid.z];
                    if in_radius(pos) {
                        let (mut mn, mut mx) = ([f32::MAX; 3], [f32::MIN; 3]);
                        for st in span {
                            mn[0] = mn[0].min(st.x - road.width * 0.5);
                            mn[1] = mn[1].min(st.y - 2.0);
                            mn[2] = mn[2].min(st.z - road.width * 0.5);
                            mx[0] = mx[0].max(st.x + road.width * 0.5);
                            mx[1] = mx[1].max(st.y + 4.0);
                            mx[2] = mx[2].max(st.z + road.width * 0.5);
                        }
                        let mut links = vec![format!("road:{}", road.id)];
                        if road.from_site != NONE {
                            links.push(format!("town:{}", road.from_site));
                        }
                        if road.to_site != NONE {
                            links.push(format!("town:{}", road.to_site));
                        }
                        features.push(WorldSemanticsFeature {
                            id: format!("bridge:{}:{bridge_idx}", road.id),
                            kind: "bridge".to_string(),
                            name: format!("road_{}_bridge_{bridge_idx}", road.id),
                            position: pos,
                            bounds: WorldBoundsFact { min: mn, max: mx },
                            tags: vec!["crossing".to_string()],
                            links,
                        });
                    }
                    bridge_idx += 1;
                }
            }
        }

        if allow_kind("plot") {
            for plot in &self.plots {
                let cx = 0.25 * (plot.x0 + plot.x1 + plot.x2 + plot.x3);
                let cz = 0.25 * (plot.z0 + plot.z1 + plot.z2 + plot.z3);
                let pos = [cx, plot.height, cz];
                if !in_radius(pos) {
                    continue;
                }
                let min_x = plot.x0.min(plot.x1).min(plot.x2).min(plot.x3);
                let max_x = plot.x0.max(plot.x1).max(plot.x2).max(plot.x3);
                let min_z = plot.z0.min(plot.z1).min(plot.z2).min(plot.z3);
                let max_z = plot.z0.max(plot.z1).max(plot.z2).max(plot.z3);
                let mut tags = Vec::new();
                if plot.flags & plot_flag::OCCUPIED != 0 {
                    tags.push("occupied".to_string());
                }
                if plot.flags & plot_flag::LEVELLED != 0 {
                    tags.push("levelled".to_string());
                }
                let mut links = Vec::new();
                if plot.site_id != NONE {
                    links.push(format!("town:{}", plot.site_id));
                }
                if plot.road_id != NONE {
                    links.push(format!("road:{}", plot.road_id));
                }
                let bname = self.str_at(plot.building_entity_offset, plot.building_entity_len);
                features.push(WorldSemanticsFeature {
                    id: format!("plot:{}", plot.id),
                    kind: "plot".to_string(),
                    name: if bname.is_empty() {
                        format!("plot_{}", plot.id)
                    } else {
                        bname.to_string()
                    },
                    position: pos,
                    bounds: WorldBoundsFact {
                        min: [min_x, plot.low, min_z],
                        max: [max_x, plot.high, max_z],
                    },
                    tags,
                    links,
                });
            }
        }

        if allow_kind("cave") {
            for vol in &self.volumes {
                let pos = [
                    0.5 * (vol.min_x + vol.max_x),
                    0.5 * (vol.min_y + vol.max_y),
                    0.5 * (vol.min_z + vol.max_z),
                ];
                if !in_radius(pos) {
                    continue;
                }
                let tag = match vol.kind {
                    volume_kind::TUNNEL => "tunnel",
                    volume_kind::ARCH => "arch",
                    _ => "cave",
                };
                let name = self.str_at(vol.name_offset, vol.name_len);
                features.push(WorldSemanticsFeature {
                    id: format!("volume:{}", vol.id),
                    kind: "cave".to_string(),
                    name: if name.is_empty() {
                        format!("{tag}_{}", vol.id)
                    } else {
                        name.to_string()
                    },
                    position: pos,
                    bounds: WorldBoundsFact {
                        min: [vol.min_x, vol.min_y, vol.min_z],
                        max: [vol.max_x, vol.max_y, vol.max_z],
                    },
                    tags: vec![tag.to_string()],
                    links: Vec::new(),
                });
            }
        }

        if let Some(limit) = params.limit {
            features.truncate(limit as usize);
        }

        WorldSemanticsFact {
            terrain_id: terrain_id.to_string(),
            seed: self.seed(),
            bounds: WorldBoundsFact {
                min: [self.meta.min_x, self.meta.min_y, self.meta.min_z],
                max: [self.meta.max_x, self.meta.max_y, self.meta.max_z],
            },
            features,
        }
    }
}

fn point_in_convex_quad(x: f32, z: f32, poly: [(f32, f32); 4]) -> bool {
    let mut sign = 0i32;
    for i in 0..4 {
        let (ax, az) = poly[i];
        let (bx, bz) = poly[(i + 1) % 4];
        let cross = (bx - ax) * (z - az) - (bz - az) * (x - ax);
        if cross.abs() <= 1e-6 {
            continue;
        }
        let s = if cross > 0.0 { 1 } else { -1 };
        if sign == 0 {
            sign = s;
        } else if sign != s {
            return false;
        }
    }
    true
}
