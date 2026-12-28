//! What a crowd is made of (og.anim.crowdMakeup): the bodies, pieces and
//! colours each member is dealt by its seed, and the layers it is drawn in.
//!
//! A member is one layer for its body, one more for each colour its body's
//! materials are dealt, and the same for each piece it has on. A layer is an
//! [`og_render::Crowd`] of its own, shared with every other member that has
//! it on: draws grow with the pieces there are, not with the ways they
//! combine, and each layer has its own cards, which hold their depth, so far
//! off a man still wears what he does near by. A piece fixed to a bone is
//! skinned whole to that one joint and takes the body's bakes.
use super::individuals::Individual;
use super::models::{crowd_part, ensure_skinned_meshes};
use super::*;
use crate::present::extract::{ModelLods, Parts};
use og_core::hash::{mix64, unit24_of64};
use rustc_hash::FxHashMap;

/// A material no colour and no piece names.
pub(crate) const UNNAMED: u8 = u8::MAX;
/// The most materials a makeup's colours and `hides` name.
pub(crate) const MOST_NAMES: usize = 64;

pub(crate) struct Makeup {
    pub bodies: Vec<Body>,
    pub slots: Vec<Slot>,
    /// The colours dealt to each of the first materials named
    /// ([`Dressed::names`]); those after only hide.
    pub colours: Vec<Vec<Vec3>>,
    /// The least and the most of each.
    pub height: [f32; 2],
    pub girth: [f32; 2],
    pub mud: [f32; 2],
    pub dust: [f32; 2],
}

/// A model of a makeup.
pub(crate) struct Dressed {
    pub asset: u64,
    /// The name each of its parts' materials has among the makeup's, or
    /// [`UNNAMED`].
    pub names: Vec<u8>,
}

pub(crate) struct Body {
    pub model: Dressed,
    pub weight: f32,
    pub skeleton: u64,
    /// Its lowest and highest joint at rest, in the model's units.
    pub stands: [f32; 2],
    /// Its own clips, by name.
    pub clips: Vec<(String, u64)>,
}

pub(crate) struct Slot {
    pub none: f32,
    pub pieces: Vec<Piece>,
}

pub(crate) struct Piece {
    pub model: Dressed,
    pub weight: f32,
    /// By body, the joint it is fixed to and its place in that joint's bind
    /// space, in the model's; empty when it is skinned as the bodies are.
    pub fixed: Vec<Option<(u32, Mat4)>>,
    /// Its size against its model's.
    pub scale: f32,
    /// A bit a body it fits, and a bit a name it hides.
    pub fits: u64,
    pub hides: u64,
}

/// What one member is dealt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Dealt {
    pub body: usize,
    /// The slots that hold something, and which piece.
    pub pieces: Vec<(u16, u16)>,
    pub hidden: u64,
    pub mud: f32,
    pub dust: f32,
    seed: u64,
}

/// One of `weights`, by `unit` (0 to 1). `None`: all are 0.
fn pick(unit: f32, weights: impl Iterator<Item = f32> + Clone) -> Option<usize> {
    let total: f32 = weights.clone().sum();
    let mut left = unit * total;
    let mut last = None;
    for (i, w) in weights.enumerate().filter(|(_, w)| *w > 0.0) {
        last = Some(i);
        left -= w;
        if left < 0.0 {
            break;
        }
    }
    last
}

impl Makeup {
    pub fn deal(&self, seed: u64) -> Dealt {
        // (Its own stream, so what he wears does not follow from his height.)
        let seed = mix64(mix64(seed.wrapping_add(1)) ^ 0x3a5_4c09);
        let unit = |k: u64| unit24_of64(mix64(seed ^ k.wrapping_mul(0x9e37_79b9_7f4a_7c15)));
        let within = |k: u64, [lo, hi]: [f32; 2]| lo + (hi - lo) * unit(k);
        let body = pick(unit(1), self.bodies.iter().map(|b| b.weight)).unwrap_or(0);
        let mut hidden = 0;
        let mut pieces = Vec::with_capacity(self.slots.len());
        for (s, slot) in self.slots.iter().enumerate() {
            let fitting = slot.pieces.iter().map(|p| match p.fits >> body & 1 {
                0 => 0.0,
                _ => p.weight,
            });
            // (Nothing comes last, after the pieces.)
            let own = pick(unit(16 + s as u64), fitting.chain([slot.none]));
            if let Some(p) = own.filter(|&p| p < slot.pieces.len()) {
                hidden |= slot.pieces[p].hides;
                pieces.push((s as u16, p as u16));
            }
        }
        Dealt {
            body,
            pieces,
            hidden,
            mud: within(2, self.mud),
            dust: within(3, self.dust),
            seed,
        }
    }

    /// The colour the materials of name `name` take on what was dealt `d`.
    fn colour(&self, d: &Dealt, name: u8) -> Vec3 {
        match self.colours.get(name as usize) {
            Some(c) if !c.is_empty() => {
                let k =
                    mix64(d.seed ^ (0x1000 + u64::from(name)).wrapping_mul(0x9e37_79b9_7f4a_7c15));
                c[((unit24_of64(k) * c.len() as f32) as usize).min(c.len() - 1)]
            }
            _ => Vec3::ONE,
        }
    }

    /// Every model it is made of.
    pub fn models(&self) -> impl Iterator<Item = u64> + '_ {
        let pieces = self.slots.iter().flat_map(|s| &s.pieces);
        let models = (self.bodies.iter().map(|b| &b.model)).chain(pieces.map(|p| &p.model));
        models.map(|m| m.asset)
    }

    /// The colour the layer of the materials of name `name` takes.
    fn layer_colour(&self, name: u8) -> u8 {
        if (name as usize) < self.colours.len() {
            name
        } else {
            UNNAMED
        }
    }

    /// The colour of part `k` of the body `d` was dealt; `None` where what
    /// it wears hides the part.
    pub fn bare(&self, d: &Dealt, k: usize) -> Option<Vec3> {
        let name = (self.model(d, None).names.get(k)).map_or(UNNAMED, |&n| n);
        let hidden = name != UNNAMED && d.hidden >> name & 1 == 1;
        (!hidden).then(|| self.colour(d, name))
    }

    /// The layer of `piece` (or the body) that takes `colour`. Two who are
    /// dealt the same parts of it share it, whatever else is hidden on them.
    fn layer(&self, makeup: u64, d: &Dealt, piece: Option<(u16, u16)>, colour: u8) -> LayerKey {
        let own = (self.model(d, piece).names.iter())
            .filter(|&&n| n != UNNAMED && self.layer_colour(n) == colour)
            .fold(0, |bits, &n| bits | 1u64 << n);
        LayerKey {
            makeup,
            body: d.body as u16,
            piece,
            hidden: if piece.is_none() { d.hidden & own } else { 0 },
            colour,
        }
    }

    /// How high above its origin the mud `d` was dealt reaches: from its
    /// soles to over its knee, by how tall its body stands.
    pub(super) fn mud_line(&self, d: &Dealt) -> f32 {
        let [low, high] = self.bodies[d.body].stands;
        low + (0.055 + 0.305 * d.mud) * (high - low)
    }

    fn model(&self, d: &Dealt, piece: Option<(u16, u16)>) -> &Dressed {
        match piece {
            None => &self.bodies[d.body].model,
            Some((s, p)) => &self.slots[s as usize].pieces[p as usize].model,
        }
    }
}

/// One layer: the parts of a body or a piece that take one colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct LayerKey {
    makeup: u64,
    body: u16,
    piece: Option<(u16, u16)>,
    /// The names hidden of those its own parts have.
    hidden: u64,
    /// The colour's name, or [`UNNAMED`].
    colour: u8,
}

/// A layer as crowds draw it, kept from frame to frame.
pub(crate) struct Layer {
    parts: Vec<og_render::CrowdPart>,
    errors: Vec<f32>,
    /// The sphere about it at rest.
    center: Vec3,
    radius: f32,
    /// The joint all of it is fixed to.
    joint: Option<u32>,
    /// The meshes made for it alone.
    own: Vec<MeshHandle>,
    /// Whether its materials can be baked to cards.
    carded: bool,
}

/// The layers made so far and where the frame's crowds hold them.
#[derive(Default)]
pub(crate) struct Layers {
    made: FxHashMap<LayerKey, Option<Layer>>,
    /// The sphere about a layer over all of a clip.
    reach: FxHashMap<(LayerKey, u32), (Vec3, f32)>,
    /// The frame's crowds, by layer, card and shadow.
    pub rows: FxHashMap<RowKey, usize>,
}

type RowKey = (LayerKey, bool, bool, Option<(u32, [u32; 8])>);

impl Layers {
    /// Drops every layer: a model's meshes or a clip's bakes changed.
    pub fn forget(&mut self, scene: &mut og_render::RenderScene) {
        for layer in self.made.drain().filter_map(|(_, l)| l) {
            for mesh in layer.own {
                scene.remove_mesh(mesh);
            }
        }
        self.reach.clear();
        self.rows.clear();
    }
}

/// The models and their levels as the frame's extraction holds them.
#[derive(Clone, Copy)]
pub(crate) struct Models<'a> {
    pub parts: &'a IdMap<u64, Parts>,
    pub lods: &'a IdMap<u64, ModelLods>,
}

/// Makes the layer `key` names.
fn make(
    rs: &mut RenderState,
    makeup: &Makeup,
    dealt: &Dealt,
    key: LayerKey,
    models: Models,
) -> Option<Layer> {
    let model = makeup.model(dealt, key.piece);
    let parts = models.parts.get(&model.asset)?;
    let lods = models.lods.get(&model.asset);
    let mine = |k: usize| {
        let name = model.names.get(k).copied().unwrap_or(UNNAMED);
        let covered = name != UNNAMED && key.hidden >> name & 1 == 1;
        !covered && makeup.layer_colour(name) == key.colour
    };
    let piece = key
        .piece
        .map(|(s, p)| &makeup.slots[s as usize].pieces[p as usize]);
    let RenderState { scene, fx, geo, .. } = rs;
    let info = fx.models.get(&model.asset)?;
    let mut own = Vec::new();
    let mut out = Vec::new();
    let mut joint = None;
    let (mut center, mut radius) = lods.map_or((Vec3::ZERO, 0.0), |l| (l.center, l.radius));
    let mut scale = 1.0;
    match piece.filter(|p| !p.fixed.is_empty()) {
        Some(piece) => {
            let (at, place) = piece.fixed[dealt.body]?;
            joint = Some(at);
            scale = piece.scale;
            let most = og_render::MAX_CROWD_LEVELS;
            let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
            for (k, &(mesh, material, local)) in parts.iter().enumerate().filter(|(k, _)| mine(*k))
            {
                let coarser = lods.and_then(|l| l.parts.get(k)).map_or(&[][..], |l| l);
                let mut levels = Vec::new();
                let chain = std::iter::once(mesh).chain(coarser.iter().map(|l| l.0));
                for level in chain.take(most) {
                    geo.make_level(scene, level);
                    let Some(source) = scene.mesh(level).filter(|m| !m.vertices.is_empty()) else {
                        break;
                    };
                    let fixed = crate::world::assets::placed_data(source, &[place * local]);
                    for v in &fixed.vertices {
                        (lo, hi) = (lo.min(v.position.into()), hi.max(v.position.into()));
                    }
                    let n = fixed.vertices.len();
                    let skin = SkinData {
                        joints: vec![[at as u16, 0, 0, 0]; n],
                        weights: vec![[1.0, 0.0, 0.0, 0.0]; n],
                    };
                    levels.push(scene.add_skinned_mesh(fixed, skin));
                }
                own.extend(levels.iter().copied());
                if !levels.is_empty() {
                    let of = |k2| lods.map_or(material, |l| l.material(k, k2, material));
                    out.push(og_render::CrowdPart {
                        level_materials: (0..levels.len()).map(of).collect(),
                        levels,
                        material,
                    });
                }
            }
            (center, radius) = ((lo + hi) * 0.5, (hi - lo).length() * 0.5);
        }
        None => {
            let skin = fx.skins.get_mut(&info.id)?;
            let (meshes, levels) = ensure_skinned_meshes(scene, info, skin, info.prim_mesh.len());
            let shown = parts.iter().enumerate().filter(|(k, _)| mine(*k));
            out.extend(shown.filter_map(|(k, p)| crowd_part(info, meshes, levels, lods, k, p)));
        }
    }
    if out.is_empty() {
        return None;
    }
    let levels = out.iter().map(|p| p.levels.len()).max().unwrap_or(1);
    let errors = match lods {
        Some(l) if levels > 1 => (0..levels).map(|k| l.mesh_error(k) * scale).collect(),
        _ => vec![0.0],
    };
    let carded = super::models::carded(scene, out.iter().map(|p| p.material));
    Some(Layer {
        parts: out,
        errors,
        center,
        radius,
        joint,
        own,
        carded,
    })
}

/// The sphere about a layer fixed to `joint` as `clip` carries it about.
fn swept(clip: &og_render::BakedClip, joint: u32, center: Vec3, radius: f32) -> (Vec3, f32) {
    let (mut lo, mut hi, mut most) = (Vec3::MAX, Vec3::MIN, 0.0f32);
    for frame in clip.frames.chunks_exact(clip.joints.max(1) as usize) {
        let Some(m) = frame.get(joint as usize) else {
            continue;
        };
        let at = m.transform_point3(center);
        (lo, hi) = (lo.min(at), hi.max(at));
        most = most.max(m.x_axis.truncate().length());
    }
    if lo.x > hi.x {
        return (center, radius);
    }
    // (A wider stride of the clip has the same cards: a hand more.)
    let about = (hi - lo).length() * 0.5;
    ((lo + hi) * 0.5, about * 1.1 + radius * most.max(1e-3))
}

/// What a member stands as: its place, pose and own look, and the clip whose
/// cards show it.
pub(super) struct Standing {
    pub member: og_render::CrowdMember,
    pub shown: u32,
    pub cast: bool,
}

/// Puts a member in the crowds of each of its layers. `cards`: the sphere
/// about the body and how its cards are baked, where it has any.
pub(super) fn dress(
    rs: &mut RenderState,
    (handle, makeup, dealt): (u64, &Makeup, &Dealt),
    models: Models,
    stands: &Standing,
    cards: Option<(Vec3, f32, og_render::CrowdImpostor)>,
) {
    let mirrored = og_render::mirrors(&stands.member.transform);
    let on = std::iter::once(None).chain(dealt.pieces.iter().copied().map(Some));
    for piece in on {
        let model = makeup.model(dealt, piece);
        // Each colour among its parts, once.
        let mut seen = [0u64; 4];
        for &name in model.names.iter() {
            let colour = makeup.layer_colour(name);
            let (word, bit) = (colour as usize / 64, 1u64 << (colour % 64));
            if seen[word] & bit != 0 {
                continue;
            }
            seen[word] |= bit;
            let key = makeup.layer(handle, dealt, piece, colour);
            if !rs.fx.layers.made.contains_key(&key) {
                let layer = make(rs, makeup, dealt, key, models);
                rs.fx.layers.made.insert(key, layer);
            }
            let RenderState { scene, fx, .. } = &mut *rs;
            let Layers { made, reach, rows } = &mut fx.layers;
            let Some(Some(layer)) = made.get(&key) else {
                continue;
            };
            let card = cards.filter(|_| layer.carded).map(|(center, radius, set)| {
                let (views, frames, size, elevation) = set.resolved();
                let Some(joint) = layer.joint else {
                    return (
                        center,
                        radius,
                        og_render::CrowdImpostor {
                            clip: stands.shown,
                            ..set
                        },
                    );
                };
                let clip = &scene.objects.baked_clips[stands.shown as usize];
                let (at, r) = *reach
                    .entry((key, stands.shown))
                    .or_insert_with(|| swept(clip, joint, layer.center, layer.radius));
                // As many pixels to the metre as the body has.
                let share = (size as f32 * r / radius.max(1e-3)).ceil() as u32;
                let size = share.next_multiple_of(8).clamp(16, size);
                let set = og_render::CrowdImpostor {
                    clip: stands.shown,
                    views,
                    frames,
                    size,
                    elevation,
                };
                (at, r, set)
            });
            let row = (
                key,
                stands.cast,
                mirrored,
                card.map(|(c, r, set)| {
                    let (views, frames, size, elevation) = set.resolved();
                    let bits = [c.x, c.y, c.z, r, elevation].map(f32::to_bits);
                    (
                        set.clip,
                        [
                            bits[0], bits[1], bits[2], bits[3], bits[4], views, frames, size,
                        ],
                    )
                }),
            );
            let crowds = &mut scene.objects.crowds;
            let at = *rows.entry(row).or_insert_with(|| {
                let (center, radius) = card.map_or((layer.center, layer.radius), |c| (c.0, c.1));
                crowds.push(og_render::Crowd {
                    parts: layer.parts.clone(),
                    errors: layer.errors.clone(),
                    center,
                    radius,
                    impostor: card.map(|c| c.2),
                    cast_shadows: stands.cast,
                    ..Default::default()
                });
                crowds.len() - 1
            });
            let mut member = stands.member;
            member.fx.tint *= makeup.colour(dealt, colour);
            crowds[at].members.push(member);
        }
    }
}

impl Makeup {
    /// `seed`'s own size, shade and gait.
    pub fn individual(&self, seed: u64, variation: f32) -> Individual {
        Individual::sized(seed, variation, Some([self.height, self.girth]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dressed() -> Dressed {
        Dressed {
            asset: 1,
            names: vec![0, 1],
        }
    }

    fn piece(weight: f32, fits: u64, hides: u64) -> Piece {
        Piece {
            model: dressed(),
            weight,
            fixed: Vec::new(),
            scale: 1.0,
            fits,
            hides,
        }
    }

    /// Ways this could fail: a piece goes to a body it does not fit or its
    /// weight is not kept there, one slot's deal decides another's, a hidden
    /// material shows, or a seed is not the same man twice.
    #[test]
    fn a_deal_keeps_to_the_weights_and_to_what_fits() {
        let body = |weight| Body {
            model: dressed(),
            weight,
            skeleton: 1,
            stands: [0.0, 1.8],
            clips: Vec::new(),
        };
        let makeup = Makeup {
            bodies: vec![body(3.0), body(1.0)],
            slots: vec![
                Slot {
                    none: 1.0,
                    pieces: vec![piece(1.0, 0b01, 0b10), piece(2.0, 0b11, 0)],
                },
                Slot {
                    none: 0.0,
                    pieces: vec![piece(1.0, 0b11, 0), piece(1.0, 0b11, 0)],
                },
            ],
            colours: vec![vec![Vec3::X, Vec3::Y]],
            height: [1.0; 2],
            girth: [1.0; 2],
            mud: [0.2, 0.6],
            dust: [0.0; 2],
        };
        let n = 8000;
        let crowd: Vec<Dealt> = (0..n).map(|s| makeup.deal(s)).collect();
        assert_eq!(crowd[11], makeup.deal(11));
        let share = |f: &dyn Fn(&Dealt) -> bool, of: &dyn Fn(&Dealt) -> bool| {
            let among = crowd.iter().filter(|d| of(d)).count() as f32;
            crowd.iter().filter(|d| of(d) && f(d)).count() as f32 / among
        };
        let near = |a: f32, b: f32| assert!((a - b).abs() < 0.03, "{a} for {b}");
        near(share(&|d| d.body == 0, &|_| true), 0.75);
        let wears = |s: u16, p: u16| move |d: &Dealt| d.pieces.contains(&(s, p));
        // Of the first body's: 1 to 2 to 1 (nothing); of the second's, 2 to 1.
        near(share(&wears(0, 0), &|d| d.body == 0), 0.25);
        near(share(&wears(0, 1), &|d| d.body == 0), 0.5);
        assert!(!crowd.iter().any(|d| d.body == 1 && wears(0, 0)(d)));
        near(share(&wears(0, 1), &|d| d.body == 1), 2.0 / 3.0);
        // Whatever the first slot dealt, the second is even.
        near(share(&wears(1, 0), &wears(0, 1)), 0.5);
        assert!(crowd.iter().all(|d| (d.hidden == 0b10) == wears(0, 0)(d)));
        near(
            share(&|d| makeup.colour(d, 0) == Vec3::X, &wears(1, 1)),
            0.5,
        );
        assert!(crowd.iter().all(|d| makeup.colour(d, 1) == Vec3::ONE));
        assert!(
            crowd
                .iter()
                .all(|d| (0.2..=0.6).contains(&d.mud) && d.dust == 0.0)
        );
    }

    /// Ways this could fail: a helmet over the hair splits the cloth's layer,
    /// which has none, or a body without hair; or the bare head and the
    /// covered one share a layer.
    #[test]
    fn a_layer_is_split_only_by_what_is_hidden_of_its_own() {
        // Cloth and skin are coloured; hair and beard only hidden.
        let (cloth, skin, hair, beard) = (0, 1, 2, 3);
        let body = |names: Vec<u8>| Body {
            model: Dressed { asset: 1, names },
            weight: 1.0,
            skeleton: 1,
            stands: [0.0, 1.8],
            clips: Vec::new(),
        };
        let makeup = Makeup {
            bodies: vec![
                body(vec![cloth, skin, hair, UNNAMED]),
                body(vec![cloth, skin]),
            ],
            slots: vec![Slot {
                none: 1.0,
                pieces: vec![piece(1.0, 0b11, 1 << hair), piece(1.0, 0b11, 1 << beard)],
            }],
            colours: vec![vec![Vec3::X], vec![Vec3::Y]],
            height: [1.0; 2],
            girth: [1.0; 2],
            mud: [0.0; 2],
            dust: [0.0; 2],
        };
        let crowd: Vec<Dealt> = (0..200).map(|s| makeup.deal(s)).collect();
        let layers = |body: usize, colour: u8| {
            let on = crowd.iter().filter(|d| d.body == body);
            let keys = on.map(|d| makeup.layer(7, d, None, colour));
            keys.collect::<rustc_hash::FxHashSet<_>>().len()
        };
        assert_eq!([layers(0, cloth), layers(0, skin)], [1, 1]);
        // With its hair and without; no beard was modelled on it.
        assert_eq!(layers(0, UNNAMED), 2);
        assert_eq!([layers(1, cloth), layers(1, skin)], [1, 1]);
    }

    /// A giant's mud reaches as far up him as a man's up a man.
    #[test]
    fn mud_lies_by_the_bodys_own_height() {
        let body = |stands| Body {
            model: dressed(),
            weight: 1.0,
            skeleton: 1,
            stands,
            clips: Vec::new(),
        };
        let makeup = Makeup {
            // A man, a giant, and one in centimetres about his hips.
            bodies: vec![body([0.0, 1.8]), body([0.0, 9.0]), body([-90.0, 90.0])],
            slots: Vec::new(),
            colours: Vec::new(),
            height: [1.0; 2],
            girth: [1.0; 2],
            mud: [0.0; 2],
            dust: [0.0; 2],
        };
        let line = |body, mud| {
            let d = Dealt {
                body,
                mud,
                ..makeup.deal(1)
            };
            makeup.mud_line(&d)
        };
        for mud in [0.0, 0.5, 1.0] {
            let share = line(0, mud) / 1.8;
            assert!((0.05..0.37).contains(&share), "{share}");
            assert!((line(1, mud) / 9.0 - share).abs() < 1e-5);
            assert!(((line(2, mud) + 90.0) / 180.0 - share).abs() < 1e-5);
        }
    }

    /// The sphere of a sword's cards holds it wherever the arm carries it.
    #[test]
    fn a_fixed_pieces_sphere_holds_it_all_through_the_clip() {
        let turn = |a: f32| {
            Mat4::from_quat(og_core::math::quat_from_axis_angle(Vec3::Z, a))
                * Mat4::from_translation(Vec3::X)
        };
        let clip = og_render::BakedClip {
            joints: 1,
            frames: (0..9).map(|k| turn(k as f32 * 0.35)).collect(),
            of: None,
        };
        let (center, radius) = (Vec3::new(0.5, 0.0, 0.0), 0.4);
        let (at, r) = swept(&clip, 0, center, radius);
        for m in clip.frames.iter() {
            assert!(m.transform_point3(center).distance(at) + radius <= r + 1e-4);
        }
        assert!(r < 2.4, "{r}");
    }
}
