#version 450

layout(location = 0) in vec3 inPos;
layout(location = 1) in vec3 inNormal;
layout(location = 2) in vec3 inColor;
layout(location = 3) in float inEmissive;

layout(push_constant) uniform PushConstants {
    mat4 mvp;
    vec4 eyePos; // xyz = eye position in cinema-local space
} pc;

layout(location = 0) out vec3 fragPos;
layout(location = 1) out vec3 fragNormal;
layout(location = 2) out vec3 fragColor;
layout(location = 3) out float fragEmissive;

void main() {
    gl_Position = pc.mvp * vec4(inPos, 1.0);
    fragPos = inPos;
    fragNormal = normalize(inNormal);
    fragColor = inColor;
    fragEmissive = inEmissive;
}
