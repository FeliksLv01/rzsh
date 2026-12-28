# Only Zsh owns the line editor. Rust sends the prompt and Git suffix separately.
autoload -Uz add-zsh-hook
unsetopt promptsubst promptbang
setopt promptpercent
_rzsh_close() {
  if [[ -n $_rzsh_fd ]]; then
    zle -F "$_rzsh_fd" 2>/dev/null
    exec {_rzsh_fd}<&-
    unset _rzsh_fd
  fi
}
_rzsh_git_ready() {
  local suffix
  [[ $1 == $_rzsh_fd ]] || return 0
  IFS= read -r -u "$1" suffix
  _rzsh_close
  if [[ -n $suffix ]]; then
    PROMPT+=$suffix
    zle .reset-prompt
    zle -R
  fi
}
_rzsh_prompt() {
  local code=$?
  _rzsh_close
  local first
  exec {_rzsh_fd}< <(exec "$_rzsh_bin" stream "$code" "$PWD" "$_rzsh_git" "$_rzsh_untracked" "$_rzsh_timeout")
  # Overlap the first renderer process with the audited completion restore.
  if [[ -n $_rzsh_audit_fd ]]; then
    _rzsh_finish_completion
  fi
  if IFS= read -r -u "$_rzsh_fd" first; then
    PROMPT=$first
    zle -F "$_rzsh_fd" _rzsh_git_ready
  else
    _rzsh_close
    PROMPT='%c %# '
  fi
  return 0
}
add-zsh-hook precmd _rzsh_prompt
add-zsh-hook preexec _rzsh_close
