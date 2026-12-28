"""Run from the rzsh project root. Loads the current user's trusted Zsh files."""
import csv, os, pty, re, select, shutil, statistics, subprocess, sys, tempfile, time
from pathlib import Path

home = Path.home()
os.environ.setdefault('REFERENCE_HIGHLIGHT',str(Path('target/upstream/zsh-syntax-highlighting.zsh').resolve()))
original = Path(sys.argv[2]) if len(sys.argv)>2 else home/'.oh-my-zsh'
if not original.exists():
    sys.exit('Provide an OMZ directory or a previous rzsh binary as argument 2')
tail = (Path(__file__).parent/'extras.zsh').read_text()
original_init = 'export ZSH="$REFERENCE_PACK"\nZSH_THEME="robbyrussell"\nplugins=(git)\nsource "$ZSH/oh-my-zsh.sh"'
native_init = 'eval "$("$RZSH_BIN" init zsh)"'
fast_init = 'source "$RZSH_LOADER"'
os.environ['RZSH_LOADER']=str(Path('src/loader.zsh').resolve())
os.environ['RZSH_BIN']=str(Path('target/release/rzsh').resolve())
os.environ['RZSH_CONFIG']=str(Path('examples/full.toml').resolve())
n = int(sys.argv[1]) if len(sys.argv) > 1 else 40
clock = time.monotonic

def session(profile, cwd, login, check=False):
    env = dict(os.environ, ZDOTDIR=str(profile), TERM='xterm-256color',
               XDG_CACHE_HOME=str(profile/'cache'), XDG_STATE_HOME=str(profile/'state'), SHELL_SESSIONS_DISABLE='1')
    for key in ['ZSH_CACHE_DIR','ZSH_COMPDUMP','ZSH','ZSH_CUSTOM','FNM_MULTISHELL_PATH']:
        env.pop(key, None)
    if profile.name.endswith('before'):
        env['RZSH_BIN']=str(original.resolve())
    start = clock()
    pid, fd = pty.fork()
    if not pid:
        os.chdir(cwd)
        os.execve('/bin/zsh', ['zsh','-il' if login else '-i'], env)
    buf = bytearray()
    def until(token):
        deadline = clock()+6
        while token not in buf:
            if not select.select([fd],[],[],max(0,deadline-clock()))[0]:
                raise RuntimeError((profile, token, bytes(buf[-800:])))
            chunk = os.read(fd,65536)
            if not chunk:
                raise RuntimeError(bytes(buf[-800:]))
            buf.extend(chunk)
        return (clock()-start)*1000
    try:
        ready = until(b'__RC_END__')
        prompt = until('➜'.encode())
        if any(err in buf for err in [b'command not found', b'no such file', b'parse error', b'not a function']):
            raise RuntimeError(bytes(buf[:800]))
        if check:
            until(b'rzsh-check')
            until('✗'.encode())
            buf.clear()
            os.write(fd,b'git status ')
            until(b'\x1b[32m')
            os.write(fd,b'\x15')
            buf.clear()
            os.write(fd,b'rzsh_missing_command ')
            until(b'\x1b[31m')
            os.write(fd,b'\x15')
        times=[]
        if login and compare:
            until(b'\x1b[?2004h')
            for _ in range(2):
                buf.clear()
                begin=clock()
                os.write(fd,b'git checKoU\t')
                until(b'kout')
                times.append((clock()-begin)*1000)
                os.write(fd,b'\x15')
        os.write(fd,b'exit\n')
        until(b'__BYE__')
        return (ready,prompt,*times)
    finally:
        os.close(fd)
        os.waitpid(pid,0)

with tempfile.TemporaryDirectory() as td:
    base = Path(td)
    repo = base/'work'
    subprocess.run(['git','init','-q','-b','rzsh-check',repo],check=True)
    (repo/'dirty').touch()
    os.environ['REFERENCE_PACK']=str(original.resolve())
    rows = []
    compare=original.is_file()
    prior_init=fast_init if '--same-loader' in sys.argv else native_init
    labels=['before' if compare else 'omz','rzsh']
    for mode in (['core','login'] if compare else ['core','full','login']):
        profiles = []
        for label, body in [(labels[0],prior_init if compare else original_init),('rzsh',fast_init)]:
            d = base/(mode+label)
            (d/'cache').mkdir(parents=True)
            (d/'.zsh_history').touch()
            profiles.append(d)
            for file in ['.zshenv','.zprofile']:
                if (home/file).is_file():
                    shutil.copy(home/file,d/file)
            (d/'.zshrc').write_text('ZSH_CACHE_DIR="$ZDOTDIR/cache"\n'+body+'\n'+
                (tail if mode!='core' else '')+'''
print -r -- __RC_END__
TRAPEXIT() { print -r -- __BYE__ }
''')
            if mode=='full':
                with (d/'.zshrc').open('a') as f:
                    f.write('''
alias -L > "$ZDOTDIR/aliases"
if (( $+functions[_rzsh_finish_completion] )) && [[ -n $_rzsh_audit_fd ]]; then
  _rzsh_finish_completion
fi
print -rl -- "$_comps[git]" "$_comps[ggl]" "${+functions[rbenv]}" "$(( $+functions[_zsh_highlight] || $+functions[_rzsh_highlight] ))" "$FNM_DIR" > "$ZDOTDIR/features"
''')
                session(d,repo,False,True)
                print(label,(d/'features').read_text().splitlines())
                (d/'.zshrc').write_text((d/'.zshrc').read_text().split('alias -L >')[0])
        if mode=='full':
            a,b = [set((d/'aliases').read_text().splitlines()) for d in profiles]
            print('alias differences:', sorted(a^b)[:15], 'shared lines:',len(a&b))
            assert a == b
            assert (profiles[0]/'features').read_bytes()==(profiles[1]/'features').read_bytes()
        data = [[],[]]
        for i in range(-3,n):
            for j in ([0,1] if i%2 else [1,0]):
                result = session(profiles[j],home,mode=='login')
                if i>=0:
                    data[j].append(result)
                    rows.append([mode,labels[j],i,*result]+(['',''] if compare and mode=='core' else []))
        for j in [0,1]:
            print(mode,labels[j],[(round(statistics.median(x),2),round(sorted(x)[int(.95*len(x)+.999)-1],2)) for x in zip(*data[j])],flush=True)
    with open('target/compare.csv' if compare else 'target/bench.csv','w') as f:
        csv.writer(f).writerows([['mode','shell','round','rc_ms','prompt_ms']+(['first_tab_ms','next_tab_ms'] if compare else [])]+rows)
