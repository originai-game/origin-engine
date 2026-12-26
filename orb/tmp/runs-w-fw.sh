deadline=$(( $(date +%s) + 500 ))
export OG_FLUID_DUMP=$out/dump OG_FLUID_DUMP_EVERY=120; mkdir -p $OG_FLUID_DUMP
run dump '' "4.2:quit"; unset OG_FLUID_DUMP
for r in a b; do run still$r '' "3.0:quit"; OG_DIAG_VF=perm run perm$r '' "3.0:quit"; done
OG_DIAG_VF=atom run atom '' "3.0:quit"
