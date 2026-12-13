// Thin PipeWire SPA + X11/XShm/XDamage/XFixes bridge for q1screencast (Rust).
// D-Bus portal, session policy, cursor alpha blending, and NEON BGRx->NV12 live in src/lib.rs.
#define _GNU_SOURCE
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <X11/extensions/XShm.h>
#include <X11/extensions/Xdamage.h>
#include <X11/extensions/Xfixes.h>
#include <errno.h>
#include <fcntl.h>
#include <pipewire/pipewire.h>
#include <spa/param/video/format-utils.h>
#include <spa/param/video/type-info.h>
#include <spa/utils/result.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ipc.h>
#include <sys/mman.h>
#include <sys/shm.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

#define SPECT_TRIGGER "/tmp/quest1-spectator"
#define SPECT_FILE "/dev/shm/quest1-spectator"
#define SPECT_MAGIC 0x32535051u
#define SPECT_HEADER 4096
#define MAX_FPS 60
#define IDLE_FRAME_S 1.0
#define SPECT_STALE_S 0.5

extern int q1sc_run(void);
extern void q1sc_bgrx_to_nv12(const uint8_t *src, int sstride, uint8_t *y, uint8_t *uv, int ystride, int w, int h);
extern void q1sc_blend_cursor(uint8_t *img, int stride, int img_w, int img_h, const unsigned long *pixels, int cw,
                              int ch, int x0, int y0);

struct spect_header {
	uint32_t magic, width, height, stride, frame_bytes;
	uint32_t index, seq;
};

struct capture {
	uint32_t cursor_mode;
	struct pw_thread_loop *loop;
	struct pw_context *ctx;
	struct pw_core *core;
	struct pw_stream *stream;
	struct spa_hook stream_listener;
	struct spa_source *timer, *xio;
	uint32_t node_id;
	bool failed;
	uint32_t format;
	bool streaming;

	Display *dpy;
	Window root;
	int width, height;
	XImage *img;
	XShmSegmentInfo shm;
	uint8_t *sp_map;
	size_t sp_size;
	ino_t sp_ino, sp_bad_ino;
	uint32_t sp_seq, sp_seen;
	double sp_changed;
	bool sp_live;
	int damage_event;
	Damage damage;
	bool dirty;
	int ptr_x, ptr_y;
	double last_frame;
	uint64_t seq;
	double stat_t0, stat_ms, stat_get_ms;
	unsigned stat_frames;
};

static double now_s(void)
{
	struct timespec ts;
	clock_gettime(CLOCK_MONOTONIC, &ts);
	return ts.tv_sec + ts.tv_nsec * 1e-9;
}

static void draw_cursor(struct capture *s)
{
	if (s->cursor_mode == 1 || access(SPECT_TRIGGER, F_OK) == 0)
		return;
	XFixesCursorImage *c = XFixesGetCursorImage(s->dpy);
	if (!c)
		return;
	q1sc_blend_cursor((uint8_t *)s->img->data, s->img->bytes_per_line, s->width, s->height, c->pixels, c->width,
	                  c->height, c->x - c->xhot, c->y - c->yhot);
	XFree(c);
}

static void spect_unmap(struct capture *s)
{
	if (s->sp_map)
		munmap(s->sp_map, s->sp_size);
	s->sp_map = NULL;
	s->sp_ino = 0;
}

static const struct spect_header *spect_frames(struct capture *s)
{
	struct stat st;
	if (access(SPECT_TRIGGER, F_OK) != 0 || stat(SPECT_FILE, &st) != 0) {
		spect_unmap(s);
		return NULL;
	}
	if (!s->sp_map || st.st_ino != s->sp_ino) {
		spect_unmap(s);
		if (st.st_ino == s->sp_bad_ino)
			return NULL;
		int fd = open(SPECT_FILE, O_RDONLY | O_CLOEXEC);
		if (fd < 0)
			return NULL;
		void *m = st.st_size >= SPECT_HEADER ? mmap(NULL, st.st_size, PROT_READ, MAP_SHARED, fd, 0) : MAP_FAILED;
		close(fd);
		if (m == MAP_FAILED)
			return NULL;
		const struct spect_header *h = m;
		if (h->magic != SPECT_MAGIC || h->width != (uint32_t)s->width || h->height != (uint32_t)s->height ||
		    h->stride != h->width || h->frame_bytes < h->width * h->height * 3 / 2 ||
		    SPECT_HEADER + 2 * (uint64_t)h->frame_bytes > (uint64_t)st.st_size) {
			fprintf(stderr, "q1screencast: %s holds no %dx%d NV12 frames: the X screen is streamed\n", SPECT_FILE,
			        s->width, s->height);
			s->sp_bad_ino = st.st_ino;
			munmap(m, st.st_size);
			return NULL;
		}
		s->sp_map = m;
		s->sp_size = st.st_size;
		s->sp_ino = st.st_ino;
		s->sp_seq = 0;
		fprintf(stderr, "q1screencast: frames from %s\n", SPECT_FILE);
	}
	return (const struct spect_header *)s->sp_map;
}

static void frame_done(struct capture *s, struct spa_buffer *buf, struct pw_buffer *b, double t0, double t_get)
{
	struct spa_meta_header *h = spa_buffer_find_meta_data(buf, SPA_META_Header, sizeof(*h));
	if (h) {
		struct timespec ts;
		clock_gettime(CLOCK_MONOTONIC, &ts);
		h->pts = SPA_TIMESPEC_TO_NSEC(&ts);
		h->flags = 0;
		h->seq = s->seq++;
		h->dts_offset = 0;
	}
	pw_stream_queue_buffer(s->stream, b);
	double t1 = now_s();
	s->stat_get_ms += (t_get - t0) * 1000;
	s->stat_ms += (t1 - t0) * 1000;
	s->stat_frames++;
	if (!s->stat_t0)
		s->stat_t0 = t0;
	if (t1 - s->stat_t0 >= 10) {
		fprintf(stderr, "q1screencast: %.1f frames/s, %.2f ms each (%.2f reading the source)\n",
		        s->stat_frames / (t1 - s->stat_t0), s->stat_ms / s->stat_frames, s->stat_get_ms / s->stat_frames);
		s->stat_t0 = t1;
		s->stat_ms = 0;
		s->stat_get_ms = 0;
		s->stat_frames = 0;
	}
}

static void on_process(void *data)
{
	struct capture *s = data;
	struct pw_buffer *b = pw_stream_dequeue_buffer(s->stream);
	if (!b)
		return;
	struct spa_buffer *buf = b->buffer;
	struct spa_data *d = &buf->datas[0];
	double t0 = now_s();
	const uint8_t *src = NULL;
	int sstride = 0;
	const struct spect_header *sp =
	    d->data && s->sp_live && s->format == SPA_VIDEO_FORMAT_NV12 ? spect_frames(s) : NULL;
	uint32_t seq = sp ? __atomic_load_n(&sp->seq, __ATOMIC_ACQUIRE) : 0;
	if (seq) {
		s->sp_seq = seq;
		const uint8_t *f =
		    s->sp_map + SPECT_HEADER + (size_t)__atomic_load_n(&sp->index, __ATOMIC_RELAXED) * sp->frame_bytes;
		uint32_t size = (uint32_t)s->width * (uint32_t)s->height * 3 / 2;
		memcpy(d->data, f, size);
		d->chunk->offset = 0;
		d->chunk->stride = s->width;
		d->chunk->size = size;
		frame_done(s, buf, b, t0, now_s());
		return;
	} else if (d->data && XShmGetImage(s->dpy, s->root, s->img, 0, 0, AllPlanes)) {
		draw_cursor(s);
		src = (const uint8_t *)s->img->data;
		sstride = s->img->bytes_per_line;
	} else {
		d->chunk->size = 0;
		pw_stream_queue_buffer(s->stream, b);
		return;
	}
	double t_get = now_s();
	uint32_t stride, size;
	if (s->format == SPA_VIDEO_FORMAT_NV12) {
		stride = (uint32_t)s->width;
		size = stride * (uint32_t)s->height * 3 / 2;
		q1sc_bgrx_to_nv12(src, sstride, d->data, (uint8_t *)d->data + (size_t)stride * s->height, (int)stride,
		                  s->width, s->height);
	} else {
		stride = (uint32_t)s->width * 4;
		size = stride * (uint32_t)s->height;
		for (int j = 0; j < s->height; j++)
			memcpy((uint8_t *)d->data + (size_t)j * stride, src + (size_t)j * sstride, stride);
	}
	d->chunk->offset = 0;
	d->chunk->stride = (int32_t)stride;
	d->chunk->size = size;
	frame_done(s, buf, b, t0, t_get);
}

static void x_events(struct capture *s)
{
	while (XPending(s->dpy)) {
		XEvent ev;
		XNextEvent(s->dpy, &ev);
		if (ev.type == s->damage_event + XDamageNotify) {
			XDamageSubtract(s->dpy, s->damage, None, None);
			s->dirty = true;
		}
	}
}

static void on_x(void *data, int fd, uint32_t mask)
{
	(void)fd;
	(void)mask;
	x_events(data);
}

static void on_timer(void *data, uint64_t expirations)
{
	(void)expirations;
	struct capture *s = data;
	if (!s->streaming)
		return;
	x_events(s);
	double t = now_s();
	const struct spect_header *sp = spect_frames(s);
	uint32_t seq = sp ? __atomic_load_n(&sp->seq, __ATOMIC_ACQUIRE) : 0;
	if (seq != s->sp_seen) {
		s->sp_seen = seq;
		s->sp_changed = t;
	}
	s->sp_live = seq && t - s->sp_changed < SPECT_STALE_S;
	if (s->sp_live) {
		s->dirty = seq != s->sp_seq;
	} else {
		Window rr, cr;
		int rx, ry, wx, wy;
		unsigned mask;
		if (s->cursor_mode != 1 && XQueryPointer(s->dpy, s->root, &rr, &cr, &rx, &ry, &wx, &wy, &mask) &&
		    (rx != s->ptr_x || ry != s->ptr_y)) {
			s->ptr_x = rx;
			s->ptr_y = ry;
			s->dirty = true;
		}
		x_events(s);
	}
	if (!s->dirty && t - s->last_frame < IDLE_FRAME_S)
		return;
	s->dirty = false;
	s->last_frame = t;
	pw_stream_trigger_process(s->stream);
}

static void on_state_changed(void *data, enum pw_stream_state old, enum pw_stream_state state, const char *error)
{
	(void)old;
	struct capture *s = data;
	fprintf(stderr, "q1screencast: stream %s%s%s\n", pw_stream_state_as_string(state), error ? ": " : "",
	        error ? error : "");
	if (state == PW_STREAM_STATE_ERROR)
		s->failed = true;
	if (s->node_id == SPA_ID_INVALID && state >= PW_STREAM_STATE_PAUSED)
		s->node_id = pw_stream_get_node_id(s->stream);
	bool on = state == PW_STREAM_STATE_STREAMING;
	if (on != s->streaming) {
		s->streaming = on;
		s->dirty = true;
		struct timespec period = {0, on ? 1000000000L / MAX_FPS : 0};
		pw_loop_update_timer(pw_thread_loop_get_loop(s->loop), s->timer, &period, on ? &period : NULL, false);
	}
	pw_thread_loop_signal(s->loop, false);
}

static void on_param_changed(void *data, uint32_t id, const struct spa_pod *param)
{
	struct capture *s = data;
	if (!param || id != SPA_PARAM_Format)
		return;
	struct spa_video_info_raw info;
	if (spa_format_video_raw_parse(param, &info) < 0)
		return;
	s->format = info.format;
	uint32_t stride = s->format == SPA_VIDEO_FORMAT_NV12 ? (uint32_t)s->width : (uint32_t)s->width * 4;
	uint32_t size = s->format == SPA_VIDEO_FORMAT_NV12 ? stride * s->height * 3 / 2 : stride * s->height;
	fprintf(stderr, "q1screencast: format %s %dx%d\n", s->format == SPA_VIDEO_FORMAT_NV12 ? "NV12" : "BGRx",
	        s->width, s->height);
	uint8_t pbuf[1024];
	struct spa_pod_builder b = SPA_POD_BUILDER_INIT(pbuf, sizeof(pbuf));
	const struct spa_pod *params[2];
	params[0] = spa_pod_builder_add_object(
	    &b, SPA_TYPE_OBJECT_ParamBuffers, SPA_PARAM_Buffers, SPA_PARAM_BUFFERS_buffers,
	    SPA_POD_CHOICE_RANGE_Int(4, 2, 8), SPA_PARAM_BUFFERS_blocks, SPA_POD_Int(1), SPA_PARAM_BUFFERS_size,
	    SPA_POD_Int(size), SPA_PARAM_BUFFERS_stride, SPA_POD_Int(stride), SPA_PARAM_BUFFERS_dataType,
	    SPA_POD_CHOICE_FLAGS_Int(1 << SPA_DATA_MemFd));
	params[1] = spa_pod_builder_add_object(&b, SPA_TYPE_OBJECT_ParamMeta, SPA_PARAM_Meta, SPA_PARAM_META_type,
	                                       SPA_POD_Id(SPA_META_Header), SPA_PARAM_META_size,
	                                       SPA_POD_Int(sizeof(struct spa_meta_header)));
	pw_stream_update_params(s->stream, params, 2);
}

static const struct pw_stream_events stream_events = {
    PW_VERSION_STREAM_EVENTS,
    .state_changed = on_state_changed,
    .param_changed = on_param_changed,
    .process = on_process,
};

static const struct spa_pod *format_pod(struct spa_pod_builder *b, uint32_t fmt, int w, int h)
{
	struct spa_pod_frame f;
	spa_pod_builder_push_object(b, &f, SPA_TYPE_OBJECT_Format, SPA_PARAM_EnumFormat);
	spa_pod_builder_add(
	    b, SPA_FORMAT_mediaType, SPA_POD_Id(SPA_MEDIA_TYPE_video), SPA_FORMAT_mediaSubtype,
	    SPA_POD_Id(SPA_MEDIA_SUBTYPE_raw), SPA_FORMAT_VIDEO_format, SPA_POD_Id(fmt), SPA_FORMAT_VIDEO_size,
	    SPA_POD_Rectangle(&SPA_RECTANGLE(w, h)), SPA_FORMAT_VIDEO_framerate, SPA_POD_Fraction(&SPA_FRACTION(0, 1)),
	    SPA_FORMAT_VIDEO_maxFramerate,
	    SPA_POD_CHOICE_RANGE_Fraction(&SPA_FRACTION(MAX_FPS, 1), &SPA_FRACTION(1, 1), &SPA_FRACTION(MAX_FPS, 1)), 0);
	if (fmt == SPA_VIDEO_FORMAT_NV12)
		spa_pod_builder_add(b, SPA_FORMAT_VIDEO_colorRange, SPA_POD_Id(SPA_VIDEO_COLOR_RANGE_0_255),
		                    SPA_FORMAT_VIDEO_colorMatrix, SPA_POD_Id(SPA_VIDEO_COLOR_MATRIX_BT709), 0);
	return spa_pod_builder_pop(b, &f);
}

static void x_close(struct capture *s)
{
	spect_unmap(s);
	if (!s->dpy)
		return;
	if (s->img) {
		XShmDetach(s->dpy, &s->shm);
		XDestroyImage(s->img);
		shmdt(s->shm.shmaddr);
	}
	if (s->damage)
		XDamageDestroy(s->dpy, s->damage);
	XCloseDisplay(s->dpy);
	s->dpy = NULL;
	s->img = NULL;
}

static bool x_open(struct capture *s)
{
	s->dpy = XOpenDisplay(NULL);
	if (!s->dpy) {
		fprintf(stderr, "q1screencast: cannot open the X display\n");
		return false;
	}
	int ev, err;
	if (!XShmQueryExtension(s->dpy) || !XDamageQueryExtension(s->dpy, &s->damage_event, &err) ||
	    !XFixesQueryExtension(s->dpy, &ev, &err)) {
		fprintf(stderr, "q1screencast: the X server lacks MIT-SHM, DAMAGE or XFIXES\n");
		x_close(s);
		return false;
	}
	s->root = DefaultRootWindow(s->dpy);
	s->width = DisplayWidth(s->dpy, DefaultScreen(s->dpy)) & ~1;
	s->height = DisplayHeight(s->dpy, DefaultScreen(s->dpy)) & ~1;
	s->img = XShmCreateImage(s->dpy, DefaultVisual(s->dpy, DefaultScreen(s->dpy)),
	                         DefaultDepth(s->dpy, DefaultScreen(s->dpy)), ZPixmap, NULL, &s->shm, s->width,
	                         s->height);
	if (!s->img || s->img->bits_per_pixel != 32) {
		fprintf(stderr, "q1screencast: the X screen is not 32 bits per pixel\n");
		x_close(s);
		return false;
	}
	s->shm.shmid = shmget(IPC_PRIVATE, (size_t)s->img->bytes_per_line * s->height, IPC_CREAT | 0600);
	s->shm.shmaddr = s->img->data = shmat(s->shm.shmid, NULL, 0);
	s->shm.readOnly = False;
	XShmAttach(s->dpy, &s->shm);
	XSync(s->dpy, False);
	shmctl(s->shm.shmid, IPC_RMID, NULL);
	s->damage = XDamageCreate(s->dpy, s->root, XDamageReportNonEmpty);
	XFlush(s->dpy);
	return true;
}

void q1sc_pw_stop(void *handle)
{
	struct capture *s = handle;
	if (!s)
		return;
	if (s->loop) {
		pw_thread_loop_lock(s->loop);
		if (s->stream)
			pw_stream_destroy(s->stream);
		s->stream = NULL;
		pw_thread_loop_unlock(s->loop);
		pw_thread_loop_stop(s->loop);
		if (s->core)
			pw_core_disconnect(s->core);
		if (s->ctx)
			pw_context_destroy(s->ctx);
		pw_thread_loop_destroy(s->loop);
	}
	x_close(s);
	free(s);
}

void *q1sc_pw_start(uint32_t cursor_mode, int *out_w, int *out_h, uint32_t *out_node)
{
	struct capture *s = calloc(1, sizeof(*s));
	if (!s)
		return NULL;
	s->cursor_mode = cursor_mode;
	s->node_id = SPA_ID_INVALID;
	if (!x_open(s)) {
		free(s);
		return NULL;
	}
	s->loop = pw_thread_loop_new("q1screencast", NULL);
	s->ctx = pw_context_new(pw_thread_loop_get_loop(s->loop), NULL, 0);
	pw_thread_loop_lock(s->loop);
	pw_thread_loop_start(s->loop);
	s->core = pw_context_connect(s->ctx, NULL, 0);
	if (!s->core) {
		pw_thread_loop_unlock(s->loop);
		fprintf(stderr, "q1screencast: cannot connect to PipeWire: %s\n", strerror(errno));
		q1sc_pw_stop(s);
		return NULL;
	}
	struct pw_loop *l = pw_thread_loop_get_loop(s->loop);
	s->timer = pw_loop_add_timer(l, on_timer, s);
	s->xio = pw_loop_add_io(l, ConnectionNumber(s->dpy), SPA_IO_IN, false, on_x, s);
	s->stream = pw_stream_new(s->core, "quest1-screen",
	                          pw_properties_new(PW_KEY_MEDIA_CLASS, "Video/Source", PW_KEY_MEDIA_ROLE, "Screen",
	                                            PW_KEY_NODE_DESCRIPTION, "Quest 1 screen", NULL));
	pw_stream_add_listener(s->stream, &s->stream_listener, &stream_events, s);
	uint8_t pbuf[1024];
	struct spa_pod_builder b = SPA_POD_BUILDER_INIT(pbuf, sizeof(pbuf));
	const struct spa_pod *params[2] = {format_pod(&b, SPA_VIDEO_FORMAT_NV12, s->width, s->height),
	                                   format_pod(&b, SPA_VIDEO_FORMAT_BGRx, s->width, s->height)};
	pw_stream_connect(s->stream, PW_DIRECTION_OUTPUT, PW_ID_ANY, PW_STREAM_FLAG_DRIVER | PW_STREAM_FLAG_MAP_BUFFERS,
	                  params, 2);
	double deadline = now_s() + 5;
	while (s->node_id == SPA_ID_INVALID && !s->failed && now_s() < deadline)
		pw_thread_loop_timed_wait(s->loop, 1);
	uint32_t id = s->node_id;
	pw_thread_loop_unlock(s->loop);
	if (id == SPA_ID_INVALID) {
		fprintf(stderr, "q1screencast: the stream got no node\n");
		q1sc_pw_stop(s);
		return NULL;
	}
	fprintf(stderr, "q1screencast: node %u, %dx%d\n", id, s->width, s->height);
	*out_w = s->width;
	*out_h = s->height;
	*out_node = id;
	return s;
}

int main(void)
{
	setvbuf(stderr, NULL, _IOLBF, 0);
	XInitThreads();
	pw_init(NULL, NULL);
	return q1sc_run();
}
