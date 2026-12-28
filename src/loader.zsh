# Source this file from .zshrc. Nothing outside rzsh is cached.
() {
  emulate -L zsh
  local bin=${RZSH_BIN:-$HOME/.local/bin/rzsh}
  local cfg=${RZSH_CONFIG:-${XDG_CONFIG_HOME:-$HOME/.config}/rzsh.toml}
  local dir=${XDG_CACHE_HOME:-$HOME/.cache}/rzsh
  local file="$dir/start-$ZSH_VERSION.zsh" key saved
  typeset -g _rzsh_start=
  [[ -x $bin ]] || return 1
  [[ -d $dir ]] || (umask 077; command mkdir -p -- "$dir") || return 1
  [[ -O $dir && ! -L $dir ]] || return 1
  zmodload -F zsh/stat b:zstat || return 1
  local -A stat
  zstat -H stat -- "$dir" || return 1
  (( (stat[mode] & 8#022) == 0 )) || return 1
  zstat -H stat -- "$bin" || return 1
  key="# ${(qqqq)bin} $stat[inode] $stat[size] $stat[ctime] ${(qqqq)cfg}"
  if [[ -r $cfg ]]; then
    local content=$(<"$cfg")
    key+=" ${(qqqq)content}"
  elif [[ -n $RZSH_CONFIG || -e $cfg ]]; then
    return 1
  fi
  if [[ -O $file && ! -L $file && -O $file.zwc && ! -L $file.zwc && $file -nt $bin ]]; then
    IFS= read -r saved < "$file"
  fi
  if [[ $key != "$saved" ]]; then
    local tmp lockfd
    zmodload zsh/system || return 1
    : >> "$dir/init.lock" || return 1
    zsystem flock -t 5 -f lockfd "$dir/init.lock" || return 1
    {
      if [[ -O $file && ! -L $file && -O $file.zwc && ! -L $file.zwc && $file -nt $bin ]] &&
         IFS= read -r saved < "$file" && [[ $key == "$saved" ]]; then
        _rzsh_start=$file
        return 0
      fi
      tmp=$(command mktemp -d "$dir/build.XXXXXXXX") || return 1
      {
        { print -r -- "$key"; "$bin" init zsh } > "$tmp/init.zsh" || return 1
        zcompile -UR "$tmp/init.zsh" || return 1
        command mv -f "$tmp/init.zsh" "$file" || return 1
        command mv -f "$tmp/init.zsh.zwc" "$file.zwc" || return 1
      } always {
        [[ ! -f $tmp/init.zsh ]] || command unlink "$tmp/init.zsh"
        [[ ! -f $tmp/init.zsh.zwc ]] || command unlink "$tmp/init.zsh.zwc"
        command rmdir "$tmp" 2>/dev/null
      }
    } always {
      zsystem flock -u $lockfd
    }
  fi
  _rzsh_start=$file
}
if [[ -n $_rzsh_start ]]; then
  source "$_rzsh_start"
else
  eval "$("${RZSH_BIN:-$HOME/.local/bin/rzsh}" init zsh)"
fi
unset _rzsh_start
