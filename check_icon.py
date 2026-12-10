import ctypes as c,struct,hashlib
from pathlib import Path
from PIL import Image,ImageDraw
root=Path(__file__).resolve().parent
k=c.WinDLL("kernel32",use_last_error=True)
k.LoadLibraryExW.argtypes=[c.c_wchar_p,c.c_void_p,c.c_uint];k.LoadLibraryExW.restype=c.c_void_p
h=k.LoadLibraryExW(str(root/"RayLink-Mod-Setup.exe"),None,2)
assert h
for name,args,restype in [('FindResourceW',[c.c_void_p]*3,c.c_void_p),('LoadResource',[c.c_void_p]*2,c.c_void_p),('SizeofResource',[c.c_void_p]*2,c.c_uint),('LockResource',[c.c_void_p],c.c_void_p)]:
 f=getattr(k,name);f.argtypes=args;f.restype=restype
def resource(identifier,kind):
 r=k.FindResourceW(h,identifier,kind); assert r
 return c.string_at(k.LockResource(k.LoadResource(h,r)),k.SizeofResource(h,r))
entries=resource(32512,14) if k.FindResourceW(h,32512,14) else resource(1,14)
ico=(root/'workshop.ico').read_bytes()
count=struct.unpack_from('<H',entries,4)[0]
assert count==10
for i in range(count):
 width,height,_,_,planes,bits,length,rid=struct.unpack_from('<BBBBHHIH',entries,6+14*i)
 offset=struct.unpack_from('<I',ico,6+i*16+12)[0]
 assert resource(rid,3)==ico[offset:offset+length]
print('All 10 Windows icon resources match the artwork.')
with Image.open(root/'workshop.ico') as img:
 sheet=Image.new('RGB',(180,60),'#303332')
 for x,s in [(8,16),(40,24),(80,32),(124,48)]:
  tile=img.ico.getimage((s,s)).convert('RGBA');sheet.paste(tile,(x,(60-s)//2),tile)
 sheet.save(root/'small-icon-check.png')
