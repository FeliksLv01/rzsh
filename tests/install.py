"""Exercise a clean installation and interactive redraw in an isolated home."""
from pathlib import Path
import os, pty, subprocess, tempfile, time, select, sys, signal

exe = Path(sys.argv[1] if len(sys.argv)>1 else 'target/release/rzsh').resolve()
with tempfile.TemporaryDirectory(prefix='rzsh install ') as tmp:
    root = Path(tmp)
    env = dict(HOME=tmp, ZDOTDIR=tmp, TERM='xterm-256color', LANG='en_US.UTF-8',
               PATH='/usr/bin:/bin:/usr/sbin:/sbin', SHELL_SESSIONS_DISABLE='1')
    rc = root/'.zshrc'
    rc.write_text('export TEST=1\n')
    installed = root/'.local/bin/rzsh'
    cfg = root/'.config/rzsh.toml'
    def run(*args):
        subprocess.run(args, check=True, env=env, cwd=root)
    run(exe,'install')
    cfg.write_text(cfg.read_text()+'\n# local edit\n')
    run(exe,'install','minimal')
    assert 'local edit' in cfg.read_text() and rc.read_text().count('>>> rzsh')==1
    run('/bin/zsh','-dic','[[ $aliases[gst] == "git status" && $TEST == 1 && $+functions[_rzsh_highlight] == 1 ]]')
    run('/bin/zsh','-dic',"""
        [[ $widgets[zle-line-finish] == user:azhw:zle-line-finish &&
           $widgets[zle-line-pre-redraw] == user:azhw:zle-line-pre-redraw ]] || exit 1
        typeset -a region_highlight
        BUFFER='echo (x)' CURSOR=5
        _rzsh_highlight
        [[ $region_highlight[-1] == '7 8 standout memo=rzsh' ]] || exit 1
        WIDGET=zle-line-finish
        _rzsh_highlight
        [[ $region_highlight[-1] == '7 8 fg=blue,bold memo=rzsh' ]]
    """)
    pid,fd=pty.fork()
    if not pid:
        os.chdir(root)
        os.execve('/bin/zsh',['zsh','-di'],env)
    def read_until(marker):
        data=b''
        end=time.monotonic()+5
        while marker not in data:
            if not select.select([fd],[],[],max(0,end-time.monotonic()))[0]:
                raise AssertionError((marker,data[-500:]))
            data+=os.read(fd,8192)
        return data
    try:
        read_until('➜'.encode())
        for word,color in [('gst',32),('definitely_missing_command',31),('echo "中文"',33),('git',32)]:
            os.write(fd,word.encode())
            data=read_until(f'\033[{color}m'.encode())
            assert b'_rzsh_' not in data, data
            os.write(fd,b'\x15')
            time.sleep(.05)
    finally:
        os.kill(pid,signal.SIGHUP)
        os.close(fd)
        os.waitpid(pid,0)
    run(installed,'uninstall')
    assert not installed.exists() and cfg.exists() and rc.read_text()=='export TEST=1\n'
    run(exe,'install')
    run(installed,'uninstall','--purge')
    assert not cfg.exists()
    print('Install, upgrade, ZLE redraw, uninstall and purge passed')
