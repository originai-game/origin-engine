bash /tmp/build2.sh water-light-3 waters-l4b; cp /tmp/sh.log /tmp/sh-a.log
bash /tmp/build2.sh water-lamps waters-l6
export XDG_RUNTIME_DIR=/tmp
rm -rf /tmp/water-optics/sa /tmp/water-optics/sb
/tmp/water-optics/waters-l4b /tmp/water-optics/sa small eye-coastal,eye-lake,eye-glacial,coastal-lamps,glacial-lamps > /tmp/sa.log 2>&1
/tmp/water-optics/waters-l6 /tmp/water-optics/sb small eye-coastal,eye-lake,eye-glacial,coastal-lamps,glacial-lamps > /tmp/sb.log 2>&1
echo DONE >> /tmp/sb.log
