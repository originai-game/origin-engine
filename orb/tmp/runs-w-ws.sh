deadline=$(( $(date +%s) + 400 ))
export OG_FLUID_DUMP=$out/dump OG_FLUID_DUMP_EVERY=120; mkdir -p $OG_FLUID_DUMP
run dump '' "0.1:pass;4.2:quit"; unset OG_FLUID_DUMP
run pass '' "0.1:pass;3.0:quit"; OG_DIAG_VF=perm run perm '' "0.1:pass;3.0:quit"
