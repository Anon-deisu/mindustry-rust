from pathlib import Path
import datetime
import hashlib
import json
import os
import selectors
import socket
import struct
import subprocess
import time

ROOT = Path(__file__).resolve().parents[3]
OUT = Path(__file__).resolve().parent / 'redirect126a'
EXE = ROOT / 'target/verification/diagnostic126a-bin/Mindustry.exe'
MANIFEST = ROOT / 'target/verification/diagnostic126a-src.json'
SOURCE_PORT = 16567
TARGET_PORT = 16568
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
utc = lambda: datetime.datetime.now(datetime.timezone.utc).isoformat()
u16 = lambda n: struct.pack('>H', n)
i32 = lambda n: struct.pack('>i', n)
utf = lambda s: u16(len(s.encode('utf-8'))) + s.encode('utf-8')

assert sha(EXE) == 'b74dd4a25721d57e77f6bb052d78fa48f07b56ca0967b37e2daa2667c26cb10f'
assert sha(MANIFEST) == '69c0cb0c1baf6b7247879da98cc8f5ffb291af0be65a6e621d346e4f2ec2920b'
assert not OUT.exists()
OUT.mkdir(parents=True)
profile = OUT / 'profile'
profile.mkdir()
settings = {
    'name': 'Network126',
    'ip': '127.0.0.1:' + str(SOURCE_PORT),
    'communityservers': False,
    'joininfo': True,
    'collapsed-@servers.local': True,
}
encoded = i32(len(settings))
for k, value in settings.items():
    encoded += utf(k)
    encoded += (b'\x00' + bytes([int(value)])) if isinstance(value, bool) else (b'\x04' + utf(value))
(profile / 'settings.bin').write_bytes(encoded)

events = []
def click(frame, x, y):
    events.extend([(frame, f'move {x} {y}'), (frame+1, 'left down'), (frame+2, 'left up')])
def capture(frame, label):
    events.extend([(frame, 'trace ' + label), (frame, 'capture ' + (OUT / (label+'.png')).as_posix())])
click(20, 307.5, 262.5)
click(35, 652.5, 367.5)
capture(60, 'join-page')
click(80, 826.5, 990)
capture(85, 'address-dialog')
events.extend([(90, 'key enter down'), (91, 'key enter up')])
capture(105, 'remote-card')
click(125, 500, 500)
capture(160, 'redirect-early')
capture(300, 'redirect-later')
capture(550, 'final-state')
(OUT / 'input.events').write_text('\n'.join(f'{frame} {action}' for frame, action in sorted(events, key=lambda a:a[0]))+'\n', encoding='utf-8')

user_settings = Path(os.environ['APPDATA']) / 'MindustryRust/settings.bin'
record = {
    'started_utc': utc(),
    'candidate': 'diagnostic126a',
    'exe_sha256': sha(EXE),
    'source_manifest_sha256': sha(MANIFEST),
    'root_exe_sha256_before': sha(ROOT/'Mindustry.exe'),
    'user_settings_sha256_before': sha(user_settings),
    'private_initial_settings': settings,
    'private_settings_sha256': sha(profile/'settings.bin'),
    'scope': 'Real desktop Join UI and Arc TCP/UDP transport to two localhost protocol fixtures. Source emits generated Connect RPC33 after actual client ConnectPacket; target observes automatic second handshake. Neither fixture loads a world. This is not a complete multiplayer/server compatibility pass.',
    'network': [],
}
def save():
    (OUT/'run.json').write_text(json.dumps(record, indent=2)+'\n', encoding='utf-8')
def note(kind, **fields):
    record['network'].append({'utc':utc(), 'elapsed':round(time.monotonic()-began,4), 'kind':kind, **fields})
    save()
def tcp_frame(body):
    return u16(len(body))+body

selector = selectors.DefaultSelector()
endpoints = []
for name, port, connid in [('source',SOURCE_PORT,12601),('target',TARGET_PORT,12602)]:
    tcp=socket.socket(socket.AF_INET,socket.SOCK_STREAM)
    tcp.bind(('127.0.0.1',port));tcp.listen();tcp.setblocking(False)
    udp=socket.socket(socket.AF_INET,socket.SOCK_DGRAM)
    udp.bind(('127.0.0.1',port));udp.setblocking(False)
    ep={'name':name,'port':port,'id':connid,'listener':tcp,'udp':udp,'peer':None,'buffer':bytearray(),'udp_registered':False,'connect_packet':False,'redirect_sent':False}
    endpoints.append(ep)
    selector.register(tcp, selectors.EVENT_READ, ('accept',ep))
    selector.register(udp, selectors.EVENT_READ, ('udp',ep))

cmd=[str(EXE),'--assets',str(ROOT/'target/assets'),'--data-dir',str(profile),'--locale','zh_CN','-width','900','-height','700','-maximized','false','--hidden','--frames','600','--input-script',str(OUT/'input.events')]
record['command']=cmd
began=time.monotonic()
process=None
try:
    with (OUT/'stdout.log').open('w',encoding='utf-8') as stdout,(OUT/'stderr.log').open('w',encoding='utf-8') as stderr:
        process=subprocess.Popen(cmd,cwd=ROOT,stdout=stdout,stderr=stderr,env=dict(os.environ,RUST_BACKTRACE='1'),creationflags=subprocess.CREATE_NO_WINDOW)
        record['pid']=process.pid;save();print('PID',process.pid,flush=True)
        while process.poll() is None:
            if time.monotonic()-began>90:
                record['timeout']=True
                process.terminate()
                break
            for key,_ in selector.select(.02):
                kind,ep=key.data
                if kind=='accept':
                    peer,address=ep['listener'].accept()
                    peer.setblocking(False)
                    ep['peer']=peer
                    selector.register(peer,selectors.EVENT_READ,('peer',ep))
                    note('tcp_accept',endpoint=ep['name'],port=ep['port'],address=list(address))
                    body=b'\xfe\x04'+i32(ep['id'])
                    peer.sendall(tcp_frame(body))
                    note('register_tcp_sent',endpoint=ep['name'],body_hex=body.hex())
                elif kind=='udp':
                    body,address=ep['udp'].recvfrom(65535)
                    note('udp_received',endpoint=ep['name'],address=list(address),body_hex=body.hex())
                    if body==b'\xfe\x03'+i32(ep['id']):
                        ep['peer'].sendall(tcp_frame(b'\xfe\x03'+i32(0)))
                        ep['udp_registered']=True
                        note('register_udp_confirmed',endpoint=ep['name'])
                else:
                    peer=key.fileobj
                    chunk=peer.recv(65535)
                    if not chunk:
                        note('tcp_closed',endpoint=ep['name'])
                        selector.unregister(peer);peer.close();ep['peer']=None
                        continue
                    ep['buffer'].extend(chunk)
                    while len(ep['buffer'])>=2:
                        length=struct.unpack('>H',ep['buffer'][:2])[0]
                        if len(ep['buffer'])<length+2:break
                        body=bytes(ep['buffer'][2:length+2]);del ep['buffer'][:length+2]
                        note('tcp_frame_received',endpoint=ep['name'],body_hex=body.hex(),packet_id=body[0])
                        if body[:2]==b'\xfe\x00' and body[-1:]==b'\x00':
                            peer.sendall(tcp_frame(body[:-1]+b'\x01'))
                        if body[0]==3:
                            ep['connect_packet']=True
                            note('actual_client_connect_packet',endpoint=ep['name'],udp_registered=ep['udp_registered'])
                            if ep['name']=='source' and not ep['redirect_sent']:
                                payload=b'\x01'+utf('127.0.0.1')+i32(TARGET_PORT)
                                redirect=b'\x21'+u16(len(payload))+b'\x00'+payload
                                peer.sendall(tcp_frame(redirect));ep['redirect_sent']=True
                                note('connect_rpc_sent',endpoint='source',target='127.0.0.1',target_port=TARGET_PORT,rpc_id=33,frame_hex=tcp_frame(redirect).hex())
        record['exit_code']=process.wait(timeout=10)
finally:
    if process is not None and process.poll() is None:
        process.terminate();record['exit_code']=process.wait(timeout=10)
    for key in list(selector.get_map().values()):
        selector.unregister(key.fileobj);key.fileobj.close()
    selector.close()
    record['ended_utc']=utc()
    record['root_exe_sha256_after']=sha(ROOT/'Mindustry.exe')
    record['user_settings_sha256_after']=sha(user_settings)
    record['captures']={p.name:sha(p) for p in OUT.glob('*.png')}
    record['both_protocol_endpoints_closed']=True
    record['automatic_target_connect_observed']=endpoints[1]['connect_packet']
    save()
print(json.dumps({'exit_code':record.get('exit_code'),'automatic_target_connect_observed':record['automatic_target_connect_observed'],'record':str(OUT/'run.json')}),flush=True)
