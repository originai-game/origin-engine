use super::*;

/// Registered mesh `handle`, or the host's mesh source's (built on first
/// use and kept like a registered one).
pub(crate) fn mesh(shared: &mut Shared, handle: u64) -> Option<Arc<crate::MeshDesc>> {
    if let Some(m) = shared.meshes.get(&handle) {
        return Some(m.clone());
    }
    let m = Arc::new(shared.mesh_source.clone().and_then(|f| f(handle))?);
    shared.mesh_hashes.insert(handle, m.content_hash());
    shared.meshes.insert(handle, m.clone());
    Some(m)
}

/// The shape of a collider at a transform scale: primitives are built, mesh
/// shapes come from the cache (or are built into it).
pub(crate) fn shape(c: &Collider, scale: Vec3, shared: &mut Shared) -> Result<rp::SharedShape> {
    for (what, x) in [
        ("radius", c.radius),
        ("height", c.height),
        ("roundRadius", c.round_radius),
    ] {
        if !(x >= 0.0 && x.is_finite()) {
            return Err(invalid(what, x));
        }
    }
    for x in c.size.to_array() {
        if !(x >= 0.0 && x.is_finite()) {
            return Err(invalid("size", x));
        }
    }
    if !scale.is_finite() {
        return Err(Error::new(
            ErrorKind::Invalid,
            format!("og.Transform.scale must be finite, got {scale}"),
        ));
    }
    if c.instances != 0 {
        return instanced(c, scale, shared);
    }
    if c.shape == SHAPE_CAPSULES {
        return baked(shared, c, scale).ok_or_else(|| {
            Error::new(
                ErrorKind::Invalid,
                format!(
                    "og.Collider.mesh {} needs a 3D cooked primitive with extras.ogCapsules",
                    c.mesh
                ),
            )
        });
    }
    let abs_s = scale.abs();
    if crate::is_stamps_shape(c.shape) {
        return field_stamps_shape(c.mesh, abs_s, shared)?.ok_or_else(|| {
            Error::new(
                ErrorKind::Invalid,
                format!("og.Collider.mesh {} has no cliff stamps", c.mesh),
            )
        });
    }
    if let Some(k) = crate::key_chunk(c.shape) {
        if c.shape & 0xff == SHAPE_VOXELS {
            let shape = voxels::chunk(shared.voxels.get(c.mesh)?, abs_s, k)?;
            return shape.ok_or_else(|| {
                let empty = format!("voxel grid {} has nothing in chunk {k}", c.mesh);
                Error::new(ErrorKind::Invalid, empty)
            });
        }
        return chunk_shape(c.mesh, k, abs_s, shared);
    }
    if let Some(shape) = primitive(c, abs_s)? {
        return Ok(shape);
    }
    let mesh_s = if c.shape == SHAPE_HEIGHTFIELD {
        abs_s
    } else {
        Vec3::new(
            if scale.x == 0.0 { 0.0 } else { scale.x },
            if scale.y == 0.0 { 0.0 } else { scale.y },
            if scale.z == 0.0 { 0.0 } else { scale.z },
        )
    };
    let key = ShapeKey {
        shape: c.shape,
        mesh: c.mesh,
        scale: mesh_s.to_array().map(f32::to_bits),
        round_radius: c.round_radius.max(0.0).to_bits(),
    };
    if let Some(shape) = cache(shared).get(&key) {
        return Ok(shape.clone());
    }
    if c.shape == SHAPE_POLYLINE
        && let Some(line) = shared.polylines.get(&c.mesh)
    {
        let built = from_polyline(line, mesh_s);
        let cached = cache(shared);
        if cached.len() >= SHAPE_CACHE_LIMIT {
            cached.clear();
        }
        cached.insert(key, built.clone());
        return Ok(built);
    }
    if c.shape == SHAPE_HEIGHTFIELD {
        if abs_s.x <= 0.0 || (super::DIM == 3 && abs_s.z <= 0.0) {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("heightfield collider requires positive horizontal scale, got {scale}"),
            ));
        }
        let field = shared.heightfields.get(&c.mesh).cloned().ok_or_else(|| {
            Error::new(
                ErrorKind::NotFound,
                format!(
                    "og.Collider.mesh {} is not a height field registered with PhysicsSystem::set_heightfield",
                    c.mesh
                ),
            )
        })?;
        let built = from_heightfield(&field, abs_s)?;
        let cached = cache(shared);
        if cached.len() >= SHAPE_CACHE_LIMIT {
            cached.clear();
        }
        cached.insert(key, built.clone());
        return Ok(built);
    }
    // A mesh nobody registered is asked of the host's mesh source (its
    // geometry, built on first use and kept like a registered one).
    let mesh = mesh(shared, c.mesh).ok_or_else(|| {
        Error::new(
            ErrorKind::NotFound,
            format!(
                "og.Collider.mesh {} was not registered with PhysicsSystem::set_mesh",
                c.mesh
            ),
        )
    })?;
    let built = match baked(shared, c, mesh_s) {
        Some(b) => b,
        None => from_mesh(c.shape, &mesh, mesh_s, c.round_radius)
            .map_err(|e| e.context(format!("mesh {}", c.mesh)))?,
    };
    let cached = cache(shared);
    if cached.len() >= SHAPE_CACHE_LIMIT {
        cached.clear();
    }
    cached.insert(key, built.clone());
    Ok(built)
}

/// Where `c` stands its shape at each instance of its kind in `set`, in its
/// entity's frame, and the scale the shape takes there: each moved, turned
/// and scaled by its instance (scaled by the transform's `scale` as the
/// collider's offset is).
pub(crate) fn stands(
    c: &Collider,
    set: &[crate::InstancePose],
    scale: Vec3,
) -> impl Iterator<Item = (rp::Pose, Vec3)> {
    let one = Collider { instances: 0, ..*c };
    set.iter()
        .filter(move |i| u32::from(i.0) == one.instance_kind)
        .map(move |&(_, at, turn, size)| {
            let size = scale * size;
            (pose(at * scale, turn) * local_pose(&one, size), size)
        })
}

/// The shape of `c` at each of its [`stands`], as one compound, its shape
/// the shape cache's.
fn instanced(c: &Collider, scale: Vec3, shared: &mut Shared) -> Result<rp::SharedShape> {
    let set = shared.instances.get(&c.instances).cloned().ok_or_else(|| {
        Error::new(
            ErrorKind::NotFound,
            format!(
                "og.Collider.instances {} is not an instance set registered with PhysicsSystem::set_instances",
                c.instances
            ),
        )
    })?;
    let one = Collider { instances: 0, ..*c };
    let mut parts = Vec::new();
    for (at, size) in stands(c, &set, scale) {
        let part = shape(&one, size, shared)?;
        if let Some(compound) = part.as_compound() {
            // Rapier compounds cannot nest. Keep one spatial index for the entire stand.
            parts.extend(
                compound
                    .shapes()
                    .iter()
                    .map(|(local, child)| (at * *local, child.clone())),
            );
            continue;
        }
        if part.as_composite_shape().is_some() {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!(
                    "og.Collider.instances {} cannot instance composite shape {:?}",
                    c.instances,
                    part.shape_type()
                ),
            ));
        }
        parts.push((at, part));
    }
    if parts.is_empty() {
        // None of its kind in the set (the last tree of a chunk felled): a
        // shape that holds nothing, until the set holds one again.
        return Ok(rp::SharedShape::polyline(Vec::new(), Some(Vec::new())));
    }
    Ok(rp::SharedShape::compound(parts))
}

/// Chunk `k` of height field `mesh` at scale `s` (positive), from the
/// chunk cache or built into it.
fn chunk_shape(mesh: u64, k: u32, s: Vec3, shared: &mut Shared) -> Result<rp::SharedShape> {
    if s.x <= 0.0 || s.z <= 0.0 {
        return Err(Error::new(
            ErrorKind::Invalid,
            format!("heightfield collider requires positive x/z scale, got {s}"),
        ));
    }
    let field = shared.heightfields.get(&mesh).cloned().ok_or_else(|| {
        Error::new(
            ErrorKind::NotFound,
            format!(
                "og.Collider.mesh {mesh} is not a height field registered with PhysicsSystem::set_heightfield"
            ),
        )
    })?;
    let key = crate::chunk_key(
        ShapeKey {
            shape: SHAPE_HEIGHTFIELD,
            mesh,
            scale: s.to_array().map(f32::to_bits),
            round_radius: 0,
        },
        k,
    );
    if let Some(shape) = chunk_cache(shared).get(&key) {
        return Ok(shape.clone());
    }
    let built = field_chunk(&field, s, k);
    let cache = chunk_cache(shared);
    if cache.len() >= SHAPE_CACHE_LIMIT * 4 {
        cache.clear();
    }
    cache.insert(key, built.clone());
    Ok(built)
}

/// The cliff-stamps triangle mesh of height field `mesh` at scale `s`
/// (positive), from the shape cache or built into it. `None` when the field
/// has no stamps (or in 2D).
fn field_stamps_shape(mesh: u64, s: Vec3, shared: &mut Shared) -> Result<Option<rp::SharedShape>> {
    if super::DIM == 2 {
        return Ok(None);
    }
    if s.x <= 0.0 || s.z <= 0.0 {
        return Err(Error::new(
            ErrorKind::Invalid,
            format!("heightfield collider requires positive horizontal scale, got {s}"),
        ));
    }
    let field = shared.heightfields.get(&mesh).cloned().ok_or_else(|| {
        Error::new(
            ErrorKind::NotFound,
            format!(
                "og.Collider.mesh {mesh} is not a height field registered with PhysicsSystem::set_heightfield"
            ),
        )
    })?;
    if field.stamps.is_empty() {
        return Ok(None);
    }
    let key = crate::stamps_key(ShapeKey {
        shape: SHAPE_HEIGHTFIELD,
        mesh,
        scale: s.to_array().map(f32::to_bits),
        round_radius: 0,
    });
    if let Some(shape) = cache(shared).get(&key) {
        return Ok(Some(shape.clone()));
    }
    let Some(built) = field_stamps(&field, s)? else {
        return Ok(None);
    };
    let cached = cache(shared);
    if cached.len() >= SHAPE_CACHE_LIMIT {
        cached.clear();
    }
    cached.insert(key, built.clone());
    Ok(Some(built))
}

/// A static collider made of several rapier colliders.
pub(super) enum Many {
    /// A 3D height field of more than one chunk ([`crate::FIELD_CHUNK`]) or
    /// with cliff stamps, which come last, as a triangle mesh.
    Field {
        field: Arc<crate::HeightfieldDesc>,
        chunks: usize,
        stamps: bool,
    },
    /// A voxel grid by chunk, the empty ones without a collider.
    Voxels(Arc<crate::voxels::VoxelGrid>),
}

/// What `c` is made of; `None` when one rapier collider suffices.
pub(super) fn many(c: &Collider, shared: &Shared) -> Result<Option<Many>> {
    if c.instances != 0 {
        return Ok(None);
    }
    if c.shape == SHAPE_VOXELS {
        return Ok(Some(Many::Voxels(shared.voxels.get(c.mesh)?.clone())));
    }
    if super::DIM == 2 || c.shape != SHAPE_HEIGHTFIELD {
        return Ok(None);
    }
    let Some(field) = shared.heightfields.get(&c.mesh) else {
        return Ok(None);
    };
    let (cx, cz) = crate::field_chunks(field.columns, field.rows);
    let chunks = (cx * cz) as usize;
    let stamps = !field.stamps.is_empty();
    Ok((chunks > 1 || stamps).then(|| Many::Field {
        field: field.clone(),
        chunks,
        stamps,
    }))
}

impl Many {
    /// How many colliders it can have.
    pub(super) fn parts(&self) -> usize {
        match self {
            Many::Field { chunks, stamps, .. } => chunks + usize::from(*stamps),
            Many::Voxels(grid) => grid.chunks(),
        }
    }

    /// Whether an edit can rebuild a part of it alone.
    pub(super) fn chunked(&self) -> bool {
        !matches!(self, Many::Field { chunks: 1, .. })
    }

    /// Where part `k` stands when the whole does at `at`.
    pub(super) fn stands(&self, k: u32, scale: Vec3, at: rp::Pose) -> rp::Pose {
        match self {
            Many::Field { field, chunks, .. } if *chunks > 1 && (k as usize) < *chunks => {
                at * pose(crate::chunk_offset(field, scale, k), Quat::IDENTITY)
            }
            _ => at,
        }
    }

    /// Part `k` of static `s`, which stands at `at`; `None` for one that
    /// holds nothing.
    pub(super) fn part(
        &self,
        s: &Static,
        k: u32,
        at: rp::Pose,
        shared: &mut Shared,
    ) -> Result<Option<rp::ColliderBuilder>> {
        let (c, entity) = (&s.collider, s.entity);
        let named = |e: Error| e.context(format!("entity {entity}"));
        checked(c).map_err(named)?;
        let size = s.scale.abs();
        let shape = match self {
            Many::Field { chunks, .. } if k as usize == *chunks => {
                field_stamps_shape(c.mesh, size, shared)
            }
            Many::Field { chunks: 1, .. } => shape(c, s.scale, shared).map(Some),
            Many::Field { .. } => chunk_shape(c.mesh, k, size, shared).map(Some),
            Many::Voxels(grid) => voxels::chunk(grid, size, k),
        };
        let Some(shape) = shape.map_err(named)? else {
            return Ok(None);
        };
        let mut b = builder(c, shape, self.stands(k, s.scale, at), entity, 0.0);
        if matches!(self, Many::Field { .. }) {
            b.user_data |= USER_DATA_HEIGHTFIELD_BIT;
        }
        Ok(Some(b))
    }
}

/// Refuses a collider whose numbers rapier cannot take.
fn checked(c: &Collider) -> Result<()> {
    for (what, x) in [
        ("friction", c.friction),
        ("restitution", c.restitution),
        ("density", c.density),
        ("contactSkin", c.contact_skin),
    ] {
        if !(x >= 0.0 && x.is_finite()) {
            return Err(invalid(what, x));
        }
    }
    Ok(())
}

pub(super) fn groups(c: &Collider) -> rp::InteractionGroups {
    rp::InteractionGroups::new(
        rp::Group::from_bits_retain(c.layers),
        rp::Group::from_bits_retain(c.mask),
        rp::InteractionTestMode::And,
    )
}

pub(super) fn solver_groups(c: &Collider) -> rp::InteractionGroups {
    let mem = if c.solver_layers != 0 {
        c.solver_layers
    } else {
        c.layers
    };
    let fil = if c.solver_mask != 0 {
        c.solver_mask
    } else {
        c.mask
    };
    rp::InteractionGroups::new(
        rp::Group::from_bits_retain(mem),
        rp::Group::from_bits_retain(fil),
        rp::InteractionTestMode::And,
    )
}

pub(super) fn combine_rule(code: u32) -> rp::CoefficientCombineRule {
    match code {
        COMBINE_MIN => rp::CoefficientCombineRule::Min,
        COMBINE_MULTIPLY => rp::CoefficientCombineRule::Multiply,
        COMBINE_MAX => rp::CoefficientCombineRule::Max,
        _ => rp::CoefficientCombineRule::Average,
    }
}

/// A collider builder at `local` (relative to its body, or the world pose of
/// a static collider). `body_mass` > 0 overrides the density; `< 0` forces
/// zero mass (used when mass properties are placed on the body directly).
/// Sensor colliders always carry zero mass.
pub(super) fn collider(
    c: &Collider,
    scale: Vec3,
    local: rp::Pose,
    entity: Entity,
    body_mass: f32,
    shared: &mut Shared,
) -> Result<rp::ColliderBuilder> {
    checked(c).map_err(|e| e.context(format!("entity {entity}")))?;
    let shape = shape(c, scale, shared).map_err(|e| e.context(format!("entity {entity}")))?;
    Ok(builder(c, shape, local, entity, body_mass))
}

/// [`collider`] with its shape built.
fn builder(
    c: &Collider,
    shape: rp::SharedShape,
    local: rp::Pose,
    entity: Entity,
    body_mass: f32,
) -> rp::ColliderBuilder {
    let mut b = rp::ColliderBuilder::new(shape)
        .position(local)
        .friction(c.friction)
        .friction_combine_rule(combine_rule(c.friction_combine))
        .restitution(c.restitution)
        .restitution_combine_rule(combine_rule(c.restitution_combine))
        .contact_skin(c.contact_skin)
        .sensor(c.sensor)
        .collision_groups(groups(c))
        .solver_groups(solver_groups(c))
        .enabled(c.enabled)
        .user_data(entity.to_bits() as u128);
    b = if c.sensor || body_mass < 0.0 {
        b.density(0.0)
    } else if body_mass > 0.0 {
        b.mass(body_mass)
    } else {
        b.density(c.density)
    };
    if c.sensor {
        // A sensor also notices kinematic and static colliders.
        b = b.active_collision_types(rp::ActiveCollisionTypes::all());
    }
    b
}

/// Mass properties of a solid collider shape at `mass` (> 0) or `density`.
pub(super) fn collider_mass_props(
    shape: &rp::SharedShape,
    density: f32,
    mass: f32,
) -> rp::MassProperties {
    if mass > 0.0 {
        let mut mp = shape.mass_properties(1.0);
        mp.set_mass(mass, true);
        mp
    } else {
        shape.mass_properties(density)
    }
}

pub(crate) fn local_pose(c: &Collider, scale: Vec3) -> rp::Pose {
    // Each instance already applies the offset and rotation in its own frame.
    if c.instances != 0 {
        return rp::Pose::IDENTITY;
    }
    pose(c.offset * scale, c.quaternion)
}
