//! The class resolver a host gives its tree ([`Tree::set_resolver`]): a
//! pack's theme, variants, images and effects in a scheme, for a UI box of
//! a size. Every host makes it here, from what it knows of its surface, so
//! a class resolves the same wherever the tree runs.
//!
//! [`Tree::set_resolver`]: crate::tree::Tree::set_resolver

use crate::classes::{Classes, Env, OTHER_SCHEME, is_ultrawide, nine_slice};
use crate::pack::{Pack, Scheme};
use crate::tree::Resolve;
use og_draw::paint::PaintMaterial;
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

/// The text roles, as a theme's `fontFamily` names them.
pub const FONT_ROLES: [&str; 4] = ["sans", "display", "mono", "rounded"];

/// What a resolver is made for.
pub struct ResolverDesc<'a> {
    /// The layers merged: the default pack, a style's and seeds over it.
    pub pack: Pack,
    /// The active layout's slot overrides, over the pack's variants.
    pub layout_variants: BTreeMap<String, String>,
    /// Each text role's CSS family list ([`FONT_ROLES`]), where the host
    /// configured fonts; all empty keeps the theme's.
    pub font_roles: [String; 4],
    pub dark: bool,
    /// The surface's `prefers-contrast: more`.
    pub high_contrast: bool,
    pub touch: bool,
    pub reduce_motion: bool,
    pub rtl: bool,
    /// The UI box, CSS px.
    pub window: [f32; 2],
    /// The pack images' texture slots by `src`.
    pub slots: &'a BTreeMap<String, u32>,
    /// The pack's loaded materials and emitters by `src`.
    pub materials: BTreeMap<String, PaintMaterial>,
    pub emitters: BTreeMap<String, u64>,
    /// Set when a class the resolver resolved reads the window's exact
    /// size (`w-screen`, `h-[16vh]`): then every resize resolves again.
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
/// replaced by `roles`: what `font-sans`, `font-display`, `font-mono` and
/// `font-rounded` give a text. All empty keeps the theme's.
pub fn themed(theme: String, roles: &[String; 4]) -> String {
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

/// The op nodes' class resolver for `desc`, and the widths its theme
/// breaks at.
pub fn resolver(desc: ResolverDesc<'_>) -> (Resolve, Vec<f32>) {
    let ResolverDesc {
        pack,
        layout_variants,
        font_roles,
        dark,
        high_contrast,
        touch,
        reduce_motion,
        rtl,
        window,
        slots,
        materials,
        emitters,
        sized,
        dynamic_widths,
        container_widths,
    } = desc;
    let scheme = if dark { Scheme::Dark } else { Scheme::Light };
    // Tailwind's breakpoints (1rem = 16 px), the size classes' 600 and a
    // pack's own.
    let mut widths = vec![600.0, 640.0, 768.0, 1024.0, 1280.0, 1536.0];
    if let Some(Value::Object(b)) = pack.theme(scheme).get("breakpoints") {
        widths.extend(b.values().filter_map(Value::as_f64).map(|w| w as f32));
    }
    let slots = slots.clone();
    // The classes of the pack's theme, variants and images in a scheme.
    let make = move |scheme: Scheme| {
        // The cook checked the theme: what it left out, it reported then.
        let theme = if high_contrast {
            pack.theme_json_high_contrast(scheme)
        } else {
            pack.theme_json(scheme)
        };
        // The text roles' families as the UI's fonts are configured.
        let theme = themed(theme, &font_roles);
        let mut classes = Classes::new(Some(&theme))
            .or_else(|_| Classes::new(None))
            .expect("the default theme reads")
            .0;
        // `packClass` at runtime: `@Component.slot[.variant]` tokens, with the
        // active layout's slot overrides applied over the pack's variants.
        let mut variants = pack.variants().clone();
        variants.extend(layout_variants.clone());
        classes.set_variants(variants);
        // `nine-<name>`: the pack's images, their textures loaded ahead.
        classes.set_images(
            pack.images(scheme)
                .iter()
                .map(|(name, image)| {
                    let slot = slots.get(&image.src).copied().unwrap_or(0);
                    (name.clone(), nine_slice(image, slot))
                })
                .collect(),
        );
        classes.set_effects(
            &pack,
            scheme,
            |src| materials.get(src).copied(),
            |src| emitters.get(src).copied(),
        );
        classes
    };
    let other_scheme = if dark { Scheme::Light } else { Scheme::Dark };
    // The page's scheme's classes, and the other scheme's for a subtree
    // that names it (`scheme-dark` over dark art), made when first asked.
    let classes = RefCell::new([Some(make(scheme)), None]);
    // The active locale's direction, coarse pointer, and reduced motion.
    let env = Env {
        window,
        dark,
        touch,
        reduce_motion,
        rtl,
        ..Default::default()
    };
    // The tree asks for an entry's state records (motion's `starting:`
    // and `exit:`; the input's); the inline style lies over the classes.
    let resolve: Resolve = Box::new(move |class, style, states, data| {
        let other = states & OTHER_SCHEME != 0;
        let mut all = classes.borrow_mut();
        let c = all[usize::from(other)].get_or_insert_with(|| make(other_scheme));
        let env = Env {
            states,
            dark: dark != other,
            ..env
        };
        let record = c.record_data(class, style, &env, data);
        sized.set(c.sized());
        sync_thresholds(&dynamic_widths, c.widths());
        sync_thresholds(&container_widths, c.container_widths());
        record
    });
    (resolve, widths)
}
