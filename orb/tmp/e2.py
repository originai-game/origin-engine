p='crates/og-render/src/systems/water/shore.rs'
s=open(p).read()
s=s.replace('''    // The reach below the fall, then the one above it; no third.
''','''    // The reach below the fall, its pool on to under the lip, then the
    // reach above it; no fourth.
''')
s=s.replace('''    assert_eq!(rows[3], [0.0, -70.0, 0.0, -30.0]);
    assert_eq!(rows[4][..3], [12.0, 12.0, 2.0]);
    assert_eq!(rows[7][2], 0.0);
''','''    assert_eq!(rows[3], [0.0, -30.0, 0.0, -29.8]);
    assert_eq!(rows[4][..3], [0.0, 0.0, 2.0]);
    assert_eq!(rows[6], [0.0, -70.0, 0.0, -30.0]);
    assert_eq!(rows[7][..3], [12.0, 12.0, 2.0]);
    assert_eq!(rows[10][2], 0.0);
''')
open(p,'w').write(s)
