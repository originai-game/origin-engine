deadline=$(( $(date +%s) + 1200 ))
cat > /tmp/sub-nodis <<'E'
  let md = pack_motion_depth(in.now, in.prev);
  if (through_open_end(below)) { discard; }
=>
  let md = pack_motion_depth(in.now, in.prev);
E
for r in 0 1; do for v in inland corner bridge; do for m in asis nodis nowrite; do
  unset OG_SUB OG_DW; [ $m = nodis ] && export OG_SUB=/tmp/sub-nodis; [ $m = nowrite ] && export OG_DW=0
  run $v.$m-$r '' "0.1:$v;7:quit"
done; done; done
