import numpy as np
from PIL import Image
for h in ("h300","h100","h30"):
    r=[]
    for d in ("fs2","fs4","fs6"):
        a=np.asarray(Image.open(f"/tmp/rtx/out-{d}/still/{h}.png").convert("RGB")).astype(float)[250:]/255
        a=a**2.2; y=a@[.2126,.7152,.0722]
        r.append(f"{d} mean {y.mean():.4f} share>.18 {(y>.18).mean():.3f}")
    print(h," | ".join(r))
