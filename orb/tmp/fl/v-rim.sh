deadline=$(( $(date +%s) + 700 ))
sub(){ printf '%s\n=>\n%s\n' "$2" "$3" > /tmp/$1; }
sub nofilm "o.s.roughness = mix(o.s.roughness, 0.06, beach.y * (1.0 - snow));" ""
sub dry "let surf_wet = max(beach.x, beach.y);" "beach = vec2<f32>(0.0); let surf_wet = 0.0;"
sub nospec "let lit_spec = spec *" "let lit_spec = 0.0 * spec *"
sub nofoam "let a = f.opacity *" "let a = 0.0 * f.opacity *"
sub noheld "held = smoothstep(0.0, lap_height(length(flow)), depth_under);" "held = 1.0;"
sub nowater "held = smoothstep(0.0, lap_height(length(flow)), depth_under);" "held = 0.0;"
c="0.1:shore;40:screenshot:a.png;40.1:quit"
run rim-as '' "$c"
for v in nofilm dry nospec nofoam noheld nowater; do OG_SUB=/tmp/$v run rim-$v '' "$c"; done
