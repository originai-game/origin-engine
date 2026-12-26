V='0.1:pass;0.7:screenshot:pass.png;0.8:pool;1.6:screenshot:pool.png;1.7:ledge;2.3:screenshot:ledge.png;2.5:falls;3.1:screenshot:falls.png;3.2:shoal;3.8:screenshot:shoal.png;3.9:quit'
run all '' "$V" --trace "$out/all-trace.json"
run no-ribbon ribbon "$V"
run no-curtain curtain "$V"
run no-fluid fluid "$V"
run no-secondary secondary "$V"
run no-mist mist "$V"
run no-foam foam "$V"
run no-water ribbon,curtain,fluid "$V"
