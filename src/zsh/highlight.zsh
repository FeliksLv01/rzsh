# Use the shell's tokenizer and command tables, as in upstream main.
_rzsh_connect() {
  local hello sock REPLY
  zmodload zsh/net/socket || return 1
  exec {hello}< <(exec "$_rzsh_bin" highlight)
  {
    IFS= read -rt 1 -u $hello sock || return 1
    zsocket "$sock" || return 1
    typeset -g _rzsh_socket=$REPLY
  } always {
    exec {hello}<&-
  }
}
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
  [[ -o multios && ! ( $depth -gt 0 && $input == '<'* ) ]] && flags+=multi
  [[ -o ignorebraces || -o ignoreclosebraces ]] && flags+=literal
  local equals_opt=$options[equals] idx=0 dir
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
    (( ++idx ))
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
    elif [[ -n $name && ( -e $name || -L $name ) ]]; then
      file=path
      if [[ $kind == unknown-token && -x $name ]]; then
        if [[ -d $name && $auto == on ]]; then kind=autodirectory
        elif [[ ! -d $name && $name == */* ]]; then kind=command
        fi
      fi
    fi
    if [[ -n $name && $idx == $#tokens && $input == *"$word" && $WIDGET != zle-line-finish && ( $name == */* || $depth -gt 0 ) ]]; then
      local -a matches
      matches=("$name"*(NY1))
      (( $#matches )) && [[ $file == - ]] && file=path_prefix
      if [[ $kind == unknown-token ]]; then
        matches=("$name"*(N-*,N-/))
        (( $#matches )) && kind=path_prefix
      fi
    fi
    kind=${kind//$'\0'/}
    facts+=("$word" "$kind" "$file")
  done
  [[ -n $_rzsh_socket ]] || _rzsh_connect || return 1
  if ! print -rN -u $_rzsh_socket -- $#tokens "$input" "$comments" "$flags" "${facts[@]}" ||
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
_rzsh_highlight() {
  (( $+functions[_zsh_highlight] )) && return 0
  region_highlight=("${(@)region_highlight:#* memo=rzsh}")
  if (( $#BUFFER && $#PREBUFFER + $#BUFFER <= 4096 && ! PENDING )) && [[ $PREBUFFER$BUFFER != *$'\0'* ]]; then
    _rzsh_paint
  fi
  return 0
}
zmodload zsh/parameter
autoload -Uz add-zle-hook-widget
add-zle-hook-widget line-pre-redraw _rzsh_highlight
add-zle-hook-widget line-finish _rzsh_highlight
