import re,sys,html
t=open(sys.argv[1],encoding='utf8').read()
t=re.sub(r'<math[^>]*alttext="([^"]*)"[\s\S]*?</math>',r' $\1$ ',t); t=re.sub(r'<(script|style)[\s\S]*?</\1>','',t); t=re.sub(r'<[^>]+>','',t)
print(re.sub(r'\n\s*\n+','\n',html.unescape(t)))
