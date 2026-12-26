deadline=$(( $(date +%s) + 700 ))
run every '' "0.1:lip;8:screenshot:a.png;12:quit"
run few '' "0.1:lip;8:screenshot:a.png;12:quit" --capture-only
run none '' "0.1:lip;12:quit" --no-render
for r in every few none; do echo "$r $(grep -oE '"(hash|ticks)":"?[0-9a-f]+' $out/$r.json | tr '\n' ' ') rendered $(grep -oE '"rendered":[0-9]+' $out/$r.json)"; done > $out/hashes.txt
