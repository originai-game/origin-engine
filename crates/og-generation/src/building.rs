use og_api::wire;
use og_core::form::Form;
use og_core::glam::DVec3;

fn role_of(r: wire::BuildingRole) -> og_shape::generators::building::Role {
    use og_shape::generators::building::Role;
    match r {
        wire::BuildingRole::Hall => Role::Hall,
        wire::BuildingRole::Living => Role::Living,
        wire::BuildingRole::Kitchen => Role::Kitchen,
        wire::BuildingRole::Bedroom => Role::Bedroom,
        wire::BuildingRole::Store => Role::Store,
        wire::BuildingRole::Stair => Role::Stair,
    }
}

fn furniture(f: &wire::BuildingFurniture) -> og_shape::generators::building::Furniture {
    og_shape::generators::building::Furniture {
        pieces: f.pieces.iter().map(|p| (p.kind, p.weight)).collect(),
        width: f.width,
        depth: f.depth,
        height: f.height,
        up: f.up,
        front: f.front,
    }
}

pub(crate) fn masonry(m: &wire::MasonryDesc) -> og_shape::generators::masonry::Masonry {
    og_shape::generators::masonry::Masonry {
        course: m.course,
        length: m.length,
        vary: m.vary,
        bed: m.bed,
        joint: m.joint,
        recess: m.recess,
        ease: m.ease,
        rough: m.rough,
        relief: m.relief,
        chip: m.chip,
        chip_size: m.chip_size,
        snap: m.snap,
        bite: m.bite,
        tone: m.tone,
        hue: m.hue,
        turn: m.turn,
        form: Form::LIFE,
    }
}

fn stonework(s: &wire::StoneworkDesc) -> og_shape::generators::building::Stonework {
    use og_shape::generators::building;
    building::Stonework {
        laid: masonry(&s.masonry),
        ring: s.ring,
        ruin: s.ruin.as_ref().map(|r| building::Ruin {
            broken: r.broken.iter().map(|p| p.as_dvec2()).collect(),
            left: r.left,
        }),
    }
}

fn leaf_make(l: &wire::BuildingLeafMake) -> og_shape::generators::building::LeafMake {
    og_shape::generators::building::LeafMake {
        board: l.board,
        ledges: l.ledges,
        iron: l.iron,
    }
}

fn chimneys(c: &wire::BuildingChimneys) -> og_shape::generators::building::Chimneys {
    og_shape::generators::building::Chimneys {
        count: c.count,
        width: c.width,
        depth: c.depth,
        height: c.height,
        inset: c.inset,
        cap: c.cap,
        projection: c.projection,
        pots: c.pots,
        pot_height: c.pot_height,
        pot_radius: c.pot_radius,
        label: c.label.clone(),
        pot_label: c.pot_label.clone(),
    }
}

/// The generator's building from its IDL desc (`og.procgen.building`'s and a
/// cooked `file.buildings`' shared reading).
pub fn building_of(
    d: &wire::BuildingDesc,
) -> Result<og_shape::generators::building::Building, String> {
    use og_core::glam::DVec2;
    use og_shape::generators::building as b;
    let index = |v: u32, n: usize, what: &str| {
        ((v as usize) < n)
            .then_some(v as usize)
            .ok_or_else(|| format!("{what} {v} names none of {n}"))
    };
    let size = |s: &wire::BuildingSize| match s {
        wire::BuildingSize::Abs => b::Size::Abs,
        wire::BuildingSize::Fill => b::Size::Fill,
        wire::BuildingSize::Repeat => b::Size::Repeat,
    };
    let ground = d.ground.as_ref().map(|g| b::Ground {
        spacing: DVec2::new(g.spacing_x, g.spacing_z),
        start: DVec2::new(g.start_x, g.start_z),
        columns: g.columns as usize,
        rows: g.rows as usize,
        heights: g.heights.clone(),
    });
    let facades = d
        .facades
        .iter()
        .map(|f| {
            f.parts
                .iter()
                .map(|p| b::FacadePart {
                    size: size(&p.size),
                    length: p.length,
                    opening: p.opening.map(|o| o as usize),
                })
                .collect()
        })
        .collect();
    let interior = match &d.interior {
        None => None,
        Some(i) => Some(b::Interior {
            rooms: i.rooms.clone(),
            partition: i.partition,
            door: index(i.door, d.openings.len(), "interior.door: opening")?,
            loops: i.loops,
            stairs: i.stairs.as_ref().map(|s| b::Stairs {
                room: s.room as usize,
                width: s.width,
                riser: s.riser,
                tread: s.tread,
                open: s.open,
                spiral: s.spiral.as_ref().map(|sp| b::Spiral {
                    newel: sp.newel,
                    open: sp.open,
                    turn: match sp.turn {
                        wire::BuildingTurn::Either => b::Turn::Either,
                        wire::BuildingTurn::Clockwise => b::Turn::Clockwise,
                        wire::BuildingTurn::Counterclockwise => b::Turn::Counterclockwise,
                    },
                    thickness: sp.thickness,
                    headroom: sp.headroom,
                }),
            }),
            furnish: i
                .furnish
                .iter()
                .map(|f| b::Furnish {
                    roles: f.roles.iter().map(|r| role_of(*r)).collect(),
                    rooms: f.rooms.clone().unwrap_or_default(),
                    from: f.from,
                    to: f.to,
                    at: match f.at {
                        wire::BuildingFurnishAt::Wall => b::FurnishAt::Wall,
                        wire::BuildingFurnishAt::Corner => b::FurnishAt::Corner,
                        wire::BuildingFurnishAt::Middle => b::FurnishAt::Middle,
                        wire::BuildingFurnishAt::Ceiling => b::FurnishAt::Ceiling,
                    },
                    main: furniture(&f.main),
                    satellites: f
                        .satellites
                        .iter()
                        .map(|s| b::Satellite {
                            piece: furniture(&s.piece),
                            side: match s.side {
                                wire::BuildingGroupSide::Front => b::Side::Front,
                                wire::BuildingGroupSide::Back => b::Side::Back,
                                wire::BuildingGroupSide::Left => b::Side::Left,
                                wire::BuildingGroupSide::Right => b::Side::Right,
                            },
                            facing: match s.facing {
                                wire::BuildingGroupFacing::Toward => b::Facing::Toward,
                                wire::BuildingGroupFacing::Along => b::Facing::Along,
                            },
                            offset: s.offset,
                            gap: s.gap,
                        })
                        .collect(),
                    count: f.count,
                    clear: f.clear,
                })
                .collect(),
        }),
    };
    Ok(b::Building {
        form: og_core::form::Form::LIFE,
        footprint: d
            .footprint
            .iter()
            .map(|p| DVec2::new(f64::from(p.x), f64::from(p.y)))
            .collect(),
        plot: d
            .plot
            .iter()
            .map(|p| DVec2::new(f64::from(p.x), f64::from(p.y)))
            .collect(),
        faces: Vec::new(),
        joined: Vec::new(),
        seed: u64::from(d.seed),
        ground,
        foundation: b::Foundation {
            level: match d.foundation.level {
                wire::BuildingLevel::Lowest => b::Level::Lowest,
                wire::BuildingLevel::Highest => b::Level::Highest,
                wire::BuildingLevel::Mean => b::Level::Mean,
                wire::BuildingLevel::Fixed => b::Level::Fixed,
            },
            height: d.foundation.height,
            plinth: d.foundation.plinth,
            depth: d.foundation.depth,
        },
        storeys: d
            .storeys
            .iter()
            .map(|s| b::Storey {
                height: s.height,
                inset: s.inset,
                slab: s.slab,
                rooms: s.rooms.clone().unwrap_or_default(),
            })
            .collect(),
        wall: d.wall,
        stonework: d.stonework.as_ref().map(stonework),
        openings: d
            .openings
            .iter()
            .map(|o| b::Opening {
                width: o.width,
                height: o.height,
                sill: o.sill,
                rise: o.rise,
                kind: o.kind,
                depth: o.depth,
                dressing: o.dressing.as_ref().map(|d| {
                    let t = |t: &Option<wire::BuildingTrim>| {
                        t.as_ref().map(|t| b::Trim {
                            height: t.height,
                            projection: t.projection,
                            overhang: t.overhang,
                        })
                    };
                    b::Dressing {
                        frame: d.frame,
                        frame_depth: d.frame_depth,
                        inset: d.inset,
                        fill: match d.fill {
                            wire::BuildingFill::None => b::Fill::None,
                            wire::BuildingFill::Glass => b::Fill::Glass,
                            wire::BuildingFill::Leaf => b::Fill::Leaf,
                        },
                        leaf: leaf_make(&d.leaf.clone().unwrap_or_default()),
                        bars: [d.mullions, d.transoms],
                        bar: d.bar,
                        sill: t(&d.sill),
                        lintel: t(&d.lintel),
                        canopy: t(&d.canopy),
                    }
                }),
            })
            .collect(),
        facades,
        uses: d
            .uses
            .iter()
            .map(|u| b::FacadeUse {
                facade: u.facade as usize,
                from: u.from,
                to: u.to,
                sides: match u.sides {
                    wire::BuildingSides::All => b::Sides::All,
                    wire::BuildingSides::Front => b::Sides::Front,
                    wire::BuildingSides::Back => b::Sides::Back,
                    wire::BuildingSides::Sides => b::Sides::Sides,
                },
            })
            .collect(),
        roof: b::Roof {
            kind: match d.roof.kind {
                wire::BuildingRoofKind::Flat => b::RoofKind::Flat,
                wire::BuildingRoofKind::Gable => b::RoofKind::Gable,
                wire::BuildingRoofKind::Hip => b::RoofKind::Hip,
                wire::BuildingRoofKind::Gambrel => b::RoofKind::Gambrel,
                wire::BuildingRoofKind::Mansard => b::RoofKind::Mansard,
                wire::BuildingRoofKind::Shed => b::RoofKind::Shed,
            },
            angle: d.roof.angle,
            upper: d.roof.upper,
            rise: d.roof.rise,
            overhang: d.roof.overhang,
            thickness: d.roof.thickness,
            parapet: d.roof.parapet,
            coping: d.roof.coping,
            chimneys: Some(chimneys(&d.roof.chimneys.clone().unwrap_or_default())),
        },
        interior,
        steps: b::Steps {
            riser: d.steps.riser,
            tread: d.steps.tread,
            margin: d.steps.margin,
        },
        corner: d.corner,
        courses: d
            .courses
            .iter()
            .map(|c| b::Course {
                label: c.label.clone(),
                from: c.from,
                to: c.to,
                bottom: c.bottom,
                height: c.height,
                projection: c.projection,
            })
            .collect(),
        quoins: d.quoins.as_ref().map(|q| b::Quoins {
            long: q.long,
            short: q.short,
            height: q.height,
            gap: q.gap,
            projection: q.projection,
        }),
    })
}

pub fn og_procgen_building(desc: Option<&[u8]>) -> Result<wire::BuildingResult, String> {
    use og_shape::generators::building as b;
    let d: wire::BuildingDesc = wire::decode(desc, "desc")?;
    let built = b::build(&building_of(&d)?)?;
    let flat3 = |v: &[[f32; 3]]| v.iter().flatten().copied().collect::<Vec<f32>>();
    let shape = |m: &og_shape::generators::Mesh| wire::BuildingShape {
        positions: flat3(&m.positions),
        indices: m.indices.clone(),
    };
    let v3 = |p: DVec3| p.as_vec3();
    Ok(wire::BuildingResult {
        parts: built
            .parts
            .iter()
            .map(|(label, m)| wire::BuildingPart {
                label: label.clone(),
                mesh: wire::SplineMesh {
                    positions: flat3(&m.positions),
                    normals: flat3(&m.normals),
                    uvs: m.uvs.iter().flatten().copied().collect(),
                    indices: m.indices.clone(),
                },
                colors: (!m.colors.is_empty())
                    .then(|| m.colors.iter().flatten().copied().collect()),
            })
            .collect(),
        collision: shape(&built.collision),
        walkable: shape(&built.walkable),
        pieces: built
            .pieces
            .iter()
            .map(|p| wire::BuildingPiece {
                kind: p.kind,
                position: v3(p.position),
                yaw: p.yaw,
                width: p.width,
                height: p.height,
                storey: p.storey,
            })
            .collect(),
        unplaced: (built.unplaced.iter())
            .map(|u| wire::BuildingUnplaced {
                rule: u.rule,
                storey: u.storey,
                room: u.room,
                groups: u.groups,
                why: match u.why {
                    b::Unfit::Size => wire::BuildingUnfit::Size,
                    b::Unfit::Window => wire::BuildingUnfit::Window,
                    b::Unfit::Door => wire::BuildingUnfit::Door,
                    b::Unfit::Stairs => wire::BuildingUnfit::Stairs,
                    b::Unfit::Group => wire::BuildingUnfit::Group,
                    b::Unfit::Front => wire::BuildingUnfit::Front,
                    b::Unfit::Way => wire::BuildingUnfit::Way,
                },
            })
            .collect(),
        rooms: built
            .rooms
            .iter()
            .map(|r| wire::BuildingRoom {
                storey: r.storey,
                room: r.room,
                role: match r.role {
                    b::Role::Hall => wire::BuildingRole::Hall,
                    b::Role::Living => wire::BuildingRole::Living,
                    b::Role::Kitchen => wire::BuildingRole::Kitchen,
                    b::Role::Bedroom => wire::BuildingRole::Bedroom,
                    b::Role::Store => wire::BuildingRole::Store,
                    b::Role::Stair => wire::BuildingRole::Stair,
                },
                floor: r.floor,
                polygon: r.polygon.iter().map(|q| q.as_vec2()).collect(),
            })
            .collect(),
        doors: built
            .doors
            .iter()
            .map(|r| wire::BuildingDoor {
                storey: r.storey,
                a: r.rooms[0],
                b: r.rooms[1],
                position: v3(r.position),
                width: r.width,
                leaf: r.leaf.as_ref().map(|l| {
                    let mesh = |m: &og_shape::generators::Mesh| wire::SplineMesh {
                        positions: flat3(&m.positions),
                        normals: flat3(&m.normals),
                        uvs: m.uvs.iter().flatten().copied().collect(),
                        indices: m.indices.clone(),
                    };
                    wire::BuildingLeaf {
                        position: v3(l.position),
                        yaw: l.yaw,
                        width: l.width,
                        height: l.height,
                        thickness: l.thickness,
                        mesh: mesh(&l.mesh),
                        iron: mesh(&l.iron),
                    }
                }),
            })
            .collect(),
        outward: built
            .outward
            .iter()
            .map(|o| wire::BuildingOutward {
                opening: o.opening,
                r#use: match o.r#use {
                    b::OutwardUse::Door => wire::BuildingOutwardUse::Door,
                    b::OutwardUse::Window => wire::BuildingOutwardUse::Window,
                    b::OutwardUse::Shop => wire::BuildingOutwardUse::Shop,
                },
                storey: o.storey,
                room: o.room,
                wall: o.wall,
                position: v3(o.position),
                yaw: o.yaw,
                width: o.width,
                height: o.height,
            })
            .collect(),
        walls: built
            .walls
            .iter()
            .map(|w| wire::BuildingWall {
                storey: w.storey,
                from: v3(w.from),
                to: v3(w.to),
                yaw: w.yaw,
                top: w.top,
                eave: w.eave.map(|e| wire::BuildingEave {
                    height: e.height,
                    out: e.out,
                    depth: e.depth,
                }),
            })
            .collect(),
        floor: built.floor,
        top: built.top,
    })
}

pub fn og_procgen_modular(desc: Option<&[u8]>) -> Result<wire::ModularResult, String> {
    use og_shape::generators::building::modular as m;
    let d: wire::ModularDesc = wire::decode(desc, "desc")?;
    let at = |a: &wire::ModularAt| match a {
        wire::ModularAt::Floor => m::At::Floor,
        wire::ModularAt::Ceiling => m::At::Ceiling,
        wire::ModularAt::Wall => m::At::Wall,
        wire::ModularAt::CornerIn => m::At::CornerIn,
        wire::ModularAt::CornerOut => m::At::CornerOut,
        wire::ModularAt::Threshold => m::At::Threshold,
        wire::ModularAt::Stairs => m::At::Stairs,
    };
    let laid = m::lay(&m::Grid {
        seed: d.seed as u64,
        width: d.width,
        depth: d.depth,
        levels: d.levels,
        cells: d.cells.iter().map(|&v| v as u32).collect(),
        turns: d.turns,
        size: d.size,
        storey: d.storey,
        space: d.space,
        stairs: d.stairs,
        rules: d
            .rules
            .iter()
            .map(|r| m::Rule {
                at: at(&r.at),
                inside: r.inside.clone(),
                outside: r.outside.clone(),
                pieces: r
                    .pieces
                    .iter()
                    .map(|p| m::Pick {
                        kind: p.kind,
                        weight: p.weight,
                    })
                    .collect(),
            })
            .collect(),
        shell: d.shell.as_ref().map(|s| m::Shell {
            slab: s.slab,
            riser: s.riser,
        }),
    })?;
    let flat3 = |v: &[[f32; 3]]| v.iter().flatten().copied().collect::<Vec<f32>>();
    let shape = |m: &og_shape::generators::Mesh| wire::BuildingShape {
        positions: flat3(&m.positions),
        indices: m.indices.clone(),
    };
    Ok(wire::ModularResult {
        pieces: laid
            .pieces
            .iter()
            .map(|p| wire::ModularPiece {
                kind: p.kind,
                at: match p.at {
                    m::At::Floor => wire::ModularAt::Floor,
                    m::At::Ceiling => wire::ModularAt::Ceiling,
                    m::At::Wall => wire::ModularAt::Wall,
                    m::At::CornerIn => wire::ModularAt::CornerIn,
                    m::At::CornerOut => wire::ModularAt::CornerOut,
                    m::At::Threshold => wire::ModularAt::Threshold,
                    m::At::Stairs => wire::ModularAt::Stairs,
                },
                position: p.position.as_vec3(),
                yaw: -(p.turns as f64) * std::f64::consts::FRAC_PI_2,
                turns: p.turns as u32,
                level: p.level,
                x: p.cell[0],
                z: p.cell[1],
            })
            .collect(),
        parts: laid
            .parts
            .iter()
            .map(|(label, m)| wire::BuildingPart {
                label: label.clone(),
                mesh: wire::SplineMesh {
                    positions: flat3(&m.positions),
                    normals: flat3(&m.normals),
                    uvs: m.uvs.iter().flatten().copied().collect(),
                    indices: m.indices.clone(),
                },
                colors: None,
            })
            .collect(),
        collision: shape(&laid.collision),
        walkable: shape(&laid.walkable),
    })
}
