import base64,os
d=os.path.dirname(os.path.abspath(__file__));r=lambda f:open(os.path.join(d,f),encoding='utf-8').read()
font=base64.b64encode(open(r'C:\Users\MSI\atlas-claude\desktop\renderer\fonts\onest.ttf','rb').read()).decode()
js='{\n'+"'use strict';\n"+r('shaders.js')+r('world.js')+r('app.js')+'}\n'
out=r('shell.html').replace('/*JS*/',js).replace('/*FONT*/',font)
open(os.path.join(d,'..','index.html'),'w',encoding='utf-8',newline='\n').write(out);print(len(out))
