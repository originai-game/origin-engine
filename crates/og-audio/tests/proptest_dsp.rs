//! Property-based DSP stability tests for `og-audio`:
//! Hostile sample blocks (NaN, ±Inf, subnormals, extreme magnitudes) and hostile
//! filter/reverb/compressor parameters must never panic and must emit strictly
//! finite output samples (no permanent NaN latching).

use og_audio::dsp::{Band, Biquad, Compressor, Delay, Drive, Hrtf, OnePole, Reverb};
use proptest::prelude::*;

fn hostile_f32() -> impl Strategy<Value = f32> {
    prop_oneof![
        Just(f32::NAN),
        Just(f32::INFINITY),
        Just(f32::NEG_INFINITY),
        Just(0.0f32),
        Just(-0.0f32),
        Just(1e-40f32), // subnormal
        Just(-1e-40f32),
        Just(1e30f32),
        Just(-1e30f32),
        -2.0f32..2.0,
    ]
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        cases: 256,
        ..ProptestConfig::default()
    })]

    #[test]
    fn filters_and_dynamics_stay_finite_under_hostile_samples_and_params(
        cutoff in hostile_f32(),
        q in hostile_f32(),
        gain_db in hostile_f32(),
        high in any::<bool>(),
        samples in prop::collection::vec((hostile_f32(), hostile_f32()), 8..64),
    ) {
        let rate = 48_000.0;

        let mut op = OnePole::default();
        op.set(cutoff, rate, 4);
        let mut bq = Biquad::default();
        bq.set(cutoff, high, rate);
        let mut eq = Biquad::default();
        eq.set_band(Band::Peak, cutoff, gain_db, q, rate);
        let mut delay = Delay::default();
        delay.set(cutoff, q, gain_db, rate);
        let mut drive = Drive::default();
        drive.set(cutoff, q);
        let mut comp = Compressor::default();
        comp.set(gain_db, q, cutoff, 0.05, 0.0, rate);

        for (l, r) in samples {
            let (ol, or) = op.process(l, r);
            if op.on() {
                prop_assert!(ol.is_finite() && or.is_finite(), "OnePole non-finite: {ol}, {or}");
            }
            let (bl, br) = bq.process(l, r);
            if bq.on() {
                prop_assert!(bl.is_finite() && br.is_finite(), "Biquad non-finite: {bl}, {br}");
            }
            let (el, er) = eq.process(l, r);
            if eq.on() {
                prop_assert!(el.is_finite() && er.is_finite(), "EQ Biquad non-finite: {el}, {er}");
            }
            let (dl, dr) = delay.process(l, r);
            if delay.on() {
                prop_assert!(dl.is_finite() && dr.is_finite(), "Delay non-finite: {dl}, {dr}");
            }
            let (vl, vr) = drive.process(l, r);
            if drive.on() {
                prop_assert!(vl.is_finite() && vr.is_finite(), "Drive non-finite: {vl}, {vr}");
            }
            let (cl, cr) = comp.process(l, r);
            if l.is_finite() && r.is_finite() {
                prop_assert!(cl.is_finite() && cr.is_finite(), "Compressor non-finite: {cl}, {cr}");
            }
        }
    }

    #[test]
    fn reverb_stays_finite_under_hostile_input_and_params(
        room in hostile_f32(),
        damping in hostile_f32(),
        input in prop::collection::vec(hostile_f32(), 16..64),
    ) {
        let mut rev = Reverb::new(48_000);
        rev.set(room, damping);
        let mut out = vec![0.0f32; input.len() * 2];
        rev.process_add(&input, &mut out);
        for s in out {
            prop_assert!(s.is_finite(), "Reverb emitted non-finite sample: {s}");
        }
    }

    #[test]
    fn hrtf_stays_finite_under_hostile_directions_and_samples(
        dx in hostile_f32(),
        dy in hostile_f32(),
        dz in hostile_f32(),
        ramp in 0u32..512,
        samples in prop::collection::vec(hostile_f32(), 16..64),
    ) {
        let mut hrtf = Hrtf::new(48_000.0);
        hrtf.set([dx, dy, dz], ramp);
        for x in samples {
            let (l, r) = hrtf.process(x);
            prop_assert!(l.is_finite() && r.is_finite(), "Hrtf emitted non-finite: {l}, {r}");
        }
    }
}
