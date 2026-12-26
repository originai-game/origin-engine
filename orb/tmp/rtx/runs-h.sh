V='0.1:pool;1.6:screenshot:pool.png;1.7:falls;2.6:screenshot:falls.png'
OG_DIAG=0 run all '' "$V;2.7:ledge;3.1:screenshot:ledge.png;3.2:pass;3.6:screenshot:pass.png;3.7:quit"
OG_DIAG=1 run nospray '' "$V;2.7:quit"
OG_DIAG=2 run marks '' "$V;2.7:quit"
OG_DIAG=3 run noreflect '' "$V;2.7:quit"
OG_DIAG=4 run loose '' "$V;2.7:quit"
