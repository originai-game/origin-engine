W='/tmp/wl/crates/'
p=W+'og-env/src/ocean.rs'; s=open(p).read()
a="""    /// the inner surf zone (where the water is shallower than the trains
    /// are high), where"""
assert a in s
s=s.replace(a,"""    /// the inner surf zone (where the beach is less deep than the trains
    /// are high: the beach's own depth, so a rock on it lifts no water), where""")
open(p,'w').write(s)
p=W+'og-env/src/shore.rs'; s=open(p).read()
a="""        assert_eq!((a.distance, a.inshore), (b.distance, b.inshore), "{at}");
"""
assert a in s
s=s.replace(a,a+"""        // The swash passes the rock at the level it has beside it.
        let [a, b] = [a, b].map(|at| still.shoaling(Some(at), &trains, 3.0).swash);
        assert!((a - b).abs() <= 0.05 * a.abs(), "{at}: {a} and {b}");
""")
s=s.replace("""    // On the rock, beside it and at the beach behind it.
""","""    let trains = ShoreTrains::new(1.0, 1.0, 40.0);
    let still = crate::ocean::Ocean {
        waves: [Default::default(); crate::ocean::OCEAN_WAVES],
    };
    // On the rock, beside it and at the beach behind it.
""")
open(p,'w').write(s)
