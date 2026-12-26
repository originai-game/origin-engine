deadline=$(( $(date +%s) + 1000 ))
SIZE=3840x2160 run still4k '' "4.0:quit"
SIZE=3840x2160 run banks4k '' "15.7:quit"
run still '' "0.1:screenshot:t0.1.png;3.0:screenshot:t3.png;4.0:quit"
run banks '' "7.5:screenshot:a2.png;12.9:screenshot:a3.png;13.6:screenshot:b1.png;14.6:screenshot:b2.png;15.6:screenshot:b3.png;15.7:quit"
