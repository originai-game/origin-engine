F='0.1:falls;3.0:screenshot:end.png;3.1:quit'
D='0.1:detail;3.0:screenshot:end.png;3.1:quit'
run falls-old-1 cache "$F"
run falls-new-1 '' "$F"
run falls-old-2 cache "$F"
run falls-new-2 '' "$F"
run detail-old cache "$D"
run detail-new '' "$D"
