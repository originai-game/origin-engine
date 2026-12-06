//! Component spawn bundles (`()` and tuples of up to eight [`Reflect`] components).

use crate::registry::{Registry, SchemaId};
use og_core::Result;
use og_core::reflect::Reflect;

/// Values a spawn takes: `()` or a tuple of up to eight reflected values.
pub trait Bundle {
    #[doc(hidden)]
    fn encode(self, encoder: &mut BundleEncoder<'_>) -> Result<()>;
}

/// Collects a bundle's packed components (an implementation detail of [`Bundle`]).
pub struct BundleEncoder<'r> {
    registry: &'r Registry,
    out: Vec<(SchemaId, Vec<u8>)>,
}

impl BundleEncoder<'_> {
    pub fn push<T: Reflect>(&mut self, value: &T) -> Result<()> {
        let id = self.registry.id_of::<T>()?;
        self.out.push((id, self.registry.encode(id, value)?));
        Ok(())
    }
}

pub(crate) fn encode_bundle<B: Bundle>(
    registry: &Registry,
    bundle: B,
) -> Result<Vec<(SchemaId, Vec<u8>)>> {
    let mut encoder = BundleEncoder {
        registry,
        out: Vec::new(),
    };
    bundle.encode(&mut encoder)?;
    Ok(encoder.out)
}

impl Bundle for () {
    fn encode(self, _: &mut BundleEncoder<'_>) -> Result<()> {
        Ok(())
    }
}

macro_rules! bundle_tuple {
    ($($name:ident),+) => {
        impl<$($name: Reflect),+> Bundle for ($($name,)+) {
            #[allow(non_snake_case)]
            fn encode(self, encoder: &mut BundleEncoder<'_>) -> Result<()> {
                let ($($name,)+) = self;
                $(encoder.push(&$name)?;)+
                Ok(())
            }
        }
    };
}

bundle_tuple!(A);
bundle_tuple!(A, B);
bundle_tuple!(A, B, C);
bundle_tuple!(A, B, C, D);
bundle_tuple!(A, B, C, D, E);
bundle_tuple!(A, B, C, D, E, F);
bundle_tuple!(A, B, C, D, E, F, G);
bundle_tuple!(A, B, C, D, E, F, G, H);
