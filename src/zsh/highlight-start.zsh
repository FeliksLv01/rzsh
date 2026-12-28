# Use the shell's tokenizer and command tables, as in upstream main.
# Spawn without waiting for the Rust listener. ZLE completes the handshake
# once the child has written its socket address, even on an idle prompt.
_rzsh_spawn_highlighter() {
  [[ -z $_rzsh_hello && -z $_rzsh_socket ]] || return 0
  zmodload zsh/net/socket || return 1
  exec {_rzsh_hello}< <(exec "$_rzsh_bin" highlight 2>/dev/null)
}
_rzsh_connect() {
  [[ -z $_rzsh_socket ]] || return 0
  local sock REPLY
  _rzsh_spawn_highlighter || return 1
  {
    IFS= read -rt 1 -u $_rzsh_hello sock || return 1
    zsocket "$sock" 2>/dev/null || return 1
    typeset -g _rzsh_socket=$REPLY
  } always {
    exec {_rzsh_hello}<&-
    unset _rzsh_hello
  }
}
_rzsh_highlighter_ready() {
  zle -F "$1" 2>/dev/null
  [[ $1 == $_rzsh_hello ]] || return 0
  if _rzsh_connect; then
    if (( $+functions[_zsh_highlight] )); then
      exec {_rzsh_socket}>&-
      unset _rzsh_socket
    elif [[ -n $BUFFER ]]; then
      _rzsh_highlight
      zle -R
    fi
  fi
  return 0
}
if [[ -o interactive && -o zle && -t 0 && -z $ZSH_EXECUTION_STRING &&
      -z $_rzsh_socket && -z $_rzsh_hello ]] && (( ! $+functions[_zsh_highlight] )); then
  zle -N _rzsh_highlighter_ready
  if _rzsh_spawn_highlighter; then
    zle -Fw "$_rzsh_hello" _rzsh_highlighter_ready || _rzsh_connect
  fi
fi
