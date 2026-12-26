import re,subprocess,json
arr=set(json.load(open('/tmp/fl/pfr/arr.json')))
for n in range(9):
    s=open('/tmp/fl/compat-patch.js').read().replace('/*ARR*/[]',json.dumps(sorted(arr)))
    open('/tmp/fl/cxr/origin-engine.js','w').write(s+open('/tmp/fl/cx/origin-engine.js').read())
    try: subprocess.run(['bash','/tmp/fl/cxr.sh'],timeout=250)
    except Exception as e: print(e)
    t=open('/tmp/fl/pfr/local.log').read()
    new=set(re.findall(r'e2DArray\) of \[TextureView[^\]]*\] must match textureBindingViewDimension \(TextureViewDimension::e2D\) of \[Texture "([^"]*)"\]',t))-arr
    print(n,new,flush=True)
    open('/tmp/fl/pfr/it%d.log'%n,'w').write(t)
    if not new: break
    arr|=new
json.dump(sorted(arr),open('/tmp/fl/pfr/arr.json','w'))
print('DONE')
