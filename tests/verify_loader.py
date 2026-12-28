"""Test the cached entry point without touching user configuration."""
from pathlib import Path
import os, shutil, subprocess, tempfile

with tempfile.TemporaryDirectory(prefix='rzsh loader ') as tmp:
    base = Path(tmp)
    exe = base/'rzsh'
    shutil.copy2('target/release/rzsh',exe)
    cfg = base/'config.toml'
    loader = base/'loader.zsh'
    loader.write_bytes(subprocess.check_output([exe,'loader']))
    env=dict(os.environ, HOME=tmp, ZDOTDIR=tmp, XDG_CACHE_HOME=str(base/'cache'),
             RZSH_BIN=str(exe), RZSH_CONFIG=str(cfg))
    def run(test):
        subprocess.run(['/bin/zsh','-dfi','-c','source ./loader.zsh\n'+test],
            env=env,cwd=base,check=True)
    cfg.write_text('modules=["git"]\n')
    run('[[ $aliases[gst] == "git status" && $_comps[ggl] == _git ]]')
    cache=next((base/'cache/rzsh').glob('start-*.zsh.zwc'))
    stamp=cache.stat().st_ino
    run('[[ $aliases[gst] == "git status" && $_comps[ggl] == _git ]]')
    assert cache.stat().st_ino==stamp
    cfg.write_text('modules=["history"]\n')
    run('[[ -o sharehistory && -z $aliases[gst] ]]')
    assert cache.stat().st_ino!=stamp
    stamp=cache.stat().st_ino
    shutil.copy2(exe,base/'replacement')
    (base/'replacement').replace(exe)
    run('[[ -o sharehistory && -z $aliases[gst] ]]')
    assert cache.stat().st_ino!=stamp
    print('Warm cache, config reload and binary replacement passed')
    wrapper = base/'wrapper'
    wrapper.write_text('#!/bin/sh\necho "$1" >> calls\nexec ./rzsh "$@"\n')
    wrapper.chmod(0o700)
    env['RZSH_BIN']=str(wrapper)
    from concurrent.futures import ThreadPoolExecutor
    with ThreadPoolExecutor(max_workers=8) as threads:
        list(threads.map(run,['[[ -o sharehistory ]]']*8))
    assert (base/'calls').read_text().splitlines()==['init']
    print('8 simultaneous cold starts shared one init')
