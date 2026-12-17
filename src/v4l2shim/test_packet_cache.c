// Linux host test. Use memfds in place of ION and exercise the shim's actual cache and cleanup.
// gcc -O2 -ffunction-sections -Wl,--gc-sections test_packet_cache.c -pthread -o /tmp/packet-test
#include "quest1_vdec.c"
#include <assert.h>
#ifdef NDEBUG
#error This test requires assertions
#endif

int q1_sys_poll(struct pollfd *fds, unsigned long n, int timeout_ms)
{
	abort(); // A cache operation must never touch the driver.
}

static void fill(struct q1dec *e, unsigned count, unsigned size)
{
	for (unsigned i = 0; i < count; i++) {
		int fd = memfd_create("packet", MFD_CLOEXEC);
		assert(fd >= 0 && ftruncate(fd, size) == 0);
		uint8_t *p = mmap(NULL, size, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
		assert(p != MAP_FAILED);
		p[0] = i + 1;
		e->b[OUT][i] = (struct ionbuf){fd, p, size};
	}
	out_keep(e);
	free_bufs(e, OUT);
}

int main(void)
{
	const unsigned mb = 1u << 20;
	struct q1dec e = {.in_size = 4 * mb};
	fill(&e, 17, e.in_size);
	// Same-size restart, including the EOS carrier.
	assert(out_take(&e, 17) == 17);
	for (unsigned i = 0; i < 17; i++)
		assert(e.b[OUT][i].map[0] == i + 1);
	out_keep(&e);
	// Keep an unrelated live decoder out of the cache.
	struct q1dec live = {.in_size = e.in_size};
	assert(out_take(&live, 17) == 17);
	fill(&e, 17, e.in_size);
	fill(&e, 3, mb);
	int stale = out_cache[0].fd, excess = out_cache[19].fd;
	uint8_t *map = out_cache[0].map;
	e.in_size = mb;
	assert(out_take(&e, 2) == 2);
	assert(e.b[OUT][0].map[0] == 1 && e.b[OUT][1].map[0] == 2);
	assert(fcntl(stale, F_GETFD) == -1 && errno == EBADF);
	assert(fcntl(excess, F_GETFD) == -1 && errno == EBADF);
	unsigned char vec;
	assert(mincore(map, PAGE, &vec) == -1 && errno == ENOMEM);
	for (unsigned i = 0; i <= MAXBUF; i++)
		assert(!out_cache[i].size);
	assert(live.b[OUT][16].map[0] == 17);
	out_keep(&e);
	assert(out_take(&e, MAXBUF + 1) == 2);
	free_bufs(&e, OUT);
	free_bufs(&live, OUT);
	assert(out_take(&e, 17) == 0);
	puts("packet cache passed");
}
