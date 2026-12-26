p='crates/og-render/src/renderer/render/pass_probes.rs'
s=open(p).read()
s=s.replace('begin(encoder, true);','begin(encoder, true, copy.is_some());')
open(p,'w').write(s)
p='crates/og-render/src/renderer/render/main_coalesce.rs'
s=open(p).read()
def sub(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a)
    s=s.replace(a,b)
sub('''    pub has_water: bool,
    pub has_water_overlays: bool,
''','''    pub has_water: bool,
    pub has_fluid: bool,
    pub has_water_overlays: bool,
''')
sub('''            switch_to(&mut segments, &mut current, next);
        }

        // 2. Non-MRT''','''            switch_to(&mut segments, &mut current, next);
            // A fluid over water refracts the scene with the water in it,
            // copied again between the two.
            if inp.has_water && inp.has_fluid {
                switch_to(&mut segments, &mut current, next);
            }
        }

        // 2. Non-MRT''')
sub('''            has_water: true,
            has_water_overlays: true,
''','''            has_water: true,
            has_fluid: false,
            has_water_overlays: true,
''',2)
sub('''    #[test]
    fn worst_case_water_oit''','''    #[test]
    fn only_a_fluid_over_water_copies_the_scene_again() {
        let count = |has_water, has_fluid| {
            MainSplitPlan::plan(MainSplitInputs {
                samples: 1,
                post_opaque_copy: true,
                has_water,
                has_fluid,
                reactive_attached: true,
                ..Default::default()
            })
            .split_count()
        };
        assert_eq!(count(true, false), 2);
        assert_eq!(count(false, true), 2);
        assert_eq!(count(true, true), 3);
    }

    #[test]
    fn worst_case_water_oit''')
sub('''[`MainTargetConfig::HdrWithReactive`] (where''','''[`MainTargetConfig::HdrWithReactive`] (where''')
open(p,'w').write(s)
