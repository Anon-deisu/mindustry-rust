import pathlib,json,hashlib,struct,zlib,sys
class Reader:
 def __init__(self,data): self.data=data;self.pos=0
 def raw(self,n):
  b=self.data[self.pos:self.pos+n];assert len(b)==n;self.pos+=n;return b
 def num(self,f): return struct.unpack('>'+f,self.raw(struct.calcsize('>'+f)))[0]
 def utf(self):
  size=self.num('H');b=self.raw(size);units=[];i=0
  while i<len(b):
   c=b[i];i+=1
   if c<128: units.append(c)
   elif c&224==192:
    units.append(((c&31)<<6)|(b[i]&63));i+=1
   elif c&240==224:
    units.append(((c&15)<<12)|((b[i]&63)<<6)|(b[i+1]&63));i+=2
   else: raise ValueError('Invalid modified UTF sequence')
  return b''.join(struct.pack('>H',u) for u in units).decode('utf-16-be','surrogatepass'),size

def digest(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def save(p):
 data=zlib.decompress(p.read_bytes());a=Reader(data);assert a.raw(4)==b'MSAV';version=a.num('i');size=a.num('i');end=a.pos+size;count=a.num('h');tags={};lengths={}
 for _ in range(count):
  k,_=a.utf();value,n=a.utf();tags[k]=value;lengths[k]=n
 assert a.pos==end
 rules=json.loads(tags['rules']);teams=rules.get('teams',{})
 return {'file':str(p),'sha256':digest(p),'bytes':p.stat().st_size,'version':version,'metadata_bytes':size,'modified_utf_bytes':lengths,'rules_team_count':len(teams),'rules_teams':teams,'tags_without_rules':{k:v for k,v in tags.items() if k!='rules'}}
def settings(p):
 b=p.read_bytes()
 if len(b)>=2 and b[0]==0x78 and (b[0]*256+b[1])%31==0:b=zlib.decompress(b)
 a=Reader(b);count=a.num('i');v={}
 for _ in range(count):
  k,_=a.utf();kind=a.num('B')
  if kind==0:value=bool(a.num('B'))
  elif kind==1:value=a.num('i')
  elif kind==2:value=a.num('q')
  elif kind==3:value=a.num('f')
  elif kind==4:value=a.utf()[0]
  elif kind==5:value={'binary_hex':a.raw(a.num('i')).hex()}
  else:raise ValueError(kind)
  v[k]=value
 assert a.pos==len(b)
 return {'file':str(p),'sha256':digest(p),'values':v}
if __name__=='__main__':
 root=pathlib.Path(sys.argv[1]);result={'saves':[save(p) for p in sorted((root/'saves').glob('*.msav'))],'settings':settings(root/'settings.bin')}
 text=json.dumps(result,ensure_ascii=False,indent=2)
 if len(sys.argv)>2:pathlib.Path(sys.argv[2]).write_text(text+chr(10),encoding='utf8')
 else:print(text)
