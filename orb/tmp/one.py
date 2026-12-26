p='/home/user/workspace/repo/crates/og-render-data/shaders/water_optics.wgsl'; s=open(p).read()
def r(a,b):
    global s
    assert s.count(a)==1,a; s=s.replace(a,b)
r('''    let last = atan((reach - near) / off);
''','''    let last = atan((reach - near) / off);
    // Its shadow is asked for once, where it gives the most.
    var given = vec3<f32>(0.0);
    var most = 0.0;
    var where = p;
''')
r('''      e *= light_visibility(ShadowLight(light, false), at, up, OFF_SURFACE);
''','')
r('''      sum += e * exp(-m.taken * (s + crossed)) * (once + again) * step;
    }
''','''      let gives = e * exp(-m.taken * (s + crossed)) * (once + again) * step;
      given += gives;
      if (luma(gives) > most) { most = luma(gives); where = at; }
    }
    if (most > 0.0) { sum += given * light_visibility(ShadowLight(light, false), where, up, OFF_SURFACE); }
''')
s=s.replace('var where = p;','var peak = p;').replace('where = at;','peak = at;').replace('false), where,','false), peak,')
open(p,'w').write(s)
