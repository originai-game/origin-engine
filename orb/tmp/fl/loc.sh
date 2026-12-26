export XDG_RUNTIME_DIR=/tmp; cd /tmp/fl; rm -f locdone
env CELL=0.2 SUB=2 VISC=1 BULK=false WIDE=0.9 SLOPE=0.08333 WAVE=1.2 W=64 H=36 TICKS=520 ONLY=60,170,460,500,520 timeout 1500 /tmp/tank/tank-n /tmp/fl/loc > /tmp/fl/loc.log 2>&1; echo "done $?" > locdone
