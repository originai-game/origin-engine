rm -f /tmp/fl/donel; . /tmp/fl/bfn.sh; b water-local og-render --lib lo; cd /tmp
XDG_RUNTIME_DIR=/tmp/xdg timeout 1500 /tmp/fl/lo debris_does_not --include-ignored --nocapture > /tmp/fl/lo1.log 2>&1; XDG_RUNTIME_DIR=/tmp/xdg true; echo d > /tmp/fl/donel
