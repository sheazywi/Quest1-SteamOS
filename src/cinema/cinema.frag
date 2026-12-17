#version 450

layout(location = 0) in vec3 fragPos;
layout(location = 1) in vec3 fragNormal;
layout(location = 2) in vec3 fragColor;
layout(location = 3) in float fragEmissive;

layout(push_constant) uniform PushConstants {
    mat4 mvp;
    vec4 eyePos;
} pc;

layout(location = 0) out vec4 outColor;

vec3 pointLight(vec3 p, vec3 n, vec3 v, vec3 lpos, vec3 lcol, float radius, float specPow, float specStr) {
    vec3 toL = lpos - p;
    float d = length(toL);
    if (d > radius) return vec3(0.0);
    vec3 l = toL / max(d, 0.001);
    float ndotl = max(dot(n, l), 0.0);
    float att = clamp(1.0 - (d / radius), 0.0, 1.0);
    att = att * att / (1.0 + 0.14 * d * d);
    vec3 h = normalize(l + v);
    float spec = pow(max(dot(n, h), 0.0), specPow) * specStr * ndotl;
    return lcol * (ndotl + spec) * att;
}

void main() {
    if (fragEmissive > 0.01) {
        outColor = vec4(fragColor * (1.0 + fragEmissive), 1.0);
        return;
    }

    vec3 n = normalize(fragNormal);
    vec3 v = normalize(pc.eyePos.xyz - fragPos);

    // Subtle dark cinema ambient with warm floor bounce
    float hemi = 0.5 + 0.5 * n.y;
    vec3 ambient = mix(vec3(0.045, 0.032, 0.038), vec3(0.075, 0.062, 0.085), hemi);

    // Velvet sheen for rich red luxury couches and stage curtains
    float isRedVelvet = step(0.28, fragColor.r) * step(fragColor.g, 0.14) * step(fragColor.b, 0.16);
    float fresnel = pow(1.0 - max(dot(n, v), 0.0), 3.0);
    float specPow = mix(36.0, 10.0, isRedVelvet);
    float specStr = mix(0.24, 0.08, isRedVelvet);

    vec3 lit = ambient;

    // 6 warm golden art-deco wall sconces (3 left, 3 right)
    const vec3 sconceCol = vec3(1.15, 0.72, 0.34);
    lit += pointLight(fragPos, n, v, vec3(-4.55, 2.55, -1.3), sconceCol, 6.2, specPow, specStr);
    lit += pointLight(fragPos, n, v, vec3( 4.55, 2.55, -1.3), sconceCol, 6.2, specPow, specStr);
    lit += pointLight(fragPos, n, v, vec3(-4.55, 2.55,  1.3), sconceCol, 6.2, specPow, specStr);
    lit += pointLight(fragPos, n, v, vec3( 4.55, 2.55,  1.3), sconceCol, 6.2, specPow, specStr);

    // Cinema screen cool ambient bounce into the auditorium
    lit += pointLight(fragPos, n, v, vec3(0.0, 2.3, -4.6), vec3(0.55, 0.68, 0.92), 11.5, specPow, specStr * 0.8);

    // Warm exit sign & hallway lights (front left/right, rear left/right)
    const vec3 exitCol = vec3(0.95, 0.18, 0.14);
    lit += pointLight(fragPos, n, v, vec3(-4.75, 2.55, -3.75), exitCol, 3.6, specPow, specStr);
    lit += pointLight(fragPos, n, v, vec3( 4.75, 2.55, -3.75), exitCol, 3.6, specPow, specStr);
    lit += pointLight(fragPos, n, v, vec3(-4.75, 2.55,  3.25), exitCol, 3.6, specPow, specStr);
    lit += pointLight(fragPos, n, v, vec3( 4.75, 2.55,  3.25), exitCol, 3.6, specPow, specStr);

    // Recessed side hallway warm ceiling lights
    const vec3 hallCol = vec3(0.85, 0.62, 0.36);
    lit += pointLight(fragPos, n, v, vec3(-6.35, 2.35, -3.75), hallCol, 4.5, specPow, specStr);
    lit += pointLight(fragPos, n, v, vec3( 6.35, 2.35, -3.75), hallCol, 4.5, specPow, specStr);
    lit += pointLight(fragPos, n, v, vec3(-6.35, 2.35,  3.25), hallCol, 4.5, specPow, specStr);
    lit += pointLight(fragPos, n, v, vec3( 6.35, 2.35,  3.25), hallCol, 4.5, specPow, specStr);

    vec3 color = fragColor * lit;
    // Soft plush red velvet rim glow
    color += isRedVelvet * fresnel * vec3(0.14, 0.02, 0.025);

    // Gentle distance fog into deep cinema shadow
    float dist = length(pc.eyePos.xyz - fragPos);
    float fog = clamp((dist - 8.0) / 14.0, 0.0, 0.35);
    color = mix(color, vec3(0.015, 0.012, 0.02), fog);

    outColor = vec4(color, 1.0);
}
