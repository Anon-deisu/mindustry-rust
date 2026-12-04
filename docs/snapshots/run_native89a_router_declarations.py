import datetime
import hashlib
import json
import os
import pathlib
import shutil
import subprocess
import sys

root = pathlib.Path('D:/MDT/mindustryrust')
verification = root / 'target/verification'
profile = sys.argv[1]
fixtures = {'baseline': None, 'replace': 'replacement', 'redeclare': 'redeclare'}
fixture_key = fixtures[profile]
prefix = 'native89a-router-' + profile
data = verification / (prefix + '-data')
data.mkdir()
manifest_path = verification / 'native82-router-fixture-manifest.json'
manifest = json.loads(manifest_path.read_text(encoding='utf-8'))
inputs = {}
if fixture_key is not None:
    fixture = manifest['profiles'][fixture_key]
    source_profile = root / fixture['profile']
    for relative, original in fixture['files'].items():
        source = source_profile / relative
        destination = data / relative
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, destination)
        actual = hashlib.sha256(destination.read_bytes()).hexdigest()
        assert actual == original['sha256'], relative
        inputs[relative] = {'sha256': actual, 'bytes': destination.stat().st_size,
                            'source': str(source)}
events = verification / (prefix + '.events')
events.write_text('20 trace router-declaration-menu\n'
                  '25 block router\n'
                  '30 block port82-replace-router\n'
                  '35 block port82-redeclare-router\n'
                  '40 trace router-declaration-observed\n', encoding='utf-8')
exe = verification / 'snapshot89a-bin/Mindustry.exe'
exe_hash = hashlib.sha256(exe.read_bytes()).hexdigest()
assert exe_hash == 'e8444789d43b617ea835fa61b172a6d70032f6aaaf037d0933f49807e696e069'
command = [str(exe), '--assets', str(root / 'target/assets'), '--locale', 'zh_CN',
           '-width', '900', '-height', '700', '-maximized', 'false',
           '--data-dir', str(data), '--hidden', '--frames', '60',
           '--input-script', str(events)]
(verification / (prefix + '-args.json')).write_text(
    json.dumps(command, ensure_ascii=False, indent=2), encoding='utf-8')
evidence = {'profile': profile, 'command': command, 'cwd': str(root),
            'source_manifest': 'snapshot89a-src.json',
            'source_manifest_sha256': hashlib.sha256((verification / 'snapshot89a-src.json').read_bytes()).hexdigest(),
            'exe_sha256': exe_hash,
            'input_sha256': hashlib.sha256(events.read_bytes()).hexdigest(),
            'fixture_manifest_sha256': hashlib.sha256(manifest_path.read_bytes()).hexdigest(),
            'runner_sha256': hashlib.sha256(pathlib.Path(__file__).read_bytes()).hexdigest(),
            'fixture_files': inputs,
            'started_utc': datetime.datetime.now(datetime.timezone.utc).isoformat()}
run_file = verification / (prefix + '-run.json')
stdout_path = verification / (prefix + '.stdout.log')
stderr_path = verification / (prefix + '.stderr.log')
with stdout_path.open('wb') as stdout, stderr_path.open('wb') as stderr:
    process = subprocess.Popen(command, cwd=root, stdout=stdout, stderr=stderr,
                               env={**os.environ, 'RUST_BACKTRACE': '1'},
                               creationflags=subprocess.CREATE_NO_WINDOW)
    evidence['pid'] = process.pid
    run_file.write_text(json.dumps(evidence, ensure_ascii=False, indent=2), encoding='utf-8')
    print(json.dumps({'profile': profile, 'pid': process.pid}), flush=True)
    evidence['exit_code'] = process.wait()
evidence['finished_utc'] = datetime.datetime.now(datetime.timezone.utc).isoformat()
evidence['stdout_sha256'] = hashlib.sha256(stdout_path.read_bytes()).hexdigest()
evidence['stderr_sha256'] = hashlib.sha256(stderr_path.read_bytes()).hexdigest()
evidence['fixture_readback'] = {
    relative: hashlib.sha256((data / relative).read_bytes()).hexdigest()
    for relative in inputs
}
run_file.write_text(json.dumps(evidence, ensure_ascii=False, indent=2), encoding='utf-8')
print(json.dumps(evidence, ensure_ascii=False, indent=2), flush=True)
