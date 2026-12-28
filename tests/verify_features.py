"""Regression tests for completion cache isolation, brackets, unlimited tokens, autosuggestions, git helpers, and doctor."""
from pathlib import Path
import os
import subprocess
import sys
import tempfile

binary = Path(sys.argv[1] if len(sys.argv) > 1 else 'target/release/rzsh').resolve()
root = Path.cwd().resolve()


def run_zsh(script: str, env: dict[str, str], cwd: Path = root) -> str:
    return subprocess.check_output(
        ['/bin/zsh', '-df', '-c', script],
        env=env,
        cwd=cwd,
        text=True,
    )


with tempfile.TemporaryDirectory(prefix='rzsh features ') as tmp:
    base = Path(tmp).resolve()
    env = dict(
        os.environ,
        HOME=str(base),
        ZDOTDIR=str(base),
        XDG_CACHE_HOME=str(base / 'cache'),
        XDG_CONFIG_HOME=str(base / 'config'),
        RZSH_BIN=str(binary),
        TERM='xterm-256color',
        LANG='en_US.UTF-8',
    )

    # 1. Completion digest cache isolation across distinct fpath directories
    for tag in ('a', 'b'):
        d = base / tag
        d.mkdir()
        for fn in (
            '_git', '_main_complete', '_arguments', '_normal',
            '_description', '_tags', '_alternative', '_path_files',
        ):
            (d / fn).write_text(f'#compdef {fn}\nprint -r -- {tag}\n')
    for tag in ('a', 'b'):
        got = run_zsh(
            f'''
            _rzsh_register_modules() {{ :; }}
            fpath=("{base / tag}" $fpath)
            source "{root / 'src/zsh/compinit.zsh'}"
            autoload -Uz _git
            _git
            ''',
            env,
        ).strip()
        assert got == tag, (tag, got)
    digests = list((base / 'cache/rzsh').glob('completion-v2-*.zwc'))
    assert len(digests) == 2, digests
    print('1. Completion digest cache isolation passed')

    # 2. Brackets ([)] mismatch, custom ZSH_HIGHLIGHT_STYLES level count, and >10,000 tokens
    out = run_zsh(
        f'''
        typeset -A ZSH_HIGHLIGHT_STYLES
        typeset -a region_highlight
        _rzsh_bin="{binary}"
        _rzsh_highlight_brackets=true
        _rzsh_highlight_max_len=0
        source "{root / 'src/zsh/highlight.zsh'}"
        _rzsh_connect || exit 1
        BUFFER='([)]' CURSOR=0
        _rzsh_paint || exit 2
        [[ "${{(j:, :)region_highlight}}" == *"0 1 fg=red,bold memo=rzsh"* ]] || exit 3
        [[ "${{(j:, :)region_highlight}}" == *"1 2 fg=red,bold memo=rzsh"* ]] || exit 4
        [[ "${{(j:, :)region_highlight}}" == *"2 3 fg=red,bold memo=rzsh"* ]] || exit 5
        [[ "${{(j:, :)region_highlight}}" == *"3 4 fg=red,bold memo=rzsh"* ]] || exit 6
        [[ "${{(j:, :)region_highlight}}" != *"fg=blue,bold"* && "${{(j:, :)region_highlight}}" != *"fg=green,bold"* ]] || exit 7

        ZSH_HIGHLIGHT_STYLES[bracket-level-1]="fg=cyan"
        ZSH_HIGHLIGHT_STYLES[bracket-level-2]="fg=yellow"
        region_highlight=()
        BUFFER='((()))'
        _rzsh_paint || exit 8
        [[ "${{(j:, :)region_highlight}}" == *"2 3 fg=cyan memo=rzsh"* ]] || exit 9
        [[ "${{(j:, :)region_highlight}}" == *"1 2 fg=yellow memo=rzsh"* ]] || exit 10
        [[ "${{(j:, :)region_highlight}}" == *"0 1 fg=cyan memo=rzsh"* ]] || exit 11

        region_highlight=()
        local -a many
        many=({{1..10050}})
        BUFFER="echo $many"
        local -a toks=(${{(z)BUFFER}})
        (( $#toks == 10051 )) || exit 12
        _rzsh_paint || exit 13
        [[ -n $_rzsh_socket && $#region_highlight -ge 10051 ]] || exit 14
        print -r -- ok
        ''',
        env,
    ).strip()
    assert out == 'ok', out
    print('2. Brackets mismatch, dynamic level cycling, and 10k+ tokens passed')

    # 3. Autosuggestions with EXTENDED_HISTORY, metafied UTF-8, live record, and accept
    hist = base / '.zsh_history'
    raw = b': 1700000000:0;git status --short\n: 1700000001:0;echo '
    raw += bytes([0x83, 0xE4 ^ 0x20, 0x83, 0xB8 ^ 0x20, 0x83, 0xAD ^ 0x20]) + b' hello\n'
    hist.write_bytes(raw)
    out = run_zsh(
        f'''
        typeset -a region_highlight
        _rzsh_bin="{binary}"
        _rzsh_highlight_on=false
        _rzsh_suggest_on=true
        _rzsh_suggest_style="fg=8"
        HISTFILE="{hist}"
        source "{root / 'src/zsh/highlight.zsh'}"
        _rzsh_connect || exit 1

        BUFFER='git st' CURSOR=6 PREBUFFER='' REGION_ACTIVE=0 PENDING=0 WIDGET=self-insert
        _rzsh_suggest
        [[ $POSTDISPLAY == 'atus --short' ]] || exit 2
        [[ "${{(j:, :)region_highlight}}" == *"6 18 fg=8 memo=rzsh-suggest"* ]] || exit 3

        # Queued motion preserves a suggestion. Typing into the buffer invalidates it.
        PENDING=1 CURSOR=0
        _rzsh_suggest
        [[ $POSTDISPLAY == 'atus --short' ]] || exit 20
        BUFFER='git xx'
        _rzsh_suggest
        [[ -z $POSTDISPLAY ]] || exit 21
        PENDING=0
        BUFFER='echo 中' CURSOR=6
        _rzsh_suggest
        [[ $POSTDISPLAY == ' hello' ]] || exit 4

        _rzsh_suggest_record 'git status --branch'
        BUFFER='git st' CURSOR=6
        _rzsh_suggest
        [[ $POSTDISPLAY == 'atus --branch' ]] || exit 5

        _rzsh_suggest_accept_all
        [[ $BUFFER == 'git status --branch' && -z $POSTDISPLAY ]] || exit 6

        WIDGET=zle-line-finish
        _rzsh_suggest
        [[ -z $POSTDISPLAY ]] || exit 7

        # P0: Truncating HISTFILE to 0 bytes clears both file and session suggestions
        WIDGET=self-insert
        : > "{hist}"
        BUFFER='git st' CURSOR=6
        _rzsh_suggest
        [[ -z $POSTDISPLAY ]] || exit 8

        # P1: Switching HISTFILE isolates suggestions from previous file/session
        local hist2="{base / '.zsh_history_2'}"
        print -r -- ': 1:0;cargo build --release' > "$hist2"
        _rzsh_suggest_record 'git push origin main'
        HISTFILE="$hist2"
        BUFFER='git p' CURSOR=5
        _rzsh_suggest
        [[ -z $POSTDISPLAY ]] || exit 9
        BUFFER='cargo b' CURSOR=7
        _rzsh_suggest
        [[ $POSTDISPLAY == 'uild --release' ]] || exit 10
        print -r -- ok
        ''',
        env,
    ).strip()
    assert out == 'ok', out
    print('3. Autosuggestions (history, metafied UTF-8, live record, accept) passed')

    # 4. Rust git helpers (gix)
    repo = base / 'repo'
    repo.mkdir()
    for args in (
        ['git', 'init', '-q', '-b', 'main'],
        ['git', 'config', 'user.name', 'Test'],
        ['git', 'config', 'user.email', 't@e.org'],
    ):
        subprocess.run(args, cwd=repo, check=True, env=env)
    (repo / 'f').write_text('x\n')
    subprocess.run(['git', 'add', 'f'], cwd=repo, check=True, env=env)
    subprocess.run(['git', 'commit', '-qm', '--wip-- test'], cwd=repo, check=True, env=env)
    assert subprocess.check_output([binary, 'git', 'current-branch'], cwd=repo, env=env, text=True).strip() == 'main'
    assert subprocess.check_output([binary, 'git', 'main-branch'], cwd=repo, env=env, text=True).strip() == 'main'
    assert subprocess.check_output([binary, 'git', 'wip'], cwd=repo, env=env, text=True).strip() == 'WIP!!'
    print('4. Rust git helpers passed')

    # 5. rzsh doctor
    doctor_out = subprocess.check_output([binary, 'doctor'], cwd=repo, env=env, text=True)
    for field in ('rzsh ', 'binary:', 'zsh:', 'config:', 'zshrc:', 'cache:', 'git:'):
        assert field in doctor_out, (field, doctor_out)
    print('5. rzsh doctor passed')
