p='/home/user/workspace/repo/crates/og-env/src/river/channel.rs'
s=open(p).read()
import re
a=s.index("    // A smooth trough, falling 0.75 in 100"); b=s.index("        let stations: Vec<Station> = (0..=20)",a)
s=s[:a]+"""    // A smooth trough that falls 0.75 in 100, as fast as Manning's 0.035
    // has it run, laid at 0, 15, 30 and 45 degrees.
    let (length, width, depth, slope, speed) = (160.0f32, 8.0f32, 0.84f32, 0.0075f32, 2.203);
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let ways = [(1., 0.), (0.965_926, 0.258_819), (0.866_025, 0.5), (half, half)];
    for way in ways.map(Vec2::from) {
"""+s[b:]
s=s.replace('"{degrees}: {tenths:?}"','"{way}: {tenths:?}"')
open(p,'w').write(s)
