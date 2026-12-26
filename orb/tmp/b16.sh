cd /home/user/workspace/repo; git checkout -q --detach water-lamps
bash /tmp/build2.sh water-lamps waters-l6
export XDG_RUNTIME_DIR=/tmp; rm -rf /tmp/water-optics/sb3
/tmp/water-optics/waters-l6 /tmp/water-optics/sb3 small eye-glacial-sunk,eye-glacial-above,eye-murky-sunk,eye-glacial-line,glacial-lamps > /tmp/sb3.log 2>&1
echo DONE >> /tmp/sb3.log
