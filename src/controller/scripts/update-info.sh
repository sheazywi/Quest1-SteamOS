# q1-control's update state: whether the install is full, what the updater reports, whether a
# backup exists, a pending boot verification and the updater's job. Read-only.
src=$(findmnt -no SOURCE / 2>/dev/null)
full=0
if [ -n "$src" ] && [ -b "$src" ]; then
	grep -q PARTNAME=userdata "/sys/class/block/${src##*/}/uevent" 2>/dev/null && full=1
fi
printf 'full=%d\n' "$full"
if [ -x /usr/local/sbin/q1-update ]; then
	s=$(/usr/local/sbin/q1-update status 2>/dev/null | head -c 1200 | tr '\n' ' ')
	printf 'status=%s\n' "$s"
	case "$s" in
	*"backup:"*) printf 'backup=1\n' ;;
	*) printf 'backup=0\n' ;;
	esac
else
	printf 'status=\nbackup=0\n'
fi
if [ -e /var/lib/q1-update/pending ]; then printf 'pending=1\n'; else printf 'pending=0\n'; fi
j=$(systemctl show orbit-update.service -p ActiveState --value 2>/dev/null)
printf 'job=%s\n' "${j:-unknown}"
exit 0