# zsh -df benchmarks/highlight.zsh [path/to/zsh-syntax-highlighting.zsh]
zmodload zsh/datetime
typeset -a region_highlight samples
if [[ -n $1 ]]; then
  source "$1" || exit 1
  render=_zsh_highlight
else
  _rzsh_bin=$PWD/target/release/rzsh
  source src/zsh/highlight-start.zsh
  source src/zsh/highlight.zsh
  render=_rzsh_highlight
fi
alias gst='git status'
setopt interactivecomments
line='gst && git log --oneline | grep "中文 $USER" > /tmp/log'
repeat 25; do
  for ((i=1;i<=$#line;++i)); do
    BUFFER=$line[1,i] CURSOR=$i
    start=$EPOCHREALTIME
    $render
    samples+=($(( (EPOCHREALTIME-start)*1000.0 )))
  done
done
(( $#region_highlight )) || exit 1
first=$samples[1]
samples[1]=()
samples=("${(@on)samples}")
printf '%s n=%d first=%.3f median=%.3f p95=%.3f ms\n' "$render" $#samples $first $samples[$#samples/2] $samples[95*$#samples/100]
