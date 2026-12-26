import subprocess,sys,re
# hunks.py FILE substr...: stage only the hunks holding one of the substrings
f=sys.argv[1]; keys=sys.argv[2:]
d=subprocess.run(['git','diff','-U1',f],capture_output=True,text=True).stdout
parts=re.split(r'(?m)^(?=@@ )',d)
pick=[h for h in parts[1:] if any(k in h for k in keys)]
print(f,len(pick),'of',len(parts)-1)
subprocess.run(['git','apply','--cached','--unidiff-zero','--recount','-'],input=parts[0]+''.join(pick),text=True,check=True)
