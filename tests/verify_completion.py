"""Verify registration before the first interactive prompt, including early compdef calls and fpath changes."""
import os,sys,subprocess,tempfile,pty,select
from pathlib import Path
binary=Path(sys.argv[1] if len(sys.argv)>1 else 'target/release/rzsh').resolve()
with tempfile.TemporaryDirectory() as d:
    h=Path(d)
    env=dict(os.environ,HOME=d,TERM='xterm-256color',ZDOTDIR=d,XDG_CACHE_HOME=d,XDG_STATE_HOME=d,RZSH_BIN=str(binary),RZSH_CONFIG=str(Path('examples/full.toml').resolve()))
    base='eval "$("$RZSH_BIN" init zsh)"\n'
    subprocess.run(['/bin/zsh','-dfi','-c',base],env=env,check=True)
    (h/'private').mkdir()
    (h/'private/_zztest').write_text('#compdef zztest\n')
    # Bun checks for compinit itself, then registers its completion immediately.
    bun = """
if ! command -v compinit >/dev/null; then
  autoload -U compinit && compinit
fi
compdef _bun bun
"""
    for after,command,expected in [
        ('','git','_git'),
        ('compdef _git mygit','mygit','_git'),
        (bun,'bun','_bun'),
        ('autoload -Uz compinit && compinit -i -D; compdef _custom custom','custom','_custom'),
        ('fpath=("$ZDOTDIR/private" $fpath)','zztest','_zztest'),
    ]:
        env['CHECK_COMMAND']=command
        script=base+'was_parallel=${+_rzsh_audit_fd}\n'+after+'''
probe_completion() {
  local mode=ready
  [[ $was_parallel == 1 && -z $_rzsh_audit_fd && -z $_rzsh_paths && -z $_comp_secure ]] || mode=failed
  print -r -- "RESULT $mode $_comps[git] $_services[ggl] $_comps[d] $_comps[$CHECK_COMMAND] END"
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
            assert f'RESULT ready _git git-pull _dirs {expected} END'.encode() in buf, (command,buf[:500])
        finally:
            os.close(fd)
            os.waitpid(pid,0)
