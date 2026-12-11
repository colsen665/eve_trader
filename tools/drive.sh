#!/usr/bin/env bash
# Drive helper: runs the eve_trader terminal view in tmux, step by step.
set -euo pipefail

usage() {
  cat <<'USAGE'
Usage: tools/drive.sh SUBCOMMAND ARGS...

Every call after `env` takes the run directory RUN as its first argument;
the state of a drive (socket, size, captures, stderr) lives in RUN.
Needs tmux 3.2 or later.

  env SOURCE COPY RUN       Make COPY from SOURCE once (SOURCE is only read),
                            then a fresh RUN with cache/, data/, config/
                            filled from COPY. Prints the paths of RUN.
                            Refuses a RUN that an earlier `env` did not make,
                            a RUN still running, and a COPY it did not make.
  start RUN BIN WxH TEXT SECS [ARGS...]
                            Start BIN with ARGS in tmux (own socket per RUN)
                            at size WxH, stderr to RUN/stderr.txt; wait until
                            the pane shows TEXT. On failure (timeout, program
                            exited) print the last screen, stop, exit 1.
  keys RUN KEY...           tmux send-keys, key names as tmux has them
                            (Enter, Space, Escape, PageDown, '?', ...).
                            Each key is sent by its own send-keys, followed
                            by a pause of 0.3 s (DRIVE_KEY_PAUSE=SECS
                            overrides), so `keys RUN Escape Escape` reaches
                            the program as two keys.
  type RUN TEXT             Send TEXT literally.
  wait RUN TEXT SECS        Wait until the pane shows TEXT; non-zero on timeout
                            or when the program has exited.
  capture RUN NAME          Write RUN/captures/NAME.txt (plain) and
                            NAME.ansi.txt (with escape codes).
  check RUN                 Findings, non-zero on any: a capture row wider than
                            the pane, panic or error lines in RUN/stderr.txt,
                            a missing stderr.txt, a program that exited with a
                            non-zero status.
  stop RUN                  End the program by PID, then the tmux server;
                            records the exit status if the program had exited.
  help                      This text.

The program runs with XDG_CACHE_HOME, XDG_DATA_HOME, XDG_CONFIG_HOME inside
RUN and the proxies at http://127.0.0.1:9, so no request leaves the machine.
Files such as login.json are placed by the caller after `env`.
USAGE
}

die() { echo "drive.sh: $*" >&2; exit 2; }

MARK=.drive-run
SESSION=drive

sock_of() {
  local abs sum
  abs=$(cd "$1" && pwd)
  sum=$(printf '%s' "$abs" | cksum | cut -d' ' -f1)
  echo "drive-$sum"
}

tm() { tmux -L "$(cat "$RUN/socket")" "$@"; }

running() { tm has-session -t "$SESSION" 2>/dev/null; }

# Plain text of the pane.
screen() { tm capture-pane -p -t "$SESSION" 2>/dev/null || true; }

# True when the program in the pane has exited (remain-on-exit keeps the pane).
pane_dead() { [[ $(tm display-message -p -t "$SESSION" '#{pane_dead}' 2>/dev/null) == 1 ]]; }

wait_for() { # TEXT SECS
  local text=$1 secs=$2 end
  end=$((SECONDS + secs))
  while ((SECONDS < end)); do
    if ! running || pane_dead; then
      echo "drive.sh: the program exited; see $RUN/stderr.txt" >&2
      echo "--- last screen ---" >&2
      screen >&2
      return 1
    fi
    if screen | grep -qF -- "$text"; then return 0; fi
    sleep 0.25
  done
  echo "drive.sh: timeout after ${secs}s waiting for: $text" >&2
  echo "--- last screen ---" >&2
  screen >&2
  return 1
}

need_run() {
  [[ $# -ge 1 && -d $1 && -f $1/$MARK ]] || die "not a RUN made by env: ${1:-}"
  RUN=$(cd "$1" && pwd)
}

cmd_env() {
  [[ $# -eq 3 ]] || die "env SOURCE COPY RUN"
  local src=$1 copy=$2 run=$3
  [[ -d $src ]] || die "no such source directory: $src"
  if [[ -f $copy/.in-progress || ! -f $copy/.complete ]]; then
    if [[ -e $copy ]] && [[ ! -f $copy/.in-progress ]] && [[ -n $(ls -A "$copy") ]]; then
      die "COPY is not empty and not made by env: $copy"
    fi
    echo "making the copy (once)..." >&2
    rm -rf "$copy"
    mkdir -p "$copy"
    touch "$copy/.in-progress"
    cp -a --reflink=auto "$src"/. "$copy"/
    touch "$copy/.complete"
    rm -f "$copy/.in-progress"
  fi
  if [[ -e $run ]]; then
    [[ -f $run/$MARK ]] || die "RUN exists and was not made by env: $run"
    if tmux -L "$(sock_of "$run")" has-session -t "$SESSION" 2>/dev/null; then
      die "RUN is still running; stop it first: $run"
    fi
    rm -rf "$run"
  fi
  mkdir -p "$run/cache/eve_trader" "$run/data/eve_trader" "$run/config" "$run/captures"
  touch "$run/$MARK"
  local names=(static_data.json station_names.json interest.json) n
  local skip=(! -name .complete ! -name .in-progress)
  local datafiles=()
  for n in "${names[@]}"; do
    skip+=(! -name "$n")
    [[ ! -e $copy/$n ]] || datafiles+=("$copy/$n")
  done
  if ((${#datafiles[@]} > 0)); then
    cp -a --reflink=auto "${datafiles[@]}" "$run/data/eve_trader/"
  fi
  find "$copy" -mindepth 1 -maxdepth 1 "${skip[@]}" \
    -exec cp -a --reflink=auto -t "$run/cache/eve_trader" {} +
  run=$(cd "$run" && pwd)
  echo "RUN=$run"
  echo "cache=$run/cache"
  echo "data=$run/data"
  echo "config=$run/config"
  echo "captures=$run/captures"
  echo "stderr=$run/stderr.txt"
}

cmd_start() {
  [[ $# -ge 5 ]] || die "start RUN BIN WxH TEXT SECS [ARGS...]"
  need_run "$1"
  local bin=$2 size=$3 text=$4 secs=$5
  shift 5
  [[ -x $bin ]] || die "not executable: $bin"
  [[ $size =~ ^[0-9]+x[0-9]+$ ]] || die "size must be WxH"
  sock_of "$RUN" >"$RUN/socket"
  if running; then die "a session is already running for this RUN; stop it first"; fi
  echo "${size%x*}" >"$RUN/width"
  rm -f "$RUN/exit_status"
  local cmd p=http://127.0.0.1:9
  cmd="exec $(printf '%q ' "$bin" "$@") 2>$(printf '%q' "$RUN/stderr.txt")"
  : >"$RUN/stderr.txt"
  tm new-session -d -s "$SESSION" -x "${size%x*}" -y "${size#*x}" \
    -e "XDG_CACHE_HOME=$RUN/cache" -e "XDG_DATA_HOME=$RUN/data" -e "XDG_CONFIG_HOME=$RUN/config" \
    -e "HTTPS_PROXY=$p" -e "HTTP_PROXY=$p" -e "ALL_PROXY=$p" \
    -e "https_proxy=$p" -e "http_proxy=$p" -e "all_proxy=$p" \
    -e "NO_PROXY=" -e "no_proxy=" \
    "$cmd" \; set-option -t "$SESSION" remain-on-exit on
  tm display-message -p -t "$SESSION" '#{pane_pid}' >"$RUN/pid"
  wait_for "$text" "$secs" || { cmd_stop "$RUN" >&2; return 1; }
}

cmd_keys() {
  [[ $# -ge 2 ]] || die "keys RUN KEY..."
  need_run "$1"
  shift
  local pause=${DRIVE_KEY_PAUSE:-0.3} k
  [[ $pause =~ ^([0-9]+\.?[0-9]*|\.[0-9]+)$ ]] || die "DRIVE_KEY_PAUSE must be a number: $pause"
  for k in "$@"; do
    tm send-keys -t "$SESSION" -- "$k"
    sleep "$pause"
  done
}

cmd_type() {
  [[ $# -eq 2 ]] || die "type RUN TEXT"
  need_run "$1"
  tm send-keys -t "$SESSION" -l -- "$2"
}

cmd_wait() {
  [[ $# -eq 3 ]] || die "wait RUN TEXT SECS"
  need_run "$1"
  wait_for "$2" "$3"
}

cmd_capture() {
  [[ $# -eq 2 ]] || die "capture RUN NAME"
  need_run "$1"
  [[ -n $2 && $2 != */* && $2 != .* ]] || die "NAME must not contain / or start with a dot"
  mkdir -p "$RUN/captures"
  tm capture-pane -p -t "$SESSION" >"$RUN/captures/$2.txt"
  tm capture-pane -p -e -t "$SESSION" >"$RUN/captures/$2.ansi.txt"
  echo "$RUN/captures/$2.txt"
}

# The program's exit status when it has exited, else empty.
exit_status() {
  if [[ -f $RUN/exit_status ]]; then
    cat "$RUN/exit_status"
  elif running && pane_dead; then
    tm display-message -p -t "$SESSION" '#{pane_dead_status}'
  fi
}

cmd_check() {
  [[ $# -eq 1 ]] || die "check RUN"
  need_run "$1"
  local bad=0 width f longest status
  width=$(cat "$RUN/width")
  shopt -s nullglob
  for f in "$RUN"/captures/*.txt; do
    [[ $f == *.ansi.txt ]] && continue
    longest=$(LC_ALL=C.UTF-8 wc -L <"$f")
    if ((longest > width)); then
      echo "FINDING: ${f##*/}: longest row $longest > width $width"
      bad=1
    fi
  done
  if [[ ! -f $RUN/stderr.txt ]]; then
    echo "FINDING: stderr.txt is missing"
    bad=1
  elif grep -n -i -E 'panic|error' "$RUN/stderr.txt" | sed 's/^/FINDING: stderr line /'; then
    bad=1
  fi
  status=$(exit_status)
  if [[ -n $status && $status != 0 ]]; then
    echo "FINDING: the program exited with status $status"
    bad=1
  fi
  if ((bad == 0)); then echo "check: ok"; fi
  return "$bad"
}

cmd_stop() {
  [[ $# -eq 1 ]] || die "stop RUN"
  need_run "$1"
  local pid i
  if [[ -f $RUN/socket ]] && running; then
    if pane_dead; then
      tm display-message -p -t "$SESSION" '#{pane_dead_status}' >"$RUN/exit_status"
    else
      pid=$(tm display-message -p -t "$SESSION" '#{pane_pid}')
      kill "$pid" 2>/dev/null || true
      for ((i = 0; i < 40; i++)); do
        kill -0 "$pid" 2>/dev/null || break
        sleep 0.25
      done
      if kill -0 "$pid" 2>/dev/null; then kill -9 "$pid" 2>/dev/null || true; fi
    fi
    tm kill-server 2>/dev/null || true
  fi
  echo "stopped"
}

sub=${1:-help}
if [[ $# -gt 0 ]]; then shift; fi
case $sub in
  help | -h | --help) usage; exit 0 ;;
  env) cmd_env "$@"; exit ;;
  start | keys | type | wait | capture | check | stop) ;;
  *) echo "drive.sh: unknown subcommand: $sub" >&2; usage >&2; exit 2 ;;
esac
need_run "${1:-}"
"cmd_$sub" "$@"
