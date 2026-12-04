import pathlib,json,hashlib,datetime,subprocess,sys
r=pathlib.Path.cwd();v=r/'target/verification';tag=sys.argv[1];exe=pathlib.Path(sys.argv[2]).resolve();profile=v/(tag+'-data');profile.mkdir();cmd=[str(exe),'--assets',str(r/'target/assets'),'--locale','zh_CN','-width','900','-height','700','-maximized','false','--data-dir',str(profile),'--hidden','--frames','5','--capture',str(v/(tag+'.png'))]
h=lambda p:hashlib.sha256(p.read_bytes()).hexdigest();rec={'command':cmd,'exe_sha256':h(exe),'start_utc':datetime.datetime.now(datetime.timezone.utc).isoformat()};record=v/(tag+'-run.json')
with (v/(tag+'.stdout.log')).open('w') as out,(v/(tag+'.stderr.log')).open('w') as err:
 process=subprocess.Popen(cmd,stdout=out,stderr=err,cwd=r);rec['pid']=process.pid;record.write_text(json.dumps(rec,indent=2)+'\n');print('pid='+str(process.pid),flush=True);rec['exit_code']=process.wait()
rec['end_utc']=datetime.datetime.now(datetime.timezone.utc).isoformat();rec['stderr_sha256']=h(v/(tag+'.stderr.log'));rec['captures']={p.name:h(p) for p in v.glob(tag+'*.png')};record.write_text(json.dumps(rec,indent=2)+'\n');print(json.dumps(rec),flush=True)
