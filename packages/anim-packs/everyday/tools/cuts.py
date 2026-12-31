# stand: a quiet stretch of the standing recording
p,q=cut('Neutral_ID',900,1140);h=head(q);p,q=face(p,q,h.mean(),p.mean(0));k=40;w=np.clip((np.arange(241)-200)/40,0,1);w=w*w*(3-2*w)
pre,pq=cut('Neutral_ID',860,900);pre,pq=face(pre,pq,h.mean(),cut('Neutral_ID',900,1140)[0].mean(0))
for i in range(200,241):
    p[i]=p[i]*(1-w[i])+pre[i-200]*w[i]
    for j in range(28):q[i,j]=Slerp([0,1],R.from_matrix(np.stack([q[i,j],pq[i-200,j]])))(w[i]).as_matrix()
write('still',p,q,4,1e-6);stand=fkine(p,q)[0]
p,q=loop('walk','Neutral_FW',575,656);W=fkine(p,q)
P,Q,D,T=travel('start','Neutral_FW',262,331,stand,W[0]);print('start travels',D);write('start',P,Q,T,D/T)
# stop: from the right shoe's landing to both shoes together, in the recording's own time
p,q=cut('Neutral_FW',5858,5925);h=head(q);p,q=face(p,q,h[-1],p[-1]);D=-p[0,2];s=G(p[:,2],2,mode='nearest');print('stop travels',D);p[:,2]-=s;p[:,0]-=G(p[:,0],8,mode='nearest');write('stop',p,q,(5925-5858)/60,1e-6)
# turns on the spot into a step, travel and turn kept: from standing to the left foot's landing
for name,a,b in(('turnLeft',5925,6045),('turnRight',6117,6224)):
    p,q=cut('Neutral_FW',a,b);h=head(q);p,q=face(p,q,h[0],p[0]);print(name,np.degrees(h[-1]-h[0]),p[-1]);write(name,p,q,(b-a)/60)
