# zget.py PATTERN OUTDIR : list / fetch members of 100STYLE.zip by HTTP range
import io,re,subprocess,sys,zipfile,os
U='https://zenodo.org/api/records/8127870/files/100STYLE.zip/content';N=1468515354
class H(io.RawIOBase):
    def __init__(s):s.p=0
    def seekable(s):return True
    def readable(s):return True
    def seek(s,o,w=0):s.p={0:0,1:s.p,2:N}[w]+o;return s.p
    def tell(s):return s.p
    def readinto(s,b):
        n=min(len(b),N-s.p)
        if n<=0:return 0
        d=subprocess.run(['curl','-sfL','--retry','4','-r','%d-%d'%(s.p,s.p+n-1),U],stdout=subprocess.PIPE,check=True).stdout
        assert len(d)==n,(len(d),n);b[:n]=d;s.p+=n;return n
z=zipfile.ZipFile(io.BufferedReader(H(),1<<20))
for i in z.infolist():
    if re.search(sys.argv[1],i.filename):
        print(i.filename,i.file_size,i.compress_size,flush=True)
        if len(sys.argv)>2 and '/' in i.filename and not i.is_dir():
            n=os.path.basename(i.filename);f=H();f.seek(i.header_offset);h=f.read(30);off=i.header_offset+30+int.from_bytes(h[26:28],'little')+int.from_bytes(h[28:30],'little');f.seek(off);d=f.read(i.compress_size)
            import zlib;d=zlib.decompress(d,-15) if i.compress_type==8 else d
            assert zlib.crc32(d)==i.CRC;open(os.path.join(sys.argv[2],n),'wb').write(d)
