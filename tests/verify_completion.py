"""Verify registration before the first interactive prompt, including early compdef calls and fpath changes."""
import os,sys,subprocess,tempfile,pty,select,time
from pathlib import Path
binary=Path(sys.argv[1] if len(sys.argv)>1 else 'target/release/rzsh').resolve()
with tempfile.TemporaryDirectory() as d:
    h=Path(d)
    env=dict(os.environ,TERM='xterm-256color',ZDOTDIR=d,XDG_CACHE_HOME=d,XDG_STATE_HOME=d,RZSH_BIN=str(binary),RZSH_CONFIG=str(Path('examples/full.toml').resolve()))
    base='eval "$("$RZSH_BIN" init zsh)"\n'
    subprocess.run(['/bin/zsh','-dfi','-c',base],env=env,check=True)
    (h/'private').mkdir()
    (h/'private/_zztest').write_text('#compdef zztest\n')
    for before,after,expected in [
        ('','','ready _git git-pull _dirs'),
        ('','compdef _git mygit','ready _git git-pull _dirs _git'),
        ('','fpath=("$ZDOTDIR/private" $fpath)','added _git git-pull _dirs _zztest'),
    ]:
        script=before+'\n'+base+after+'''
probe_completion() {
  local mode=added
  [[ -z $_rzsh_audit_fd && -z $_comp_secure && -z $_comps[zztest] ]] && mode=ready
  print -r -- "RESULT $mode $_comps[git] $_services[ggl] $_comps[d] $_comps[mygit]$_comps[zztest] END"
}
precmd_functions+=(probe_completion)
'''
        (h/'.zshrc').write_text(script)
        pid,fd=pty.fork()
        if not pid:
            os.chdir(h)
            os.execve('/bin/zsh',['zsh','-i'],env)
        buf=b''
        try:
            while b' END' not in buf and select.select([fd],[],[],4)[0]:
                buf+=os.read(fd,8192)
            print(buf[:280])
            assert ('RESULT '+expected+' ').encode() in buf
        finally:
            os.close(fd)
            os.waitpid(pid,0)
