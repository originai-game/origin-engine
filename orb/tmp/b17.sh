cd /home/user/workspace/repo; git checkout -q --detach water-lamps
bash /tmp/build2.sh water-lamps waters-l6
export XDG_RUNTIME_DIR=/tmp; rm -rf /tmp/water-optics/sb5
/tmp/water-optics/waters-l6 /tmp/water-optics/sb5 small eye-glacial-sunk,eye-river-sunk,eye-glacial-line,glacial-lamps > /tmp/sb5.log 2>&1
echo DONE >> /tmp/sb5.log
