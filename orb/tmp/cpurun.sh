rm -f /tmp/cpu.log; tmux new-window -d -t dev "bash /tmp/cpu.sh"
for i in $(seq 55); do grep -q EXIT /tmp/cpu.log 2>/dev/null && break; sleep 1; done; grep -E "CPU ticks|^error|EXIT|panicked" -A8 /tmp/cpu.log | cut -c1-260 | head -${1:-14}
