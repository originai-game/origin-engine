import struct,math
C={}
for x,z,y in struct.iter_unpack('<iif',open('/tmp/fw-dump/1.bin','rb').read()): C[x,z]=y
for x0,x1,z in ((686,706,-184),(744,758,-192),(786,800,-192)):
    print(x0,z,[ (x/2,round(C.get((x*2,z*4),float('nan')),1)) for x in range(x0*2,x1*2,2)])
    for dz in(-4,-2,2,4): print('  dz',dz,[round(C.get((x*2,(z+dz)*4),float('nan')),1) for x in range(x0*2,x1*2,2)])
