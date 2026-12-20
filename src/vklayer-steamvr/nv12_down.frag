#version 450
// quest1_modifier_record.c (2026-12-03): a Steam Link VR inset, made smaller to the size it is shown at, into a tile
// of the copy below the atlas, for distort_layered_identity.frag to read with one tap (qcp_inset_in_distortion). The
// inset comes out ~1.8 times smaller than it was rendered: four bilinear taps spread over its footprint (offset in
// push constants) stand in for a mip chain, read straight from the NV12 frame through the conversion.
layout(set = 0, binding = 0) uniform sampler2D nv12;
layout(push_constant) uniform Down
{
	vec4 src; // the inset's view in the frame: u0 v0 u1 v1
	vec2 off; // the taps' offset from the centre, in the frame's uv
} down;
layout(location = 0) in vec2 uv; // 0..1 over the tile
layout(location = 0) out vec4 color;
layout(constant_id = 0) const bool manual = false;

// Two bilinear taps at +/- half a texel share their middle texel.
// For fractional position f within a texel their combined weights are
// ((1-f)/2, 1/2, f/2). Reuse that overlap in both axes: nine reads, not 16.
// Clamp to this eye's rectangle so a colour sample never crosses views.
vec3 row(vec3 x, float y, float f)
{
	vec3 left = texture(nv12, vec2(x.x, y)).rgb;
	vec3 mid = texture(nv12, vec2(x.y, y)).rgb;
	vec3 right = texture(nv12, vec2(x.z, y)).rgb;
	return mid + mix(left, right, f);
}

vec3 filtered(vec2 at, vec2 size)
{
	vec2 delta = 1.0 / size;
	vec2 f = fract(at * size);
	vec2 mid = at + (0.5 - f) * delta;
	vec2 lo = max(mid - delta, down.src.xy + 0.5 * delta);
	vec2 hi = min(mid + delta, down.src.zw - 0.5 * delta);
	vec3 x = vec3(lo.x, mid.x, hi.x);
	return 0.25 * (row(x, mid.y, f.x) + mix(row(x, lo.y, f.x), row(x, hi.y, f.x), f.y));
}

void main()
{
	vec2 at = mix(down.src.xy, down.src.zw, uv), d = down.off;
	// Only the full four-view atlas uses this footprint. Other scales keep
	// their original tap spacing, including copies wider than two texels.
	if (manual && all(equal(d, vec2(0.5/1024.0, 0.5/4096.0)))) {
		color = vec4(filtered(at, vec2(1024.0, 4096.0)), 1.0);
		return;
	}
	vec3 t = texture(nv12, at + vec2(-d.x, -d.y)).rgb + texture(nv12, at + vec2(d.x, -d.y)).rgb +
	         texture(nv12, at + vec2(-d.x, d.y)).rgb + texture(nv12, at + vec2(d.x, d.y)).rgb;
	color = vec4(t * 0.25, 1.0);
}
