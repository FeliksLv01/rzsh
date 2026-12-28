export PAGER=${PAGER:-less} LESS=${LESS:--R}
autoload -Uz url-quote-magic bracketed-paste-magic
zle -N self-insert url-quote-magic
zle -N bracketed-paste bracketed-paste-magic
mkcd() { command mkdir -p -- "$1" && builtin cd -- "$1" }
export LSCOLORS="Gxfxcxdxbxegedabagacad"
