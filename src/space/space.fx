// The moving wallpapers of space. One text for the graphics card, once for each scene (SCENE says which). It is
// written so that it also runs in a browser (tools/space), where the look is tried out.
//
// Places: x from the middle, y downwards, both in heights of the screen. LEFT and RIGHT of a very wide screen show
// more sky; nothing is stretched.

#define PI 3.14159265

float hash1(float2 p) {
    float3 q = frac(float3(p.x, p.y, p.x) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return frac((q.x + q.y) * q.z);
}
float3 hash3(float2 p) {
    float3 q = frac(float3(p.x, p.y, p.x) * float3(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return frac((q.xxy + q.yzz) * q.zyx);
}
float rough(float2 p) {
    float2 i = floor(p), f = frac(p);
    f = f * f * (3.0 - 2.0 * f);
    return lerp(lerp(hash1(i), hash1(i + float2(1.0, 0.0)), f.x), lerp(hash1(i + float2(0.0, 1.0)), hash1(i + float2(1.0, 1.0)), f.x), f.y);
}
float3 linear3(float3 c) { return pow(max(c, float3(0.0, 0.0, 0.0)), float3(2.2, 2.2, 2.2)); }
float2 turn(float2 p, float a) { float s = sin(a), c = cos(a); return float2(c * p.x - s * p.y, s * p.x + c * p.y); }

// Stars as they are: very many faint ones, few bright, each a point of light as small as the screen allows.
// `cell` is how far they are apart, `pix` one pixel, both in the unit of p. A bright one never touches the edge of its
// cell, so none is cut.
float3 stars(float2 p, float cell, float pix, float t, float seed) {
    // Each layer lies at an angle of its own, and here and there a place stays empty: no rows are ever seen.
    p = turn(p, seed * 0.37);
    float2 id = floor(p / cell), f = frac(p / cell);
    float3 h = hash3(id + seed), k = hash3(id + seed + 71.7);
    float2 at = 0.08 + 0.84 * h.xy;
    float off1 = length((f - at) * cell) / pix;
    float bright = pow(h.z, 12.0);
    if (hash1(id + seed * 1.3 + 7.0) > 0.35 + 0.6 * rough(id * 0.13 + seed)) return float3(0.0, 0.0, 0.0);
    float size = 0.62 + 0.75 * bright;
    float light = exp(-off1 * off1 / (size * size)) * (0.05 + 1.5 * bright) + 0.05 * bright * bright / (1.0 + off1 * off1 * 0.22) * smoothstep(0.08 * cell / pix, 0.0, off1);
    light *= 1.0 + 0.22 * bright * sin(t * (0.7 + 1.9 * k.y) + k.z * 40.0);
    float3 hue = k.x < 0.5 ? lerp(float3(0.66, 0.78, 1.0), float3(1.0, 1.0, 1.0), k.x * 2.0) : lerp(float3(1.0, 1.0, 1.0), float3(1.0, 0.76, 0.52), k.x * 2.0 - 1.0);
    return light * hue;
}
float3 sky(float2 p, float pix, float t) {
    return stars(p, 0.021, pix, t, 3.0) * 0.55 + stars(p + 0.37, 0.047, pix, t, 19.0) * 0.9 + stars(p + 0.11, 0.19, pix, t, 47.0) * 1.3;
}

// Where a map of a whole globe is read, for a point n of the globe (y up). The step to the next pixel is given along,
// or a line would show where the map begins again.
float2 globe(float3 n) { return float2(atan2(n.x, n.z) / (2.0 * PI) + 0.5, acos(clamp(n.y, -1.0, 1.0)) / PI); }
float2 seam(float2 d) { d.x -= round(d.x); return clamp(d, -0.02, 0.02); }

float3 film(float3 c) {
    // As on film: bright light rolls off softly instead of being cut.
    c = max(c, 0.0);
    return (c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14);
}

#if SCENE == 0
// The Moon: its real colours and its real heights (NASA's Lunar Reconnaissance Orbiter). It turns, and the light of
// the Sun wanders over it, so that the shadows of its craters grow and shrink.
float3 scene(float2 p, float pix, float t, float wide) {
    float2 at = float2(min(0.2 * wide, 0.62), 0.03);
    float R = 0.375;
    float2 q = (p - at) / R;
    float3 c = sky(turn(p, t * 0.00035) + float2(t * 0.00012, 0.0), pix, t);
    float d = length(q);
    float edge = pix / R;
    float a = -1.02 + 0.42 * sin(t * 0.0131);
    float3 sun = normalize(float3(sin(a), 0.20, cos(a) - 0.16));
    float z = sqrt(max(1.0 - d * d, 0.0));
    float3 n = float3(q.x, -q.y, z);
    // Its axis stands a little aslant.
    n.xy = turn(n.xy, 0.12);
    float3 s = sun;
    s.xy = turn(s.xy, 0.12);
    float w = 0.22 - t * 0.0060;
    float3 m = n;
    m.xz = turn(n.xz, -w);
    float2 uv = globe(m);
    float2 dx = seam(ddx(uv)), dy = seam(ddy(uv));
    float4 map = TEXG(0, uv, dx, dy);
    // What the heights do to the light: the map holds how steep the ground is, to the east and to the north.
    float3 east = normalize(float3(n.z, 0.0, -n.x) + float3(0.0001, 0.0, 0.0));
    float3 north = cross(n, east);
    float2 steep = (map.yz - 0.5) * 2.0;
    steep = steep * abs(steep) * 1.35;
    float3 b = normalize(n - east * steep.x - north * steep.y);
    float mu0 = dot(b, s), round0 = dot(n, s), mu = max(z, 0.04);
    // The dust of the Moon sends light back in its own way: the disc is nearly as bright at its rim as in its middle.
    float lit = max(mu0, 0.0) / (max(mu0, 0.0) + mu) * 1.25 + 0.35 * max(mu0, 0.0);
    lit *= smoothstep(-0.035, 0.06, round0);
    float ground = pow(map.x, 2.75) * 0.66;
    float3 tint = lerp(float3(1.0, 0.955, 0.90), float3(0.95, 0.975, 1.0), smoothstep(0.08, 0.34, ground));
    float3 body = ground * tint * (lit * 1.2 + 0.0035 * float3(0.6, 0.8, 1.2));
    float inside = smoothstep(1.0 + edge, 1.0 - edge, d);
    c = lerp(c, body, inside);
    // The faint light around it that every eye and every lens sees.
    float side = 0.5 + 0.5 * dot(normalize(q + 0.0001), normalize(float2(s.x, -s.y)));
    c += (1.0 - inside) * float3(0.75, 0.86, 1.0) * 0.028 * side * side * exp(-(d - 1.0) * 5.0);
    return c;
}
#endif

#if SCENE == 1
// The Earth from space: day and night, the lights of the towns, clouds that drift, and the thin blue air at its rim.
float3 scene(float2 p, float pix, float t, float wide) {
    float2 at = float2(min(0.17 * wide, 0.55), 0.16);
    float R = 0.56;
    float2 q = (p - at) / R;
    float d = length(q);
    float edge = pix / R;
    float3 c = sky(turn(p, t * 0.0003), pix, t);
    float3 sun = normalize(float3(-0.86, 0.42, 0.24 + 0.16 * sin(t * 0.011)));
    float z = sqrt(max(1.0 - d * d, 0.0));
    float3 n = float3(q.x, -q.y, z);
    n.xy = turn(n.xy, 0.36);
    float3 s = sun;
    s.xy = turn(s.xy, 0.36);
    float3 eye = float3(0.0, 0.0, 1.0);
    float3 m = n;
    m.yz = turn(m.yz, -0.24);
    float w = 0.86 - t * 0.0058;
    float3 g = m;
    g.xz = turn(m.xz, -w);
    float2 uv = globe(g);
    float2 dx = seam(ddx(uv)), dy = seam(ddy(uv));
    float3 day = linear3(TEXG(0, uv, dx, dy).xyz);
    float3 lamps = TEXG(1, uv, dx, dy).xyz;
    // The clouds go a little quicker than the ground, and their shadow falls away from the Sun.
    float3 k = m;
    k.xz = turn(m.xz, -w - t * 0.0011);
    float2 uk = globe(k);
    float2 kx = seam(ddx(uk)), ky = seam(ddy(uk));
    float cloud = TEXG(2, uk, kx, ky).x;
    float shade = TEXG(2, uk + float2(-0.0022, -0.0012), kx, ky).x;
    float mu0 = dot(n, s);
    float light = smoothstep(-0.09, 0.30, mu0) * max(mu0 + 0.09, 0.0);
    float water = smoothstep(0.015, 0.06, day.z - day.x) * smoothstep(0.16, 0.05, day.x);
    float3 ground = lerp(day * 1.35, day * 0.75 + float3(0.001, 0.006, 0.017), water) * (1.0 - 0.5 * shade);
    // The Sun mirrored in the sea.
    float3 half1 = normalize(s + eye);
    float mirror = pow(max(dot(n, half1), 0.0), 70.0) * water * (1.0 - cloud);
    float3 warm = lerp(float3(1.0, 0.50, 0.24), float3(1.0, 0.98, 0.95), smoothstep(0.0, 0.34, mu0));
    cloud = pow(cloud, 1.25) * 0.94;
    float3 body = lerp(ground, float3(0.80, 0.83, 0.88) * (0.55 + 0.45 * cloud), cloud) * light * warm * 1.05 + mirror * float3(1.0, 0.86, 0.66) * 0.55 * light;
    float night = smoothstep(0.06, -0.16, mu0);
    float3 town = pow(lamps, float3(1.6, 1.7, 1.9)) * float3(1.0, 0.74, 0.44);
    body += town * night * (1.0 - 0.72 * cloud) * 1.5 + night * float3(0.0010, 0.0016, 0.0032) * (0.5 + 2.0 * cloud);
    // The air: more of it the flatter one looks through it, blue by day, a red seam where the Sun goes down.
    float rim = pow(1.0 - z, 2.6);
    float dawn = exp(-mu0 * mu0 * 60.0);
    float airlight = smoothstep(-0.22, 0.35, mu0);
    float3 air = lerp(float3(0.16, 0.42, 1.0), float3(1.0, 0.42, 0.16), dawn * 0.5);
    body = lerp(body, air * 0.85 * airlight, clamp(rim * 0.85 + 0.05, 0.0, 1.0) * airlight);
    float inside = smoothstep(1.0 + edge, 1.0 - edge, d);
    c = lerp(c, body, inside);
    float3 o = normalize(float3(q.x, -q.y, 0.0) + 0.00001);
    o.xy = turn(o.xy, 0.36);
    float outlit = smoothstep(-0.28, 0.5, dot(o, s));
    float high = max(d - 1.0, 0.0);
    c += (1.0 - inside) * outlit * (float3(0.18, 0.46, 1.0) * 0.75 * exp(-high * 62.0) + float3(0.10, 0.28, 0.8) * 0.10 * exp(-high * 13.0));
    return c;
}
#endif

#if SCENE == 2
// Jupiter: the picture of the Cassini probe laid around it, its bands flowing each at its own pace, and Io going by
// with its shadow on the clouds.
float3 bands(float3 n, float w, float t, float2 dx, float2 dy) {
    float3 m = n;
    m.xz = turn(n.xz, -w);
    float2 uv = globe(m);
    // How quick the wind is at this height of the globe, and small whirls between two winds.
    float wind = sin(uv.y * 46.0) * 0.0042 + sin(uv.y * 23.0 + 1.0) * 0.0032;
    float2 wh = float2(rough(uv * float2(46.0, 90.0)) - 0.5, rough(uv * float2(46.0, 90.0) + 31.0) - 0.5) * float2(0.0035, 0.0028);
    // Two pictures of the same flow, one half a beat behind the other: each starts anew while the other is seen.
    float beat = t / 46.0;
    float a = frac(beat), b = frac(beat + 0.5);
    float2 ua = uv + (float2(wind, 0.0) + wh) * (a - 0.5) * 2.2;
    float2 ub = uv + (float2(wind, 0.0) + wh) * (b - 0.5) * 2.2;
    float3 ca = linear3(TEXG(0, ua, dx, dy).xyz), cb = linear3(TEXG(0, ub, dx, dy).xyz);
    return lerp(ca, cb, abs(a - 0.5) * 2.0);
}
float3 scene(float2 p, float pix, float t, float wide) {
    float2 at = float2(min(0.19 * wide, 0.6), 0.05);
    float R = 0.43;
    float2 q = (p - at) / R;
    float edge = pix / R;
    float3 c = sky(turn(p, t * 0.0003) + 1.7, pix, t);
    float3 sun = normalize(float3(-0.62, 0.20, 0.72));
    // Io on its way, from behind on the one side to the front on the other.
    float way = t * 0.021 + 2.3;
    float3 io = float3(2.05 * sin(way), 0.16 * cos(way) - 0.10, 2.05 * cos(way));
    float2 e = float2(q.x, -q.y);
    // Much flatter at its poles than the Earth: it turns once in ten hours.
    float2 f = turn(e, 0.054);
    f.y /= 0.935;
    float d = length(f);
    float z = sqrt(max(1.0 - d * d, 0.0));
    float3 n = float3(f, z);
    float3 m = n;
    m.yz = turn(m.yz, 0.06);
    float w = -0.62 - t * 0.0110;
    float3 g = m;
    g.xz = turn(m.xz, -w);
    float2 uv = globe(g);
    float3 body = bands(m, w, t, seam(ddx(uv)), seam(ddy(uv)));
    float mu0 = dot(n, sun);
    float lit = pow(max(mu0, 0.0), 0.82) * (0.55 + 0.45 * pow(z, 0.6));
    // The shadow of Io, where the way to the Sun leads past it.
    float3 to = io - n;
    float along = dot(to, sun);
    float past = length(to - sun * along);
    float dark = along > 0.0 ? smoothstep(0.046, 0.030, past) : 0.0;
    body = lerp(dot(body, float3(0.3, 0.59, 0.11)) * float3(1.0, 1.0, 1.0), body, 1.18);
    body = max(body, 0.0) * lit * 0.92 * (1.0 - 0.96 * dark);
    float inside = smoothstep(1.0 + edge, 1.0 - edge, d);
    c = lerp(c, body, inside);
    c += (1.0 - inside) * float3(1.0, 0.86, 0.7) * 0.02 * exp(-(d - 1.0) * 7.0) * smoothstep(-0.6, 0.8, dot(normalize(e + 0.0001), sun.xy));
    float2 i = (e - io.xy) / 0.040;
    float di = length(i);
    if (di < 1.2 && (io.z > 0.0 || d > 1.0)) {
        float3 ni = float3(i, sqrt(max(1.0 - di * di, 0.0)));
        float spots = rough(ni.xy * 3.1 + 5.0) * 0.6 + rough(ni.xy * 7.0) * 0.4;
        float3 face = lerp(float3(0.42, 0.30, 0.10), float3(0.86, 0.74, 0.38), spots) * pow(max(dot(ni, sun), 0.0), 0.8) * 1.5;
        c = lerp(c, face, smoothstep(1.0 + edge / 0.04, 1.0 - edge / 0.04, di));
    }
    return c;
}
#endif

#if SCENE == 3
// The Carina Nebula as the Webb telescope saw it. The camera drifts through it: what glows lies deeper than what is
// dark, so the ridge moves before the haze, and stars of our own go by in front.
float3 scene(float2 p, float pix, float t, float wide) {
    float zoom = 1.13 + 0.05 * sin(t * 0.0091);
    float2 way = float2(sin(t * 0.0113), 0.6 * cos(t * 0.0083));
    // The picture always fills the screen, whatever its shape: PICTURE is how much wider it is than high.
    float fill = max(wide / PICTURE, 1.0);
    float2 q = p / (fill * zoom);
    float2 uv = float2(q.x / PICTURE + 0.5, q.y + 0.5) + way * 0.012 / fill;
    // Depth, from the picture made very soft: the ridge below is near, the haze above far.
    float near1 = TEXL(0, uv, 6.5).x * 0.7 + TEXL(0, uv, 6.5).z * -0.5;
    float depth = clamp(smoothstep(0.30, 0.95, uv.y) * 0.8 + near1 * 0.7, 0.0, 1.0);
    uv += way * float2(0.0105, 0.0075) * (depth - 0.4) / fill;
    // The haze itself is never quite still.
    float2 h = float2(rough(uv * float2(PICTURE, 1.0) * 5.0 + t * 0.012), rough(uv * float2(PICTURE, 1.0) * 5.0 + 9.0 - t * 0.010)) - 0.5;
    uv += h * 0.0035 * (1.0 - depth);
    float3 c = linear3(TEXL(0, uv, max(log2(TALL * pix / (fill * zoom)), 0.0)).xyz);
    c *= 1.0 + 0.10 * (rough(uv * 3.0 + t * 0.02) - 0.5);
    float2 s1 = p * 0.94 + way * 0.030, s2 = p * 0.86 + way * 0.060;
    c += stars(s1, 0.13, pix, t, 5.0) * 0.55 + stars(s2, 0.31, pix, t, 23.0) * 0.9;
    return c * 0.92;
}
#endif

#if SCENE == 4
// The Milky Way: the map of the whole sky (NASA), seen as from the ground with a wide lens, turning as the night does.
float3 scene(float2 p, float pix, float t, float wide) {
    // On a very wide screen the sky is bent like a panorama instead of being pulled apart at the sides.
    float a = p.x * 1.25, b = -p.y * 1.25;
    float3 v = normalize(float3(sin(a), b, cos(a)));
    v.xy = turn(v.xy, 0.50);
    v.xz = turn(v.xz, t * 0.0042 + 0.1);
    v.yz = turn(v.yz, 0.10 * sin(t * 0.006));
    float2 uv = globe(v);
    uv.x = 1.0 - uv.x;
    float2 dx = seam(ddx(uv)), dy = seam(ddy(uv));
    float3 c = linear3(TEXG(0, uv, dx, dy).xyz);
    float dust = rough(uv * float2(420.0, 210.0)) * 0.6 + rough(uv * float2(940.0, 470.0)) * 0.4;
    float glow = max(c.x, max(c.y, c.z));
    c *= 0.93 + 0.14 * dust;
    c = pow(max(c, 0.0), float3(1.5, 1.5, 1.5)) * float3(0.80, 0.73, 0.73) + float3(0.0006, 0.0009, 0.0019);
    // The stars lie on the same sky and turn with it. Near the plane there are far more of them.
    float2 s = float2(uv.x * 2.0, uv.y) * 2.5;
    s.x *= 1.0;
    float one = pix * 1.0;
    c += stars(s, 0.0125, one, t, 11.0) * (0.15 + min(glow * 2.0, 0.8)) + stars(s + 0.3, 0.031, one, t, 29.0) * (0.4 + min(glow * 1.5, 0.6)) + stars(s + 0.7, 0.12, one, t, 53.0) * 1.25;
    return c;
}
#endif

float4 shown(float2 at, float2 size, float t) {
    float2 p = (at - size * 0.5) / size.y;
    float3 c = scene(p, 1.0 / size.y, t, size.x / size.y);
    c = pow(clamp(film(c), 0.0, 1.0), float3(0.4545, 0.4545, 0.4545));
    // A grain nobody sees, or dark skies would show steps.
    float3 g = hash3(at + frac(t) * 61.0);
    return float4(c + (g - 0.5) / 255.0, 1.0);
}
