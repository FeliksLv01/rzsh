# zsh -df tests/highlight.zsh target/upstream (trusted 0.8.0 source checkout)
setopt no_unset
typeset -a region_highlight
typeset -r root=${1:A}
_rzsh_bin=$PWD/target/release/rzsh
source src/zsh/highlight-start.zsh
source src/zsh/highlight.zsh
unsetopt no_unset
source "$root/zsh-syntax-highlighting.zsh" || exit 2
_zsh_highlight_add_highlight() { region_highlight+=("$1 $2 $3") }
_rzsh_region() { region_highlight+=("$1 $2 $3") }
_rzsh_connect || exit 2
check_case() {
  local BUFFER CURSOR MARK PENDING PREBUFFER REGION_ACTIVE WIDGET REPLY skip_test fail_test unsorted=0
  local -a expected_region_highlight region_highlight ref
  builtin cd -q -- "$2" || return 2
  source "$1" || return 2
  [[ -z $skip_test && -z $fail_test ]] || return 3
  : ${CURSOR=$#BUFFER} ${PENDING=0} ${WIDGET=z-sy-h-test-harness-test-widget}
  _zsh_highlight
  ref=("${region_highlight[@]}")
  region_highlight=()
  _rzsh_paint || return 2
  [[ "${(j:|:)ref}" == "${(j:|:)region_highlight}" ]] && return 0
  print -r -- "DIFF ${1:t} ${(qqqq)BUFFER}" "${(j:,:)ref} => ${(j:,:)region_highlight}"
  return 1
}
integer passed=0 failed=0 skipped=0 errors=0
for testfile in "$root"/highlighters/main/test-data/*.zsh; do
  scratch=$(mktemp -d) || exit 2
  (check_case "$testfile" "$scratch")
  case $? in
    0) (( ++passed ));;
    1) (( ++failed ));;
    3) (( ++skipped ));;
    *) print "ERROR $testfile"; (( ++errors ));;
  esac
  command rm -rf -- "$scratch"
done
print "exact=$passed different=$failed skipped=$skipped errors=$errors"
(( ! failed && ! errors ))
