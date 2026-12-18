# q1-control's service health: the tracked units' systemd properties, one block per unit.
# Read-only; restarts go through the shared lock (q1restart.sh), never from this script.
for u in quest1-home q1-qam steam monado; do
	printf '=== %s\n' "$u"
	systemctl show "$u.service" -p ActiveState -p NRestarts -p MemoryCurrent -p Restart 2>/dev/null
done
exit 0