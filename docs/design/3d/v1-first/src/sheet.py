import sys
from PIL import Image
d,o,*n=sys.argv[1:]
im=[Image.open(f'{d}/{x}.png').convert('RGB') for x in n];w=960;h=int(im[0].height*w/im[0].width);c=2
s=Image.new('RGB',(w*c,h*((len(im)+1)//c)))
for i,x in enumerate(im):s.paste(x.resize((w,h),Image.LANCZOS),((i%c)*w,(i//c)*h))
s.save(o)
