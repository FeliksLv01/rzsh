"""Compare rendered ANSI bytes and check optional modules with a disposable HOME."""
import os, subprocess, sys, tempfile
from pathlib import Path

binary=Path('target/release/rzsh').resolve()
original=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path.home()/'.oh-my-zsh'
with tempfile.TemporaryDirectory() as tmp:
    home=Path(tmp).resolve()
    repo=home/'repo space'
    config=home/'test.toml'
    config.write_text('')
    env=dict(HOME=str(home),ZDOTDIR=str(home),ZSH=str(original),ZSH_CACHE_DIR=str(home/'cache'),
        RZSH_CONFIG=str(config),BIN=str(binary),TERM='xterm-256color',LANG='en_US.UTF-8',PATH='/usr/bin:/bin:/usr/sbin:/sbin')
    (home/'cache').mkdir()
    def run(cwd,*args):
        return subprocess.check_output(args,env=env,cwd=cwd)
    def git(*args):
        return run(repo,'git',*args)
    def check(cwd):
        for code in ('0','1'):
            ref=run(cwd,'/bin/zsh','-dfc','''
                zstyle ':omz:update' mode disabled
                zstyle ':omz:alpha:lib:git' async-prompt no
                plugins=(git)
                ZSH_THEME=robbyrussell
                source "$ZSH/oh-my-zsh.sh"
                () { return $1 } "$1"
                print -rnP -- "$PROMPT"
            ''','ref',code)
            got=run(cwd,'/bin/zsh','-dfc','unsetopt promptsubst; print -rnP -- "$("$BIN" prompt "$1")"','test',code)
            assert ref==got,(cwd,code,ref,got)
    check(home)
    repo.mkdir()
    git('init','-q','-b','feature/100%done')
    git('config','user.name','Test')
    git('config','user.email','test@example.org')
    check(repo)
    (repo/'new').touch()
    check(repo)
    git('add','new')
    check(repo)
    git('commit','-qm','test')
    check(repo)
    git('checkout','-q','--detach')
    check(repo)
    git('tag','v1')
    check(repo)
    print('14/14 ANSI prompt comparisons passed')
    for module,probe in {
        '':'(( ! $+aliases[gst] && ! $+functions[compdef] ))',
        'git':'(( $+aliases[gst] && $+functions[ggl] )) && [[ $_comps[ggl] == _git ]]',
        'history':'[[ -o sharehistory ]]',
        'completion':'(( $+functions[compdef] ))',
        'directories':'[[ -o autocd ]]',
        'key-bindings':'[[ $(bindkey "^R") == *history-incremental-search-backward ]]',
        'shell':'(( $+functions[mkcd] ))',
    }.items():
        config.write_text(f'modules = {([module] if module else [])!r}')
        run(home,'/bin/zsh','-dfi','-c','eval "$("$BIN" init zsh)"\n'+probe)
    print('All six modules and prompt-only configuration passed')
    config.write_text('modules = ["git", "directories", "completion"]')
    digest=home/'.cache/rzsh/completion-v2-5.9.zwc'
    if Path('/usr/share/zsh/5.9/functions/_git').is_file():
        def probe(before,after):
            return run(home,'/bin/zsh','-dfi','-c',before+'\neval "$("$BIN" init zsh)"\n'+after)
        probe('', '[[ $_comps[git] == _git && $_services[ggl] == git-pull && $_comps[d] == _dirs ]]')
        assert digest.exists()
        os.utime(digest,(1,1))
        probe('', '[[ $fpath == *completion-v2-5.9.zwc* ]]')
        assert digest.stat().st_mtime>1
        local=home/'local'
        local.mkdir()
        (local/'_git').write_text('#compdef git\nprint -r -- custom-git\n')
        probe('fpath=("$HOME/local" $fpath)', '[[ $fpath[1] == "$HOME/local" && "$(_git)" == custom-git ]]')
        print('Cache rebuild, Git services and local completion priority passed')
    def suffix(folder=repo,untracked=True):
        out=run(folder,binary,'stream','0',folder,'true',str(untracked).lower(),'500')
        return out.decode().splitlines()[1]
    assert suffix(home)==''
    git('switch','-q','-c','nested/branch')
    nested=repo/'sub'
    nested.mkdir()
    (repo/'outside').touch()
    assert '✗' in suffix(nested)
    assert '✗' not in suffix(nested,False)
    git('config','status.showUntrackedFiles','no')
    assert '✗' not in suffix()
    git('add','outside')
    assert '✗' in suffix(nested,False)
    git('config','oh-my-zsh.hide-dirty','true')
    assert 'nested/branch' in suffix() and '✗' not in suffix()
    git('config','oh-my-zsh.hide-info','true')
    assert suffix()==''
    config.write_text('git_timeout_ms = 0\n')
    assert b'timeout' in run(repo,binary,'timings')
    config.write_text('git_status = false\n')
    assert b'disabled' in run(repo,binary,'timings')
    print('Nested directory, untracked, staged, visibility and Git deadline passed')
