deadline=$(( $(date +%s) + 900 ))
sub(){ printf '%s\n=>\n%s\n' "$2" "$3" > /tmp/$1; }
sub nofilm "  if (beach.y > 0.0) {" "  if (false) {"
sub nofoam "let a = f.opacity *" "let a = 0.0 * f.opacity *"
sub slope "let slope = clamp(abs(sp.depth) / max(abs(sp.distance), 0.5), 0.01, 1.0);" "let slope = 0.07;"
sub nomatte "o.s.f0 *= mix(1.0, 0.15, beach.z * (1.0 - o.s.metallic));" ""
c="0.1:shore;9:screenshot:c.png;11:screenshot:d.png;11.1:quit"
run as '' "$c"
for v in nofilm nofoam slope nomatte; do OG_SUB=/tmp/$v run $v '' "$c"; grep -c "OG_SUB hit" $out/$v.err; done
