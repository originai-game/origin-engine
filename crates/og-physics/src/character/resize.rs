//! Clearance-checked capsule edits, shared by native and script callers.

use super::*;

impl PhysicsQuery {
    /// A resized capsule or box with its feet fixed in the supplied world frame.
    /// None means clearance is blocked; no world state has changed.
    pub fn resized_character_capsule(
        &self,
        entity: Entity,
        frame: Transform,
        collider: Collider,
        height: f32,
        radius: f32,
    ) -> Result<Option<Collider>> {
        self.resized_character_with_one_way(entity, frame, collider, height, radius, 0)
    }

    pub fn resized_character_with_one_way(
        &self,
        entity: Entity,
        frame: Transform,
        collider: Collider,
        height: f32,
        radius: f32,
        one_way_mask: u32,
    ) -> Result<Option<Collider>> {
        let is_capsule = collider.shape == SHAPE_CAPSULE;
        let is_box = collider.shape == SHAPE_BOX;
        if (!is_capsule && !is_box)
            || !height.is_finite()
            || height < 0.0
            || !radius.is_finite()
            || radius <= 0.0
        {
            return Err(Error::new(
                ErrorKind::Invalid,
                "resizeCharacter requires a capsule or box collider, finite height >= 0 and radius > 0",
            ));
        }
        let scale = frame.scale.abs();
        let flat = {
            #[cfg(feature = "dim2")]
            {
                lock(&self.shared).sim2.is_some()
            }
            #[cfg(not(feature = "dim2"))]
            {
                false
            }
        };
        let radial = if flat { scale.x } else { scale.x.max(scale.z) };
        if scale.y <= 0.0 || radial <= 0.0 {
            return Err(Error::new(
                ErrorKind::Invalid,
                "resizeCharacter requires nonzero collider scale",
            ));
        }
        let (resized, old_h, new_h, shape) = if is_capsule {
            let rise =
                (height - collider.height) * 0.5 * scale.y + (radius - collider.radius) * radial;
            let resized = Collider {
                height,
                radius,
                offset: collider.offset + Vec3::Y * (rise / frame.scale.y),
                ..collider
            };
            let shape = ShapeDesc {
                shape: SHAPE_CAPSULE,
                height: height * scale.y,
                radius: radius * radial,
                ..ShapeDesc::default()
            };
            (resized, collider.height, height, shape)
        } else {
            let old_h = collider.size.y;
            let new_h = height.max(1e-4);
            let rise = (new_h - old_h) * 0.5 * scale.y;
            let resized = Collider {
                size: Vec3::new(
                    radius * 2.0,
                    new_h,
                    if flat { collider.size.z } else { radius * 2.0 },
                ),
                offset: collider.offset + Vec3::Y * (rise / frame.scale.y),
                ..collider
            };
            let shape = ShapeDesc {
                shape: SHAPE_BOX,
                size: Vec3::new(
                    radius * 2.0 * scale.x,
                    new_h * scale.y,
                    if flat {
                        collider.size.z * scale.z.max(1e-4)
                    } else {
                        radius * 2.0 * scale.z
                    },
                ),
                ..ShapeDesc::default()
            };
            (resized, old_h, new_h, shape)
        };
        let q = unit(frame.quaternion);
        let centre = |c: Collider| frame.position + q * (c.offset * frame.scale);
        let filter = QueryFilter {
            mask: collider.mask & !one_way_mask,
            exclude: Some(entity),
            ..QueryFilter::default()
        };
        if new_h > old_h {
            let old_top = centre(collider) + q * Vec3::Y * (old_h * scale.y * 0.5);
            let distance = if is_capsule {
                (new_h - old_h) * scale.y + (radius - collider.radius) * radial
            } else {
                (new_h - old_h) * scale.y
            };
            if distance > 0.0
                && self
                    .shape_cast(&ShapeCastDesc {
                        shape: ShapeDesc {
                            shape: SHAPE_SPHERE,
                            radius: radius * radial,
                            ..ShapeDesc::default()
                        },
                        position: old_top,
                        rotation: q,
                        direction: q * Vec3::Y,
                        max_distance: distance,
                        filter,
                    })?
                    .is_some()
            {
                return Ok(None);
            }
        }
        if !self
            .overlap(&OverlapDesc {
                shape,
                position: centre(resized),
                rotation: q,
                filter,
            })?
            .is_empty()
        {
            return Ok(None);
        }
        Ok(Some(resized))
    }
}

/// Resize a controller's capsule or box collider, preserving its feet and refusing blocked
/// growth. The next sync edits the existing Rapier collider without rebuilding
/// its body, so contacts, velocity and joints survive a crouch/stand cycle.
pub fn resize_character(
    world: &mut World,
    physics: &PhysicsSystem,
    entity: Entity,
    height: f32,
    radius: f32,
) -> Result<bool> {
    let one_way_mask = if let Ok(p) = world.get::<PlatformerController>(entity) {
        p.one_way_mask
    } else if world.get::<CharacterController>(entity).is_ok() {
        0
    } else {
        return Err(Error::new(
            ErrorKind::Invalid,
            "resizeCharacter requires a character controller",
        ));
    };
    let mat = world.matrix_world(entity)?;
    let (scale, quaternion, position) = mat.to_scale_rotation_translation();
    let c = world.get::<Collider>(entity)?;
    let Some(c) = physics.query(world)?.resized_character_with_one_way(
        entity,
        Transform {
            position,
            quaternion,
            scale,
        },
        c,
        height,
        radius,
        one_way_mask,
    )?
    else {
        return Ok(false);
    };
    world.insert(entity, c)?;
    Ok(true)
}
