deadline=$(( $(date +%s) + 700 ))
export OG_FLUID_DUMP=$out/dump OG_FLUID_DUMP_EVERY=120 OG_DIAG_FLUID=1; mkdir -p $OG_FLUID_DUMP
run dump '' "4.2:quit"; unset OG_FLUID_DUMP
run still '' "0.1:screenshot:t0.1.png;1.5:screenshot:t1.5.png;4.0:quit"
OG_DIAG_VF=leaf run leaf '' "3.0:quit"
run banks '' "7.0:screenshot:a2.png;11.5:screenshot:a3.png;13.6:screenshot:b1.png;14.6:screenshot:b2.png;15.6:screenshot:b3.png;15.7:quit"
