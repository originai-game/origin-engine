deadline=$(( $(date +%s) + 1000 ))
V="7.5:screenshot:a2.png;11.5:screenshot:a3.png:pass=final+albedo+lighting+normal;13.6:screenshot:b1.png;14.6:screenshot:b2.png;15.6:screenshot:b3.png;15.7:quit"
run banks '' "$V"
run banksair air "$V"
run bankscurtain curtain "$V"
