//! The class resolver a host gives its tree ([`Tree::set_resolver`]): a
//! pack's theme, variants, images and effects, for a UI box of
//! a size. Every host makes it here, from what it knows of its surface, so
//! a class resolves the same wherever the tree runs.
//!
//! [`Tree::set_resolver`]: crate::tree::Tree::set_resolver

use crate::classes::{ClassMeta, Classes, Env, StyleResolver, is_ultrawide, nine_slice};
use crate::pack::Pack;
use crate::record::{Record, Rgba};
use crate::tree::Resolve;
use og_draw::paint::PaintMaterial;
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// The text roles, as a theme's `fontFamily` names them.
pub const FONT_ROLES: [&str; 5] = ["sans", "display", "mono", "rounded", "title"];

/// What a resolver is made for.
pub struct ResolverDesc<'a> {
    /// The engine's default UI pack (shared icons, glyphs, shapes, sounds, design tokens).
    pub pack: Pack,
    /// Each text role's CSS family list ([`FONT_ROLES`]), where the host
    /// configured fonts; all empty keeps the theme's.
    pub font_roles: [String; FONT_ROLES.len()],
    /// The surface's `prefers-contrast: more`.
    pub high_contrast: bool,
    pub touch: bool,
    pub reduce_motion: bool,
    pub rtl: bool,
    /// The UI box, CSS px.
    pub window: [f32; 2],
    /// The pack images' texture slots by `src`.
    pub slots: &'a BTreeMap<String, u32>,
    /// The pack's loaded materials and effects by `src`.
    pub materials: BTreeMap<String, PaintMaterial>,
    pub effects: BTreeMap<String, u64>,
    /// The pack's images, materials and effects the game's bundle does not
    /// hold, by `src`.
    pub left_out: &'a BTreeSet<String>,
    /// Why a class the resolver resolved draws nothing, for the host to log.
    pub missed: Rc<RefCell<Vec<String>>>,
    /// Set when a class the resolver resolved reads the window's exact
    /// size (`w-screen`, `h-[16vh]`): then every resize resolves again.
    /// Never cleared by the resolver: one set already stays set.
    pub sized: Rc<Cell<bool>>,
    /// Arbitrary viewport width thresholds (`min-[...]:`, `max-[...]:`)
    /// found while resolving classes.
    pub dynamic_widths: Rc<RefCell<Vec<f32>>>,
    /// `@container` query width thresholds, shared with the tree.
    pub container_widths: Rc<RefCell<Vec<f32>>>,
}

/// Where a UI box falls among what classes read of it: how many of the
/// theme's and arbitrary parsed widths it reaches, whether it is under 500 px
/// tall, wider than tall, its device `Breakpoint`, and whether it is ultrawide.
pub type SizeClass = (u16, bool, bool, og_ui_model::Breakpoint, bool);

pub fn size_class(widths: &[f32], dynamic: &[f32], [w, h]: [f32; 2]) -> SizeClass {
    let static_n = widths.iter().filter(|&&x| w >= x).count();
    let dynamic_n = dynamic
        .iter()
        .filter(|&&x| !widths.contains(&x) && w >= x)
        .count();
    (
        (static_n + dynamic_n) as u16,
        h < 500.0,
        w > h,
        og_ui_model::Breakpoint::of(w, h),
        is_ultrawide(w, h),
    )
}

fn sync_thresholds(dst: &RefCell<Vec<f32>>, src: &[f32]) {
    if src.is_empty() {
        return;
    }
    let mut dst = dst.borrow_mut();
    let mut added = false;
    for &w in src {
        if !dst.contains(&w) {
            dst.push(w);
            added = true;
        }
    }
    if added {
        dst.sort_by(f32::total_cmp);
    }
}

/// `theme` (a pack's, as JSON) with its text roles' `fontFamily` lists
/// replaced by `roles`: what `font-sans`, `font-display`, `font-mono`,
/// `font-rounded` and `font-title` give a text. All empty keeps the theme's.
pub fn themed(theme: String, roles: &[String; FONT_ROLES.len()]) -> String {
    if roles.iter().all(String::is_empty) {
        return theme;
    }
    let Ok(Value::Object(mut t)) = serde_json::from_str::<Value>(&theme) else {
        return theme;
    };
    let families = t
        .entry("fontFamily")
        .or_insert_with(|| Value::Object(Default::default()));
    if let Value::Object(f) = families {
        for (key, list) in FONT_ROLES.into_iter().zip(roles) {
            f.insert(key.into(), Value::String(list.clone()));
        }
    }
    Value::Object(t).to_string()
}

struct PackStyleResolver {
    classes: RefCell<Classes>,
    env: Env,
    sized: Rc<Cell<bool>>,
    missed: Rc<RefCell<Vec<String>>>,
    dynamic_widths: Rc<RefCell<Vec<f32>>>,
    container_widths: Rc<RefCell<Vec<f32>>>,
}

impl StyleResolver for PackStyleResolver {
    fn resolve(&self, class: &str, style: &str, states: u16, data: &str) -> Record {
        let env = Env { states, ..self.env };
        let mut c = self.classes.borrow_mut();
        let record = c.record_data(class, style, &env, data);
        self.missed.borrow_mut().extend(c.take_missed());
        self.sized.set(self.sized.get() || c.sized());
        sync_thresholds(&self.dynamic_widths, c.widths());
        sync_thresholds(&self.container_widths, c.container_widths());
        record
    }

    fn class_meta(&self, class: &str) -> ClassMeta {
        let mut c = self.classes.borrow_mut();
        let meta = c.class_meta(class);
        self.sized.set(self.sized.get() || c.sized());
        sync_thresholds(&self.dynamic_widths, c.widths());
        sync_thresholds(&self.container_widths, c.container_widths());
        meta
    }

    fn tone(&self, role: &str) -> Rgba {
        self.classes.borrow().tone(role)
    }
}

/// The op nodes' class resolver for `desc`, and the widths its theme
/// breaks at.
pub fn resolver(desc: ResolverDesc<'_>) -> (Resolve, Vec<f32>) {
    let ResolverDesc {
        pack,
        font_roles,
        high_contrast,
        touch,
        reduce_motion,
        rtl,
        window,
        slots,
        materials,
        effects,
        left_out,
        missed,
        sized,
        dynamic_widths,
        container_widths,
    } = desc;
    // Tailwind's breakpoints (1rem = 16 px), the size classes' 600 and a
    // pack's own.
    let mut widths = vec![600.0, 640.0, 768.0, 1024.0, 1280.0, 1536.0];
    widths.extend(pack.compiled_theme_ref().breakpoints.values().copied());
    let slots = slots.clone();
    // Build Classes directly from the compiled theme (zero JSON for default pack).
    let classes = RefCell::new({
        let compiled = pack
            .compiled_theme(high_contrast)
            .with_font_roles(&font_roles);
        let mut classes = Classes::from_compiled(&compiled);
        // `nine-<name>`: the pack's images, their textures loaded ahead.
        classes.set_images(
            pack.images()
                .iter()
                .map(|(name, image)| {
                    let slot = slots.get(&image.src).copied().unwrap_or(0);
                    (name.clone(), nine_slice(image, slot))
                })
                .collect(),
        );
        classes.set_effects(
            &pack,
            |src| materials.get(src).copied(),
            |src| effects.get(src).copied(),
        );
        classes.set_left_out(&pack, left_out);
        let (kf_indices, _) = pack.keyframe_tables();
        classes.set_keyframes(kf_indices);
        classes
    });
    // The active locale's direction, coarse pointer, and reduced motion.
    let env = Env {
        window,
        touch,
        reduce_motion,
        rtl,
        ..Default::default()
    };
    let resolve: Resolve = Box::new(PackStyleResolver {
        classes,
        env,
        sized,
        missed,
        dynamic_widths,
        container_widths,
    });
    (resolve, widths)
}
