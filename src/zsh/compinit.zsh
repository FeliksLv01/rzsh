_rzsh_completion_digest() {
  local -a names sources
  names=(_git _main_complete _arguments _normal _description _tags _alternative _path_files)
  local idx=0 i fn dir src rebuild=0 all_sys=1
  [[ -O $_rzsh_cache ]] || return 0
  for (( i = 1; i <= $#fpath; ++i )); do
    if [[ -f "${fpath[i]}/_main_complete" ]]; then
      idx=$i
      break
    fi
  done
  (( idx )) || return 0
  local base="${fpath[idx]}"
  local system="/usr/share/zsh/$ZSH_VERSION/functions"
  for fn in "${names[@]}"; do
    src=""
    if [[ -f "$base/$fn" ]]; then
      src="$base/$fn"
    else
      for dir in "${fpath[idx,-1]}"; do
        if [[ -f "$dir/$fn" ]]; then
          src="$dir/$fn"
          break
        fi
      done
    fi
    [[ -n $src ]] || return 0
    [[ $src == "$system/$fn" ]] || all_sys=0
    sources+=("$src")
  done
  local cache="$_rzsh_cache/completion-v2-$ZSH_VERSION.zwc"
  if (( ! all_sys )); then
    local key="${(j:\n:)sources}" ch
    local -i h=5381 k
    for (( k = 1; k <= $#key; ++k )); do
      ch=${key[k]}
      (( h = ((h * 33) + #ch) & 0x7fffffffffffffff ))
    done
    local tag=${$(([#16]h))#16#}
    cache="$_rzsh_cache/completion-v2-$ZSH_VERSION-$tag.zwc"
  fi
  for src in "${sources[@]}"; do
    [[ $cache -nt $src ]] || rebuild=1
  done
  if (( rebuild )); then
    local tmp="$_rzsh_cache/comp-$ZSH_VERSION-$$.zwc"
    zcompile -Uz -M "$tmp" "${sources[@]}" && command mv -f -- "$tmp" "$cache" || return 0
  fi
  # Insert adjacent to the system functions so that earlier overrides still win.
  [[ -O $cache ]] && fpath[idx]=("$cache" "$base")
  return 0
}

typeset -g _rzsh_cache="${XDG_CACHE_HOME:-$HOME/.cache}/rzsh"
[[ -d $_rzsh_cache ]] || (umask 077; command mkdir -p -- "$_rzsh_cache")

# Run Zsh's real audit on every launch. Return the file count that compinit
# checks against its dump, only when the complete search path passed.
_rzsh_audit() {
  emulate -L zsh
  local _i_check=yes _i_fail=ign _i_q _i_line _i_file
  local -a _i_files _i_addfiles _i_wdirs _i_wfiles
  autoload -Uz compaudit
  compaudit >/dev/null || return 1
  [[ "${(j: :)${(@q)fpath}}" == "$_rzsh_paths" && $#_i_files -gt 0 ]] || return 1
  print -r -- $#_i_files
}

_rzsh_finish_completion() {
  local dump="$_rzsh_cache/completions-$HOST-$ZSH_VERSION" count
  local -a header
  if [[ -n $_rzsh_audit_fd ]]; then
    IFS= read -r -u "$_rzsh_audit_fd" count || count=
    exec {_rzsh_audit_fd}<&-
    unset _rzsh_audit_fd
    # A plugin may have run compinit while the audit was pending. Restoring
    # our dump again would discard the registrations it just made.
    if (( $+functions[compdef] && $+_comps && $+_comp_setup )); then
      unset _rzsh_paths
      _rzsh_register_modules
      return 0
    fi
    unfunction compdef
  fi
  autoload -Uz compinit
  if [[ -n $count && "$_rzsh_paths" == "${(j: :)${(@q)fpath}}" && -s $dump && -O $dump ]] &&
      IFS=$' \t' read -rA header < "$dump" &&
      [[ $header[1] == '#files:' && $header[2] == $count && $header[4] == "$ZSH_VERSION" ]]; then
    # The same audit and dump validation have already completed in parallel.
    compinit -C -d "$dump" || return 1
  else
    compinit -i -d "$dump" || return 1
  fi
  _rzsh_completion_digest
  unset _rzsh_paths
  _rzsh_register_modules
  if [[ -s $dump && ! $dump.zwc -nt $dump ]]; then
    zcompile -R "$dump"
  fi
  return 0
}

if (( $+functions[compdef] )); then
  _rzsh_register_modules
elif [[ $_rzsh_parallel == true && ! -v _comp_setup && -o interactive && -t 0 && -z $ZSH_EXECUTION_STRING &&
        -s "$_rzsh_cache/completions-$HOST-$ZSH_VERSION" ]]; then
  # Bun and similar scripts probe for compinit before calling compdef.
  # Advertise it now so they use our deferred compdef instead of reinitializing.
  autoload -Uz compinit
  typeset -g _rzsh_paths="${(j: :)${(@q)fpath}}"
  exec {_rzsh_audit_fd}< <(_rzsh_audit)
  compdef() {
    _rzsh_finish_completion || return 1
    compdef "$@"
  }
else
  _rzsh_finish_completion
fi
