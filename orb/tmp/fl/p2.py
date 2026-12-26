p='/tmp/wl/crates/og-render/src/systems/water/shore.rs'
s=open(p).read()
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
r("""    let film_of = |s: (f32, u32)| {
        if height > 0.0 {
            trains.run_up(height, s.0 / s.1 as f32)
        } else {
            0.0
        }
    };""","    let film_of = |s: (f32, u32)| trains.run_up(height, s.0 / s.1 as f32);")
r("""    let trains = |height: f32| ShoreTrains {
        amplitude: 0.5 * height,
        ..ShoreTrains::default()
    };""","    let trains = |height: f32| ShoreTrains::new(2.0 * height, 1.0, 40.0);")
open(p,'w').write(s)
p='/tmp/wl/crates/og-render-data/shaders/weather_surface.wgsl'
s=open(p).read()
r("smoothstep(0.6 * film, film, h + uneven * draws)","smoothstep(0.6 * film, max(film, 1e-4), h + uneven * draws)")
open(p,'w').write(s)
