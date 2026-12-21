#!/bin/sh
# Soak for issue #12: N Steam restarts in a row, with an optional step between them that exercises the trigger, and a
# check after each one that vrcompositor is the same process and left no new core. Run on the headset as root, with
# SteamVR running (quest1-frame start). Not a unit test: it needs the real compositor.
#
#   sh vrcomp-soak.sh [N] [GAP_S]            N restarts (default 20), GAP_S seconds between them (default 30)
#   STEP='<command>' sh vrcomp-soak.sh 20    run <command> after each restart, once Steam is up: put there whatever
#                                            makes the dashboard draw an overlay that its client then destroys (for
#                                            example one cycle of tools/headset-dev/ovloop.cpp built on the headset).
#                                            Without it the run does not exercise the trigger (2026-12-17's 20 restarts
#                                            did not: nobody opened the dashboard).
#
# Restarts go through the shared lock (AGENTS.md section 5). Hard limit: N * (GAP_S + 120) seconds, then it stops.
# Prints one line per restart and a verdict. Exit 0: same vrcompositor throughout, no new core.
N=${1:-20}
GAP=${2:-30}
CORES=/var/lib/q1-cores
LIMIT=$((N * (GAP + 120)))
START=$(date +%s)

vrc_pid() { pidof vrcompositor 2>/dev/null | awk '{print $1}'; }
cores() { ls "$CORES" 2>/dev/null | wc -l; }
newest_core() { ls -t "$CORES" 2>/dev/null | head -1; }

PID0=$(vrc_pid)
[ -n "$PID0" ] || { echo "vrcomp-soak: no vrcompositor running; start SteamVR first" >&2; exit 2; }
CORES0=$(cores)
LAST0=$(newest_core)
echo "vrcomp-soak: start, vrcompositor pid $PID0, $CORES0 cores, $N restarts, ${GAP}s apart"

fail=0
i=1
while [ "$i" -le "$N" ]; do
	if [ $(( $(date +%s) - START )) -gt "$LIMIT" ]; then
		echo "vrcomp-soak: time limit ${LIMIT}s reached after $((i - 1)) restarts" >&2
		fail=1
		break
	fi
	timeout 180 sh /root/q1restart.sh vrcomp-soak "restart $i/$N" systemctl restart steam
	sleep "$GAP"
	if [ -n "$STEP" ]; then
		timeout 120 sh -c "$STEP" || echo "vrcomp-soak: step failed at restart $i (rc $?)" >&2
		sleep 5
	fi
	pid=$(vrc_pid)
	avail=$(awk '/MemAvailable/ {print int($2 / 1024)}' /proc/meminfo)
	echo "restart $i/$N: vrcompositor pid ${pid:-none}, cores $(cores), MemAvailable ${avail} MB"
	if [ "$pid" != "$PID0" ] || [ "$(newest_core)" != "$LAST0" ]; then
		echo "vrcomp-soak: FAIL at restart $i: vrcompositor $PID0 -> ${pid:-none}, newest core '$(newest_core)' (was '$LAST0')" >&2
		fail=1
		break
	fi
	i=$((i + 1))
done

if [ "$fail" = 0 ]; then
	echo "vrcomp-soak: PASS, $N restarts, same vrcompositor $PID0, no new core"
fi
exit $fail
