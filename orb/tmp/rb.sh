V='0.1:brink;1.7:pool;2.3:screenshot:pool.png;2.4:falls;3.0:screenshot:falls.png;3.1:brink;3.6:screenshot:brink.png;3.7:ledge;4.3:screenshot:ledge.png;4.4:quit'
run old-time1 '' '0.1:falls;2.6:screenshot:falls.png;2.7:quit' --trace "$out/old-time1-trace.json"
run old-shots '' "$V"
run old-time2 '' '0.1:falls;2.6:screenshot:falls.png;2.7:quit' --trace "$out/old-time2-trace.json"
