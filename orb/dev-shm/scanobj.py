import subprocess,sys
src=open('/dev/shm/scan.py').read().split('for p in open')[0]; exec(src)
rows=[l.split(' ',3) for l in open('/dev/shm/objs.txt').read().split('\n') if l]
rows=[r for r in rows if r[1] in('blob','commit')]
p=subprocess.run(['git','cat-file','--batch'],input='\n'.join(r[2] for r in rows).encode()+b'\n',capture_output=True).stdout
i=0;n=0
for r in rows:
    j=p.index(b'\n',i);sz=int(p[i:j].split()[2]);scan(' '.join(r[1:]),p[j+1:j+1+sz]);i=j+2+sz;n+=1
print('scanned',n)
