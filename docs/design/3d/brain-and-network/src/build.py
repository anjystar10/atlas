import base64,os
d=os.path.dirname(os.path.abspath(__file__));r=lambda f:open(os.path.join(d,f),encoding='utf-8').read()
font=base64.b64encode(open(r'C:\Users\MSI\atlas-claude\desktop\renderer\fonts\onest.ttf','rb').read()).decode()
import sys
ONLY=sys.argv[1] if len(sys.argv)>1 else ''
js='{\n'+"const ONLY='"+ONLY+"';\n"+"'use strict';\n"+r('maths.js')+r('geo.js')+'const BAKED='+r('baked.json')+';\n'+r('data.js')+r('brain.js')+r('net.js')+r('shaders.js')+r('app.js')+r('gl.js')+'}\n'
out=r('shell.html').replace('/*JS*/',js).replace('/*FONT*/',font)
open(os.path.join(d,'..',{'network':'network.html','brain':'brain.html'}.get(ONLY,'index.html')),'w',encoding='utf-8',newline='\n').write(out);print(len(out))
