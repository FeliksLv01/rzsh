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
    if (( $+functions[_zsh_highlight] )) && [[ ${_rzsh_suggest_on:-false} != true ]]; then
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
      -z ${_rzsh_socket-} && -z ${_rzsh_hello-} ]] &&
   ( [[ ${_rzsh_highlight_on:-true} != false ]] && (( ! $+functions[_zsh_highlight] )) ||
     [[ ${_rzsh_suggest_on:-false} == true ]] && (( ! $+functions[_zsh_autosuggest_start] )) ); then
  zle -N _rzsh_highlighter_ready
  if _rzsh_spawn_highlighter; then
    zle -Fw "$_rzsh_hello" _rzsh_highlighter_ready || _rzsh_connect
  fi
fi

# Upstream removes one escape layer per backtick and translates offsets back.
_rzsh_backtick() {
  local text=$1 unescaped='' char
  local -a positions
  local -i i
  for ((i=1; i<=$#text; ++i)); do
    positions+=("${_rzsh_offsets[$2+i]:-$(( $2+i-1 ))}")
    char=$text[i]
    if [[ $char == '\' && $text[i+1] == ('$'|'`'|'\') ]]; then
      (( ++i ))
      char=$text[i]
    fi
    unescaped+=$char
  done
  positions+=("${_rzsh_offsets[$2+i]:-$(( $2+i-1 ))}")
  local -a _rzsh_offsets=("${positions[@]}")
  _rzsh_paint 0 "$3" "$unescaped"
}
_rzsh_paint() {
  local offset=${1:--$#PREBUFFER} depth=${2:-0}
  (( depth < 24 )) || return 0
  local input=${3-$PREBUFFER$BUFFER}
  local comments=$options[interactivecomments] auto=$options[autocd] glob=$options[glob]
  local split=$options[shwordsplit] dirs=$options[pathdirs]
  local flags=
  [[ -o rcquotes ]] && flags+=rcquotes
  [[ $glob == on ]] && flags+=glob
  [[ $auto == on ]] && flags+=autocd
  [[ -o multios && ! ( $depth -gt 0 && $input == '<'* ) ]] && flags+=multi
  [[ -o ignorebraces || -o ignoreclosebraces ]] && flags+=literal
  [[ ${_rzsh_finishing:-0} == 1 || $WIDGET == zle-line-finish ]] && flags+=finish
  (( depth > 0 )) && flags+=nested
  if (( ! depth )) && [[ $_rzsh_highlight_brackets == true ]]; then
    local -i levels=0
    while (( $+ZSH_HIGHLIGHT_STYLES[bracket-level-$((levels+1))] )); do
      (( ++levels ))
    done
    flags+=,brackets
    (( levels )) && flags+=",levels:$levels"
    [[ ${_rzsh_finishing:-0} != 1 && $WIDGET != zle-line-finish ]] && flags+=",cursor:$(( $#PREBUFFER + CURSOR ))"
  fi
  local equals_opt=$options[equals] dir
  emulate -L zsh
  setopt extendedglob
  local -a tokens facts expansion seen values
  local head param j candidate broken_tick=0
  local word name kind file result a b key style
  if [[ $comments == on ]]; then
    tokens=(${(zZ+c+)input})
  else
    tokens=(${(z)input})
  fi
  [[ $4 == arithmetic-inner ]] && comments=arithmetic
  for word in "${tokens[@]}"; do
    name=${(Q)word}
    kind=unknown-token file=- param=''
    # Limit indirect lookups to simple identifiers. Never evaluate subscripts.
    if (( ! $+aliases[$word] )) && [[ $word == '$'[a-zA-Z_][a-zA-Z0-9_]# || $word == '${'[a-zA-Z_][a-zA-Z0-9_]#'}' ]]; then
      param=${${word#\$}#\{}
      param=${param%\}}
      if [[ $parameters[$param] != *special* || $param == PWD || $param == HOME ]]; then
        values=("${(@P)param}")
        [[ $split == on ]] && values=(${=values})
        name=$values[1]
      else
        param=''
      fi
    fi
    if [[ $name == "$word" ]] && (( $+galiases[$name] )); then kind=global-alias
    elif [[ $name == "$word" ]] && (( $+aliases[$name] )); then
      expansion=("$name")
      seen=()
      while (( $#expansion && $+aliases[$expansion[1]] && $#seen < 16 )); do
        head=$expansion[1]
        (( ${seen[(Ie)$head]} )) && break
        seen+=("$head")
        expansion=(${(z)aliases[$head]} "${expansion[@]:1}")
      done
      head=$expansion[1]
      if [[ $head == '()' && $depth -lt 4 ]]; then
        # Probe anonymous function bodies in isolation, including unknown commands.
        () {
          local -a region_highlight
          local _rzsh_invalid=0
          _rzsh_paint 0 $((depth+1)) "$aliases[$word]" alias-body || return 1
          (( ! _rzsh_invalid ))
        } && kind=alias || kind=alias-invalid
      elif [[ -n $head && $head != '>' && $head != '<' && $head != '()' && $head != *=* ]] &&
         ! (( $+aliases[$head] || $+functions[$head] || $+builtins[$head] || $+commands[$head] || ${reswords[(Ie)$head]} )) &&
         [[ ! ( -x $head && ( ! -d $head || $auto == on ) ) && ! ( $head == '#'* && $comments == on ) ]]; then
        kind=alias-invalid
      else
        kind="alias:${(j: :)expansion}"
      fi
    elif [[ $name == *.* ]] && (( $+saliases[${name:e}] )); then kind=suffix-alias
    elif [[ $name == "$word" ]] && (( ${reswords[(Ie)$name]} )); then kind=reserved-word
    elif (( $+functions[$name] )); then kind=function
    elif (( $+builtins[$name] )); then kind=builtin
    elif (( $+commands[$name] )); then kind=command
    fi
    if [[ -n $param ]]; then
      if [[ -z $name ]]; then kind=elided
      elif [[ $name == '()' ]]; then kind=invalid-expansion
      elif [[ $name == (sudo|env|command|exec|noglob|nice|doas) && $kind != unknown-token ]]; then
        kind="modifier:$name"
        [[ $values[2] == -[a-zA-Z] ]] && kind+=" $values[2]"
      fi
    fi
    if [[ $dirs == on && $kind == unknown-token && $name == */* && $name != (/*|./*|../*) ]]; then
      for candidate in "${path[@]}"; do
        if [[ -x $candidate/$name && ! -d $candidate/$name ]]; then kind=command; break; fi
      done
    fi
    [[ $word == '~/'* ]] && name=$HOME/${name[3,-1]}
    [[ $word == '~' ]] && name=$HOME
    if [[ $word == '~'?*/* ]]; then
      dir=${${word%%/*}#\~}
      (( $+nameddirs[$dir] )) && name=$nameddirs[$dir]/${name#*/}
    fi
    if [[ $word == *=* && $word != '='* ]]; then name=${name#*=}; fi
    for dir in "${ZSH_HIGHLIGHT_DIRS_BLACKLIST[@]}"; do
      if [[ ${name:A} == "${dir:A}" || ${name:A} == "${dir:A}"/* ]]; then
        name=''
        break
      fi
    done
    if [[ $word == '='?* && $word != '=('* && $equals_opt == on ]]; then
      if (( $+commands[${word[2,-1]}] )); then file=path; else file=unknown-token; fi
    elif [[ -z $param && $word == *'$'* && $word != *'\$'* ]]; then :
    elif [[ -n $name ]]; then
      file="?$name"
    fi
    kind=${kind//$'\0'/}
    facts+=("$word" "$kind" "$file")
  done
  [[ -n $_rzsh_socket ]] || _rzsh_connect || return 1
  if ! print -rN -u $_rzsh_socket -- $#tokens "$input" "$comments" "$flags" "$PWD" "${facts[@]}" ||
     ! IFS= read -rt 0.15 -u $_rzsh_socket result; then
    exec {_rzsh_socket}>&-
    unset _rzsh_socket
    return 1
  fi
  if [[ $4 == alias-body ]]; then
    [[ $result == *' unknown-token '* ]] && _rzsh_invalid=1
    return 0
  fi
  (( ${+_rzsh_unclosed} )) && [[ $result == *' back-quoted-argument-unclosed '* ]] && _rzsh_unclosed=1
  for a b key style in ${=result}; do
    if (( broken_tick )) && [[ $key == back-quoted-argument-delimiter ]]; then
      key=unknown-token style=fg=red,bold
    fi
    broken_tick=0
    if [[ $key == backtick-inner ]]; then
      () {
        local _rzsh_unclosed=0
        _rzsh_backtick "$input[a+1,b]" $((offset+a)) $((depth+1)) || return 1
        broken_tick=$_rzsh_unclosed
      } || return 1
    elif [[ $key == recurse || $key == arithmetic-inner ]]; then
      _rzsh_paint $((offset+a)) $((depth+1)) "$input[a+1,b]" "$key" || return 1
    else
      (( offset+b > 0 )) || continue
      if (( $#_rzsh_offsets )); then
        _rzsh_region "${_rzsh_offsets[offset+a+1]}" "${_rzsh_offsets[offset+b+1]}" "$key" "$style"
      else
        _rzsh_region $((offset+a < 0 ? 0 : offset+a)) $((offset+b)) "$key" "$style"
      fi
      if [[ ( $key == path || $key == path_prefix ) && -n ${ZSH_HIGHLIGHT_STYLES[${key}_pathseparator]} && ${ZSH_HIGHLIGHT_STYLES[$key]} != ${ZSH_HIGHLIGHT_STYLES[${key}_pathseparator]} ]]; then
        for ((j=a+1;j<=b;++j)); do
          [[ $input[j] == / ]] && _rzsh_region $((offset+j-1)) $((offset+j)) "${key}_pathseparator" none
        done
      fi
    fi
  done
  if (( ! depth && REGION_ACTIVE )); then
    local -i lo=$((MARK<CURSOR?MARK:CURSOR)) hi=$((MARK>CURSOR?MARK:CURSOR))
    local nl=$'\n'
    if (( REGION_ACTIVE == 2 )); then
      lo=${BUFFER[(Ib:lo:)$nl]}
      hi=$(( ${BUFFER[(ib:hi:)$nl]} - 1 ))
    elif [[ $KEYMAP == vicmd ]]; then
      (( ++hi ))
    fi
    region_highlight+=("$lo $hi ${${${(M)zle_highlight:#region:*}[1]#region:}:-standout} memo=rzsh")
  fi
  return 0
}
_rzsh_region() {
  local fallback=${3%-unclosed}
  case $3 in
    alias|builtin|command|function|hashed-command) fallback=arg0 ;;
    path_prefix) fallback=path ;;
  esac
  region_highlight+=("$1 $2 ${ZSH_HIGHLIGHT_STYLES[$3]:-${ZSH_HIGHLIGHT_STYLES[$fallback]:-$4}} memo=rzsh")
}
_rzsh_suggest_clear() {
  unset _rzsh_suggest_prefix
  POSTDISPLAY=''
  region_highlight=("${(@)region_highlight:#* memo=rzsh-suggest}")
}
_rzsh_suggest() {
  [[ ${_rzsh_suggest_on:-false} == true ]] || return 0
  (( $+functions[_zsh_autosuggest_start] )) && return 0
  if [[ -z $BUFFER || -n $PREBUFFER || ${_rzsh_finishing:-0} == 1 || $REGION_ACTIVE -ne 0 || $WIDGET == zle-line-finish ]] ||
     [[ $BUFFER == *$'\n'* || $BUFFER == *$'\0'* ]]; then
    _rzsh_suggest_clear
    return 0
  fi
  # A queued cursor motion can immediately be followed by an accept key.
  # Keep the visible suffix only while it still belongs to this buffer.
  if (( PENDING )); then
    [[ $BUFFER == "${_rzsh_suggest_prefix-}" ]] || _rzsh_suggest_clear
    return 0
  fi
  _rzsh_suggest_clear
  [[ -z $_rzsh_hello ]] || return 0
  [[ -n $_rzsh_socket ]] || _rzsh_connect || return 0
  local suggestion=''
  if ! print -rN -u $_rzsh_socket -- S "${HISTFILE:-$HOME/.zsh_history}" "$BUFFER" ||
     ! IFS= read -rt 0.05 -u $_rzsh_socket suggestion; then
    exec {_rzsh_socket}>&-
    unset _rzsh_socket
    return 0
  fi
  if [[ -n $suggestion ]]; then
    typeset -g _rzsh_suggest_prefix=$BUFFER
    POSTDISPLAY=$suggestion
    region_highlight+=("$#BUFFER $(( $#BUFFER + $#POSTDISPLAY )) ${_rzsh_suggest_style:-fg=8} memo=rzsh-suggest")
  fi
}
# Adapted from zsh-users/zsh-autosuggestions src/widgets.zsh (MIT).
_rzsh_suggest_accept_all() {
  local -i limit=$#BUFFER ret=0
  [[ $KEYMAP == vicmd ]] && (( --limit ))
  if [[ -z $POSTDISPLAY || $CURSOR -ne $limit ]] || (( $+functions[_zsh_autosuggest_start] )); then
    zle "_rzsh_orig_$WIDGET" -- "$@"
    return
  fi
  BUFFER+=$POSTDISPLAY
  _rzsh_suggest_clear
  if zle; then
    zle "_rzsh_orig_$WIDGET" -- "$@"
    ret=$?
  fi
  CURSOR=$#BUFFER
  [[ $KEYMAP == vicmd ]] && (( --CURSOR ))
  return $ret
}
_rzsh_suggest_accept_word() {
  if [[ -z $POSTDISPLAY ]] || (( $+functions[_zsh_autosuggest_start] )); then
    zle "_rzsh_orig_$WIDGET" -- "$@"
    return
  fi
  # Let the bound ZLE widget decide word boundaries, including WORDCHARS.
  local original=$BUFFER
  BUFFER+=$POSTDISPLAY
  zle "_rzsh_orig_$WIDGET" -- "$@"
  local -i ret=$? pos=$CURSOR
  [[ $KEYMAP == vicmd ]] && (( ++pos ))
  if (( pos > $#original )); then
    POSTDISPLAY=${BUFFER[pos+1,-1]}
    BUFFER=${BUFFER[1,pos]}
    typeset -g _rzsh_suggest_prefix=$BUFFER
  else
    BUFFER=$original
  fi
  return $ret
}
_rzsh_suggest_record() {
  [[ ${_rzsh_suggest_on:-false} == true && -n ${_rzsh_socket-} && -n ${1-} && $1 != *$'\0'* ]] || return 0
  print -rN -u $_rzsh_socket -- A "$1" 2>/dev/null || true
}
_rzsh_highlight() {
  if [[ ${_rzsh_highlight_on:-true} != false ]] && (( ! $+functions[_zsh_highlight] )); then
    region_highlight=("${(@)region_highlight:#* memo=rzsh}")
    local max=${_rzsh_highlight_max_len:-4096}
    if (( $#BUFFER && (! max || $#PREBUFFER + $#BUFFER <= max) && ! PENDING )) && [[ $PREBUFFER$BUFFER != *$'\0'* ]]; then
      # A key can arrive before the worker. Let the ready widget redraw it.
      [[ -z ${_rzsh_hello-} ]] && _rzsh_paint
    fi
  fi
  _rzsh_suggest
  return 0
}
zmodload zsh/parameter
[[ -o interactive ]] && zmodload zsh/zle
autoload -Uz add-zle-hook-widget
add-zle-hook-widget line-pre-redraw _rzsh_highlight
# add-zle-hook-widget sets WIDGET to the hook's name, not zle-line-finish.
_rzsh_line_finish() {
  local _rzsh_finishing=1
  _rzsh_highlight
}
add-zle-hook-widget line-finish _rzsh_line_finish
if [[ ${_rzsh_suggest_on:-false} == true ]] && (( ! $+functions[_zsh_autosuggest_start] )); then
  zmodload zsh/zleparameter
  () {
    local widget action
    for widget in forward-char end-of-line vi-forward-char vi-end-of-line vi-add-eol \
                  forward-word emacs-forward-word vi-forward-word vi-forward-word-end; do
      case ${widgets[$widget]-} in
        ''|user:_rzsh_suggest_accept_*) continue ;;
      esac
      action=all
      [[ $widget == *forward-word* ]] && action=word
      zle -A "$widget" "_rzsh_orig_$widget" && zle -N "$widget" "_rzsh_suggest_accept_$action"
    done
  }
  autoload -Uz add-zsh-hook
  add-zsh-hook preexec _rzsh_suggest_record
fi
