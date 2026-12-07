from pathlib import Path
import subprocess,time,json,hashlib,os,datetime
root=Path(r'D:/MDT/mindustryrust');out=root/'target/verification/native136-client-join';h=json.loads((root/'target/verification/diagnostic136a-handoff.json').read_text());sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest();utc=lambda:datetime.datetime.now(datetime.timezone.utc).isoformat()
server_exe=root/h['server'];client_exe=root/h['desktop'];assert sha(server_exe)==h['server_sha256'];assert sha(client_exe)==h['desktop_sha256']
env=os.environ.copy();env['MINDUSTRY_ASSETS']=str(root/'target/assets')
scmd=[str(server_exe),'config port 16576,host Maze sandbox'];ccmd=[str(client_exe),'--assets',str(root/'target/assets'),'--data-dir',str(out/'client-profile'),'--locale','en','-width','900','-height','700','-maximized','false','--hidden','--frames','1000','--input-script',str(out/'input.events')]
r={'started_utc':utc(),'snapshot':'diagnostic136a','source_manifest_sha256':h['source_manifest_sha256'],'server_sha256':h['server_sha256'],'client_sha256':h['desktop_sha256'],'server_command':scmd,'client_command':ccmd,'input_sha256':sha(out/'input.events'),'real_desktop_client':True,'socket_fixture':False,'server_queries':[]}
with (out/'server-stdout.log').open('wb') as so,(out/'server-stderr.log').open('wb') as se,(out/'client-stdout.log').open('wb') as co,(out/'client-stderr.log').open('wb') as ce:
 server=subprocess.Popen(scmd,cwd=out/'server-profile',env=env,stdin=subprocess.PIPE,stdout=so,stderr=se,creationflags=subprocess.CREATE_NO_WINDOW);r['server_pid']=server.pid
 deadline=time.monotonic()+35
 while 'Map loaded; server opened.' not in (out/'server-stdout.log').read_text(encoding='utf-8',errors='replace'):
  assert server.poll() is None,'Server exited';assert time.monotonic()<deadline,'Server startup timeout';time.sleep(.1)
 client=subprocess.Popen(ccmd,cwd=root,stdout=co,stderr=ce,creationflags=subprocess.CREATE_NO_WINDOW);r['client_pid']=client.pid;(out/'run.json').write_text(json.dumps(r,indent=2))
 seen=False
 while client.poll() is None:
  if (out/'join-built.png').exists() and not seen:
   q='players\nstatus\njs Vars.world.tile(115,84).block().name\n';server.stdin.write(q.encode());server.stdin.flush();r['server_queries'].append({'utc':utc(),'commands':q});seen=True
  time.sleep(.03)
 r['client_exit_code']=client.returncode
 q='players\nstatus\nexit\n';server.stdin.write(q.encode());server.stdin.flush();r['server_queries'].append({'utc':utc(),'commands':q});r['server_exit_code']=server.wait(timeout=15)
r['ended_utc']=utc();r['artifacts']={p.name:sha(p) for p in out.iterdir() if p.suffix in ['.png','.log']};(out/'run.json').write_text(json.dumps(r,indent=2));print(json.dumps(r))
