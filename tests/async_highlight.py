"""Hold the Rust listener until after a keypress and verify repaint without a second key."""
import os
import pty
import select
import signal
import sys
import tempfile
import time
from pathlib import Path

exe = Path(sys.argv[1] if len(sys.argv) > 1 else 'target/release/rzsh').resolve()
with tempfile.TemporaryDirectory() as tmp:
    home = Path(tmp)
    stub = home/'delayed'
    stub.write_text('''#!/bin/sh
echo started >> "$HOME/starts"
while ! test -e "$HOME/go"; do sleep .01; done
exec "$REAL_BIN" "$@"
''')
    stub.chmod(0o700)
    (home/'.zshrc').write_text('''_rzsh_bin=$HOME/delayed
source src/zsh/highlight-start.zsh
source src/zsh/highlight.zsh
PS1='ready> '
''')
    pid, fd = pty.fork()
    if not pid:
        os.execve('/bin/zsh', ['zsh','-di'], dict(
            HOME=tmp, ZDOTDIR=tmp, REAL_BIN=str(exe), TERM='xterm-256color',
            PATH='/usr/bin:/bin', LANG='en_US.UTF-8', SHELL_SESSIONS_DISABLE='1'))

    def until(marker):
        end = time.monotonic() + 5
        data = b''
        while marker not in data:
            assert select.select([fd], [], [], max(0, end - time.monotonic()))[0], data
            data += os.read(fd, 8192)
        return data

    try:
        until(b'ready> ')
        deadline = time.monotonic()+1
        while not (home/'starts').exists() and time.monotonic()<deadline:
            time.sleep(.01)
        assert (home/'starts').exists(), 'worker must start before typing'
        os.write(fd, b'echo')
        assert b'\x1b[32m' not in until(b'echo')
        (home/'go').touch()
        until(b'\x1b[32m')
        assert (home/'starts').read_text().splitlines() == ['started']
        print('Async startup, input before readiness and automatic repaint passed')
    finally:
        (home/'go').touch()
        os.kill(pid, signal.SIGHUP)
        os.close(fd)
        os.waitpid(pid,0)
