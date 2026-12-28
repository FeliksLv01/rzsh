# Ruby and Node.js
if (( $+commands[rbenv] )); then
  eval "$(rbenv init - zsh)"
fi
if (( $+commands[fnm] )); then
  eval "$(fnm env --use-on-cd --shell zsh)"
fi

# Optional reference highlighter for the OMZ baseline.
if (( ! $+functions[_rzsh_highlight] )) && [[ -r $REFERENCE_HIGHLIGHT ]]; then
  source "$REFERENCE_HIGHLIGHT"
fi
