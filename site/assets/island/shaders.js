// The programs that run on the graphics card. Light is worked out in straight numbers and turned into screen colours last.
const HEAD = `#version 300 es
precision highp float;
`;
const SWAY = `
uniform float uTime, uWind;
vec3 sway(vec3 p, float much) {
  float gust = sin(uTime * .7 + p.x * .35) * .5 + .8;
  return p + vec3(sin(uTime * 1.9 + p.x * 2.1 + p.y * 1.3), .35 * sin(uTime * 2.7 + p.z * 3.1), cos(uTime * 1.6 + p.z * 2.3)) * much * .055 * gust * uWind;
}`;
const TONE = `
vec3 screen(vec3 c) {
  c *= .92;
  c = (c * (2.35 * c + .1)) / (c * (2.1 * c + .62) + .14);
  return pow(clamp(c, 0., 1.), vec3(1. / 2.2));
}`;

export const SOLID_V = `${HEAD}
layout(location=0) in vec3 aAt; layout(location=1) in vec3 aOut; layout(location=2) in vec3 aColour; layout(location=3) in vec4 aKind;
uniform mat4 uView, uModel, uSun;
out vec3 vHere, vWay; out vec3 vAt, vOut, vColour; out vec4 vKind, vShade;
${SWAY}
void main() {
  vec4 kind = aKind * 2.;
  vec4 at = uModel * vec4(aAt, 1.);
  at.xyz = sway(at.xyz, max(kind.y, 0.));
  vHere = aAt; vWay = aOut; vAt = at.xyz; vOut = mat3(uModel) * aOut; vColour = aColour * aColour; vKind = kind;
  vShade = uSun * vec4(at.xyz + normalize(vOut) * .035, 1.);
  gl_Position = uView * at;
}`;

export const SOLID_F = `${HEAD}
precision highp sampler2DShadow;
in vec3 vHere, vWay; in vec3 vAt, vOut, vColour; in vec4 vKind, vShade;
uniform sampler2DShadow uShadow;
uniform vec3 uEye, uSunDir, uSunLight, uSky, uEarth, uLeaf;
uniform vec4 uLamps[4];
uniform float uNight, uSnow, uWet, uSeason, uTime, uHot;
out vec4 colour;
${TONE}
float hash(vec2 p) { return fract(sin(dot(p, vec2(41.3, 289.1))) * 43758.5); }
float soft(vec2 p) { vec2 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f); return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + 1.), f.x), f.y); }
float sunlit() {
  vec3 p = vShade.xyz * .5 + .5;
  if (p.x < 0. || p.x > 1. || p.y < 0. || p.y > 1. || p.z > 1.) return 1.;
  float a = hash(gl_FragCoord.xy) * 6.283, s = 0.;
  mat2 turn = mat2(cos(a), sin(a), -sin(a), cos(a));
  for (int i = 0; i < 9; i++) {
    float t = float(i), r = sqrt((t + .5) / 9.) * .0021;
    s += texture(uShadow, vec3(p.xy + turn * vec2(cos(t * 2.4), sin(t * 2.4)) * r, p.z - .0012));
  }
  return s / 9.;
}
void main() {
  vec3 n = normalize(vOut), e = normalize(uEye - vAt), base = vColour;
  bool leaf = vKind.w < -.7, fur = vKind.w > 1.2, hair = fur && vKind.w < 1.75;
  if (hair) {
    float at = vKind.z * 5.5 + length(vHere) * 5., a = soft(vec2(at, length(vHere.yz) * 5.)), b = soft(vec2(at * 3.1 + 7., length(vHere.yz) * 9.));
    float far = smoothstep(.15, .7, fwidth(at)); // seen from afar the strands melt into one colour
    base *= mix(.5 + .75 * a + .35 * b, 1.05, far); base = mix(base, base * .45, smoothstep(.12, .0, abs(a - .42)) * .7 * (1. - far));
  } else if (fur) { // short strokes along y, laid with a dry brush
    vec3 p = vHere; float turn = smoothstep(.35, .75, abs(normalize(vWay).x)), bent = soft(p.xy * 9. + p.z * 7.) * 2.;
    float wide = mix(soft(vec2(p.x * 75. + bent, p.y * 24. + p.z * 9.)), soft(vec2(p.z * 75. + bent, p.y * 24.)), turn);
    float thin = mix(soft(vec2(p.x * 230. + bent * 2., p.y * 46. + p.z * 20.)), soft(vec2(p.z * 230. + bent * 2., p.y * 46.)), turn);
    base *= .79 + .26 * wide + .16 * thin;
  }
  if (leaf && vKind.w > -1.5) base = mix(base, uLeaf * (.35 + 1.5 * dot(base, vec3(.3, .6, .1))), uSeason);
  float grain = soft(vAt.xz * 5.) * .6 + soft(vAt.xz * 17. + vAt.y * 9.) * .4;
  float snow = uSnow * (hair ? .15 : vKind.z) * smoothstep(.30, .72, n.y + (grain - .5) * .5) * smoothstep(-1.2, -.2, vAt.y);
  if (leaf) snow = uSnow * vKind.z * smoothstep(.1, .8, n.y) * .85;
  base = mix(base * (1. - uWet * .3), vec3(.86, .92, 1.), clamp(snow, 0., 1.));
  float straight = dot(n, uSunDir), sun = sunlit();
  float light = leaf || fur || vKind.w < -.3 ? clamp(straight * .6 + .42, 0., 1.) : smoothstep(-.12, 1., straight);
  vec3 all = mix(uEarth, uSky, n.y * .5 + .5) + uSunLight * light * mix(sun, 1., .06);
  if (leaf) all += uSunLight * pow(max(dot(-e, uSunDir), 0.), 3.) * .5 * sun;
  for (int i = 0; i < 4; i++) {
    vec3 d = uLamps[i].xyz - vAt; float l = dot(d, d);
    all += vec3(1., .58, .2) * uLamps[i].w * uNight * (max(dot(n, normalize(d)), 0.) * .8 + .2) / (.12 + l * 1.6);
  }
  vec3 c = base * all;
  float gloss = max(fur ? 0. : max(vKind.w, 0.), uWet * .35 * max(n.y, 0.));
  if (gloss > .02) {
    vec3 h = normalize(uSunDir + e), r = reflect(-e, n);
    float f = pow(1. - max(dot(n, e), 0.), 4.);
    c += uSunLight * sun * pow(max(dot(n, h), 0.), mix(12., 120., gloss)) * gloss * gloss * .8;
    c += uSky * smoothstep(.0, .9, r.y) * (.06 + f * .8) * gloss;
  }
  c += uSky * pow(1. - max(dot(n, e), 0.), 3.) * (fur ? .05 : .13);
  float glow = vKind.x > 1. ? vKind.x - .55 : vKind.x * uNight * 1.35;
  c += vColour * glow * (vKind.x > .9 ? 1.25 : .3);
  c += uHot * vec3(1., .8, .3) * (.35 + .5 * pow(1. - max(dot(n, e), 0.), 2.));
  c = mix(c, uSky * .75, smoothstep(-2.2, -5.4, vAt.y) * .45);
  colour = vec4(screen(c), 1.);
}`;

export const DARK_V = `${HEAD}
layout(location=0) in vec3 aAt; layout(location=3) in vec4 aKind;
uniform mat4 uSun, uModel;
${SWAY}
void main() { vec4 at = uModel * vec4(aAt, 1.); at.xyz = sway(at.xyz, max(aKind.y * 2., 0.)); gl_Position = uSun * at; }`;
export const DARK_F = `${HEAD}
void main() {}`;

export const WATER_V = `${HEAD}
layout(location=0) in vec3 aAt; layout(location=1) in vec2 aWhere;
uniform mat4 uView; out vec3 vAt; out vec2 vWhere;
void main() { vAt = aAt; vWhere = aWhere; gl_Position = uView * vec4(aAt, 1.); }`;
export const WATER_F = `${HEAD}
in vec3 vAt; in vec2 vWhere;
uniform vec3 uEye, uSunDir, uSunLight, uSky; uniform float uTime, uFall, uIce; uniform vec4 uRings[4];
out vec4 colour;
${TONE}
float hash(vec2 p) { return fract(sin(dot(p, vec2(41.3, 289.1))) * 43758.5); }
float soft(vec2 p) { vec2 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f); return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + 1.), f.x), f.y); }
void main() {
  vec3 e = normalize(uEye - vAt), light = uSunLight * .55 + uSky; float a, foam; vec3 c;
  if (uFall > .5) {
    float down = vWhere.y, side = vWhere.x;
    float run = soft(vec2(side * 7., down * 5. - uTime * 2.6)) * .6 + soft(vec2(side * 19. + 7., down * 11. - uTime * 4.2)) * .4;
    foam = smoothstep(.42, .78, run) * smoothstep(-.7, .3, down) + smoothstep(.75, 1., abs(side)) * .5;
    c = mix(vec3(.05, .42, .62), vec3(.92, .98, 1.), clamp(foam, 0., 1.)) * light;
    a = mix(.78, .95, foam) * (1. - smoothstep(.45, 1., down)) * smoothstep(1.02, .82, abs(side) + .18 * soft(vec2(side * 3., down * 9. - uTime * 2.)));
    if (down < -.02) a *= smoothstep(-1., -.75, down);
  } else {
    vec2 p = vAt.xz; float t = uTime * .5;
    float w1 = soft(p * 4. + t), w2 = soft(p * 7. - t * 1.3);
    vec3 n = normalize(vec3((w1 - .5) * .22, 1., (w2 - .5) * .22));
    for (int i = 0; i < 4; i++) {
      float d = length(p - uRings[i].xy), age = uRings[i].z;
      n.xz += normalize(p - uRings[i].xy + .001) * sin((d - age * .55) * 42.) * exp(-abs(d - age * .55) * 9.) * uRings[i].w * .5;
    }
    n = normalize(n);
    float f = .06 + .94 * pow(1. - max(dot(n, e), 0.), 4.), shore = smoothstep(.62, .95, vWhere.x);
    c = mix(vec3(.02, .3, .42), vec3(.16, .72, .74), shore) * light;
    c = mix(c, uSky * 1.5, f * .75);
    c += uSunLight * pow(max(dot(reflect(-uSunDir, n), e), 0.), 160.) * 1.6;
    float line = smoothstep(.47, .5, soft(p * 9. + t * .6) * smoothstep(.0, .5, .5 - abs(w1 - .5)));
    c += line * .1 * light;
    c = mix(c, vec3(.75, .9, 1.) * light * (.75 + .25 * w2), uIce * .8);
    a = mix(.9, .6, shore);
  }
  colour = vec4(screen(c) * a, a);
}`;

// Everything small that flies: kind 0 glow, 1 snow, 2 leaf or petal, 3 rain, 4 star, 5 puff
export const DOT_V = `${HEAD}
layout(location=0) in vec3 aAt; layout(location=1) in vec4 aColour; layout(location=2) in vec3 aHow;
uniform mat4 uView; uniform float uHigh;
out vec4 vColour; out vec2 vHow;
void main() {
  gl_Position = uView * vec4(aAt, 1.);
  gl_PointSize = clamp(aHow.x * uHigh / gl_Position.w, 1., 420.);
  vColour = aColour; vHow = aHow.yz;
}`;
export const DOT_F = `${HEAD}
in vec4 vColour; in vec2 vHow; out vec4 colour;
void main() {
  vec2 p = gl_PointCoord * 2. - 1.; float r = length(p), a = 0., add = 0.; int kind = int(vHow.x + .5);
  if (kind == 0) { a = pow(max(1. - r, 0.), 2.4); add = 1.; }
  else if (kind == 1) { a = smoothstep(1., .35, r); }
  else if (kind == 2) { float c = cos(vHow.y), s = sin(vHow.y); p = mat2(c, s, -s, c) * p; p.y /= .25 + .3 * abs(cos(vHow.y * 1.7)); a = smoothstep(1., .85, length(p) + .35 * abs(p.x) * sign(p.x)); }
  else if (kind == 3) { p.x -= p.y * -.1; a = smoothstep(.07, .0, abs(p.x)) * smoothstep(1., .2, abs(p.y)); }
  else if (kind == 4) { float c = cos(vHow.y), s = sin(vHow.y); p = mat2(c, s, -s, c) * p; a = smoothstep(.13, .0, abs(p.x * p.y)) * smoothstep(1., .1, r) + pow(max(1. - r, 0.), 6.); add = .75; }
  else { a = pow(smoothstep(1., .0, r), 1.5); }
  a *= vColour.a; if (a < .004) discard;
  colour = vec4(vColour.rgb * a, a * (1. - add));
}`;
