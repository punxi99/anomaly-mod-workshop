"""Package a compiled executable. Run on macOS with Python 3 and Command Line Tools."""
import pathlib, plistlib, subprocess, shutil, struct, zipfile, sys, os
P=pathlib.Path
name='Anomaly Workshop'
app=P('dist')/(name+'.app')
exe=app/'Contents/MacOS/AnomalyWorkshop'
res=app/'Contents/Resources'
exe.parent.mkdir(parents=True,exist_ok=True)
res.mkdir(exist_ok=True)
shutil.rmtree(res/'Archives',ignore_errors=True)
shutil.copyfile(sys.argv[1],exe)
exe.chmod(0o755)
plist={'CFBundleExecutable':exe.name,'CFBundleName':name,'CFBundleDisplayName':name,
'CFBundleIdentifier':'com.punxi99.anomaly-workshop','CFBundlePackageType':'APPL',
'CFBundleShortVersionString':'2.0.0','CFBundleVersion':'2','LSMinimumSystemVersion':'14.0',
'CFBundleIconFile':'Workshop.icns','NSPrincipalClass':'NSApplication','NSHighResolutionCapable':True,
'NSSupportsAutomaticGraphicsSwitching':True,'CFBundleDevelopmentRegion':'ru'}
ls={k:os.environ[k] for k in ('SILICONAPPLE_ROOT','RAYLINK_DATA','RAYLINK_ENGINE') if os.environ.get(k)}
if ls:plist['LSEnvironment']=ls
(exe.parent.parent/'Info.plist').write_bytes(plistlib.dumps(plist))
png=P('assets/workshop-mark.png').read_bytes()
assert struct.unpack_from('>II',png,16)==(256,256)
(res/'Workshop.icns').write_bytes(struct.pack('>4sI4sI',b'icns',len(png)+16,b'ic08',len(png)+8)+png)
arch=os.environ.get('WORKSHOP_ARCHIVES')
if arch:
    (res/'Archives').mkdir(exist_ok=True)
    for f in sorted(P(arch).glob('*')):
        if f.is_file():shutil.copy2(f,res/'Archives'/f.name)
if sys.platform=='darwin':
 subprocess.run(['codesign','--force','--sign','-',str(app)],check=True)
 subprocess.run(['codesign','--verify','--strict',str(app)],check=True)
else:
 sign=sys.argv[2]
 subprocess.run([sign,'sign',str(app)],check=True)
 # An ad-hoc signature has no CMS certificate. Validate the CodeDirectory,
 # every binary page and the sealed bundle resources directly.
 import hashlib
 sha=lambda v:hashlib.sha256(v).digest()
 data=exe.read_bytes()
 pos=32
 for i in range(struct.unpack_from('<I',data,16)[0]):
  cmd,length=struct.unpack_from('<II',data,pos)
  if cmd==29:
   start,size=struct.unpack_from('<II',data,pos+8)
   blob=data[start:start+size]
  pos+=length
 magic,size,count=struct.unpack_from('>3I',blob)
 assert magic==0xfade0cc0
 slots={}
 for i in range(count):
  kind,off=struct.unpack_from('>2I',blob,12+i*8)
  slots[kind]=blob[off:off+struct.unpack_from('>I',blob,off+4)[0]]
 cd=slots[0]
 magic,_,_,flags,offset,_,special,pages,limit,width,algorithm,_,power=struct.unpack_from('>9I4B',cd)
 assert magic==0xfade0c02 and flags&2 and width==32 and algorithm==2 and special==3 and limit==start
 step=1<<power
 assert pages==(limit+step-1)//step
 for i in range(pages):
  assert cd[offset+i*32:offset+i*32+32]==sha(data[i*step:min(limit,(i+1)*step)])
 resources=(res.parent/'_CodeSignature/CodeResources').read_bytes()
 for i,buf in enumerate([(res.parent/'Info.plist').read_bytes(),slots[2],resources],1):
  assert sha(buf)==cd[offset-i*32:offset-i*32+32]
 assert plistlib.loads(resources)['files2']['Resources/Workshop.icns']['hash2']==sha((res/'Workshop.icns').read_bytes())
 print('Validated ad hoc code pages:',pages)
b=exe.read_bytes()
assert struct.unpack_from('<IIII',b)==(0xfeedfacf,0x100000c,0,2)
p=32; cmd=set()
for _ in range(struct.unpack_from('<I',b,16)[0]):
 c,n=struct.unpack_from('<II',b,p);cmd.add(c)
 if c==12:assert b[p+24:p+n].startswith((b'/System/Library/',b'/usr/lib/'))
 if c==50:assert struct.unpack_from('<II',b,p+8)==(1,14<<16)
 p+=n
assert {50,29,12}<=cmd
out=P('dist/Anomaly-Workshop-macOS-arm64.zip')
with zipfile.ZipFile(out,'w',compression=zipfile.ZIP_DEFLATED) as z:
 for f in app.rglob('*'):
  if f.is_file():
   entry=zipfile.ZipInfo.from_file(f,arcname=f.relative_to('dist').as_posix())
   entry.create_system=3
   entry.external_attr=(0o100755 if f==exe else 0o100644)<<16
   z.writestr(entry,f.read_bytes(),compress_type=zipfile.ZIP_DEFLATED)
with zipfile.ZipFile(out) as z:
 assert not z.testzip()
 assert (z.getinfo(exe.relative_to('dist').as_posix()).external_attr>>16)&0o111==0o111
 print(out, out.stat().st_size,z.namelist())

