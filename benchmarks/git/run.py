"""Compare identical dirty flags with a fresh process and warm filesystem."""
import csv, os, statistics, subprocess as sp, sys, tempfile, time
from pathlib import Path
binary=Path(sys.argv[1]).resolve()
samples=int(sys.argv[2]) if len(sys.argv)>2 else 15
rows=[]
prompt_mode=len(sys.argv)>3
if prompt_mode:
    bins={'libgit2':binary,'gix':Path(sys.argv[3]).resolve()}
with tempfile.TemporaryDirectory() as tmp:
    home=Path(tmp)
    env=dict(HOME=tmp,PATH='/usr/bin:/bin',GIT_CONFIG_NOSYSTEM='1',LANG='en_US.UTF-8')
    for n in (100,10000):
        repo=home/str(n)
        repo.mkdir()
        def git(*args):
            return sp.check_output(['git',*args],cwd=repo,env=env)
        git('init','-q','-b','main')
        for i in range(n):
            file=repo/f'd{i//100:03}/f{i%100:03}'
            if i%100==0: file.parent.mkdir()
            file.write_text(str(i))
        git('add','.')
        git('-c','user.name=bench','-c','user.email=b@example.org','commit','-qm','base')
        tracked=repo/'d000/f000'
        extra=repo/'extra'
        for state in ('clean','untracked','modified','staged'):
            if state=='untracked':extra.touch()
            if state=='modified':
                extra.unlink()
                tracked.write_text('new data')
            if state=='staged':git('add','d000/f000')
            expected=bool(git('status','--porcelain'))
            results={'libgit2':[],'gix':[]}
            for i in range(-2,samples):
                for backend in list(results)[::1 if i%2 else -1]:
                    start=time.perf_counter_ns()
                    if prompt_mode:
                        with sp.Popen([bins[backend],'stream','0',str(repo),'true','true'],cwd=repo,env=env,stdout=sp.PIPE) as child:
                            first=child.stdout.readline()
                            us=(time.perf_counter_ns()-start)/1000
                            tail=child.stdout.readline()
                            assert '➜'.encode() in first and b'main' in tail and b'?' not in tail,tail
                            flag=b'true' if '✗'.encode() in tail else b'false'
                            assert child.wait()==0
                    else:
                        flag,us=sp.check_output([binary,backend],cwd=repo,env=env).split()
                    wall=(time.perf_counter_ns()-start)/1e6
                    assert (flag==b'true')==expected,(state,backend,flag)
                    if i>=0:
                        results[backend].append(wall if prompt_mode else int(us)/1000)
                        rows.append([n,state,backend,i,int(us)/1000,wall])
            print(n,state, {k:round(statistics.median(v),3) for k,v in results.items()},flush=True)
with open('git-prompt.csv' if prompt_mode else 'git-backends.csv','w') as out:
    csv.writer(out).writerows([['files','state','backend','round','left_ms' if prompt_mode else 'status_ms','wall_ms']]+rows)
