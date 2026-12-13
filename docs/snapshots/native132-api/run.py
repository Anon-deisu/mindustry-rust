from pathlib import Path
import datetime, hashlib, json, os, socket, struct, subprocess, time, zlib

ROOT=Path.cwd(); OUT=ROOT/'target/verification/native132-api'; PROFILE=OUT/'profile'
EXE=ROOT/'target/verification/diagnostic132a-bin/mindustry-server.exe'; PORT=16572
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
utc=lambda:datetime.datetime.now(datetime.timezone.utc).isoformat()
u16=lambda n:struct.pack('>H',n)
i32=lambda n:struct.pack('>i',n)
i64=lambda n:struct.pack('>q',n)
utf=lambda s:u16(len(s.encode('utf-8')))+s.encode('utf-8')
string=lambda s:b'\0' if s is None else b'\1'+utf(s)
frame=lambda body:u16(len(body))+body
packet=lambda n,payload:frame(bytes([n])+u16(len(payload))+b'\0'+payload)
PROFILE.mkdir()
registration=' '.join((OUT/'registration.js').read_text(encoding='utf-8-sig').splitlines())
outgoing=' '.join((OUT/'outgoing.js').read_text(encoding='utf-8-sig').splitlines())
expected=json.loads((OUT/'expected.json').read_text(encoding='utf-8-sig'))
record={'snapshot':'diagnostic132a','started_utc':utc(),'executable_sha256':sha(EXE),
 'source_manifest_sha256':sha(ROOT/'target/verification/diagnostic132a-src.json'),
 'build_record_sha256':sha(ROOT/'target/verification/build132a-server-evidence.json'),
 'scope':'Existing localhost TCP/UDP client admits normally, receives full world stream and confirms. Captures only newly bound outgoing menu RPC bytes; no incoming menu replies or UI validation.',
 'reused_routes':['native130-api/attempt2/run.py'],
 'port':PORT,'commands':[],'network':[],'visible_window':False}

def save(): (OUT/'run.json').write_text(json.dumps(record,indent=2)+'\n',encoding='utf-8')
def command(code):
 record['commands'].append(code); server.stdin.write(code+'\n');server.stdin.flush()
def stdout_text(): return (OUT/'stdout.log').read_text(encoding='utf-8')
def wait_output(predicate):
 deadline=time.monotonic()+20
 while time.monotonic()<deadline:
  text=stdout_text()
  if predicate(text): return text
  if server.poll() is not None: raise RuntimeError('server exited before expected output')
  time.sleep(.03)
 raise TimeoutError('expected server output absent')
def read_json(key):
 def extract(text):
  for line in reversed(text.splitlines()):
   if '] {"'+key+'"' in line:return json.loads(line.split('] ',1)[1])
 text=wait_output(lambda text:extract(text) is not None)
 return extract(text)
def exact(n):
 result=bytearray()
 while len(result)<n:
  data=tcp.recv(n-len(result))
  if not data: raise ConnectionError('TCP peer closed')
  result.extend(data)
 return bytes(result)
def body():
 data=exact(struct.unpack('>H',exact(2))[0])
 if data[:2]==b'\xfe\x00' and data[-1:]==b'\0':tcp.sendall(frame(data[:-1]+b'\1'))
 return data

env=os.environ.copy();env['MINDUSTRY_ASSETS']=str(ROOT/'target/assets')
server=None;tcp=None;udp=None
try:
 with (OUT/'stdout.log').open('w',encoding='utf-8') as out,(OUT/'stderr.log').open('w',encoding='utf-8') as err:
  server=subprocess.Popen([str(EXE),'config port '+str(PORT)+',host Maze sandbox'],cwd=PROFILE,env=env,stdin=subprocess.PIPE,stdout=out,stderr=err,text=True,encoding='utf-8',creationflags=subprocess.CREATE_NO_WINDOW)
  record['pid']=server.pid;save()
  wait_output(lambda text:'Map loaded; server opened.' in text)
  command('js '+registration)
  ready=read_json('ready');record['registration']=ready
  tcp=socket.create_connection(('127.0.0.1',PORT),timeout=10)
  registered=body();assert registered[:2]==b'\xfe\x04'
  conn=struct.unpack('>i',registered[2:])[0]
  udp=socket.socket(socket.AF_INET,socket.SOCK_DGRAM);udp.bind(('127.0.0.1',0))
  udp.sendto(b'\xfe\x03'+i32(conn),('127.0.0.1',PORT))
  confirmation=body();assert confirmation[:2]==b'\xfe\x03'
  record['network'].append({'tcp_connection_id':conn,'udp_confirm':confirmation.hex()})
  uuid=b'menu132a'
  connect=i32(-1)+string('custom')+string('Menu132')+string('en')+string('native132-local')+uuid+i64(zlib.crc32(uuid))+b'\0'+i32(-1)+b'\0'
  tcp.sendall(packet(3,connect));record['network'].append({'connect_packet_hex':packet(3,connect).hex()})
  streams={};world=None
  while world is None:
   received=body()
   if received[0] not in (0,1):continue
   length=struct.unpack('>H',received[1:3])[0];assert received[3]==0
   payload=received[4:];assert len(payload)==length
   if received[0]==0:
    stream_id,total,kind=struct.unpack('>iib',payload)
    streams[stream_id]={'total':total,'kind':kind,'data':bytearray()}
   else:
    stream_id,size=struct.unpack('>ih',payload[:6]);chunk=payload[6:];assert len(chunk)==size
    stream=streams[stream_id];stream['data'].extend(chunk)
    if len(stream['data'])==stream['total'] and stream['kind']==2:world=stream
  record['network'].append({'world_stream_bytes':world['total'],'world_stream_sha256':hashlib.sha256(world['data']).hexdigest()})
  tcp.sendall(packet(34,b''));time.sleep(.2)
  command('js '+outgoing)
  record['js_result']=read_json('sent')
  packets=[]
  while len(packets)<len(expected):
   received=body()
   if received[0] not in {item['rpc'] for item in expected}:continue
   length=struct.unpack('>H',received[1:3])[0];assert received[3]==0
   payload=received[4:];assert len(payload)==length
   item={'rpc':received[0],'payload_hex':payload.hex(),'frame_hex':frame(received).hex()}
   packets.append(item)
  record['outgoing_packets']=packets
  record['matches']=[actual['rpc']==wanted['rpc'] and actual['payload_hex']==wanted['payload_hex'] for actual,wanted in zip(packets,expected)]
  save()
finally:
 if server is not None:
  if server.poll() is None:command('exit')
  record['exit_code']=server.wait(timeout=20)
 if tcp is not None:tcp.close()
 if udp is not None:udp.close()
 record['ended_utc']=utc()
 record['stdout_sha256']=sha(OUT/'stdout.log');record['stderr_sha256']=sha(OUT/'stderr.log')
 save()
print(json.dumps(record,indent=2))
