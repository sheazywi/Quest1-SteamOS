#pragma once
#include <poll.h>
#include <sys/inotify.h>
#include <unistd.h>
#include <string>

class OverlayWait {
	int fd = -1;
	std::string path;

public:
	explicit OverlayWait(const std::string &file) : path(file) {}
	OverlayWait(const OverlayWait &) = delete;
	OverlayWait &operator=(const OverlayWait &) = delete;
	~OverlayWait() { if (fd >= 0) close(fd); }

	template<class Active> void until(Active active)
	{
		if (active())
			return;
		const auto slash = path.rfind('/');
		const auto dir = slash == std::string::npos ? "." : slash == 0 ? "/" : path.substr(0, slash);
		const auto name = path.substr(slash + 1);
		while (!active()) {
			fd = inotify_init1(IN_CLOEXEC | IN_NONBLOCK);
			if (fd < 0 || inotify_add_watch(fd, dir.c_str(), IN_CLOSE_WRITE | IN_MOVED_TO | IN_MOVED_FROM |
			                      IN_DELETE | IN_DELETE_SELF | IN_MOVE_SELF | IN_CREATE) < 0) {
				if (fd >= 0) close(fd);
				fd = -1;
				usleep(250000);
				continue;
			}
			bool changed = active();
			while (!changed) {
				pollfd watch = {fd, POLLIN, 0};
				if (poll(&watch, 1, 30000) <= 0)
					break;
				alignas(inotify_event) char data[4096];
				ssize_t n = read(fd, data, sizeof(data));
				if (n <= 0)
					break;
				for (ssize_t at = 0; at < n;) {
					auto *event = reinterpret_cast<inotify_event *>(data + at);
					if (!event->len || name == event->name)
						changed = true;
					at += sizeof(*event) + event->len;
				}
			}
			close(fd);
			fd = -1;
		}
	}
};
