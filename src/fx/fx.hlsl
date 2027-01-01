// The living backgrounds that the graphics card draws itself. compile.py makes a .cso of every one of them.
cbuffer C : register(b0) {
    float4 R;   // width, height, seconds, where the picture begins (x)
    float4 A;   // main colour, where the picture begins (y)
    float4 B;   // second colour
    float4 M;   // mouse -1..1, size of a dot of the picture in points
};
Texture2D<float4> Dots : register(t0); // random numbers, every dot holds its own and its three neighbours': one look instead of four
static const float TAU = 6.2831853;
float4 vs(uint i : SV_VertexID) : SV_Position { return float4(i == 1 ? 3 : -1, i == 2 ? -3 : 1, 0, 1); }

float h1(float2 p) { float3 q = frac(p.xyx * float3(.1031, .1030, .0973)); q += dot(q, q.yzx + 33.33); return frac((q.x + q.y) * q.z); }
float2 h2(float2 p) { float3 q = frac(p.xyx * float3(.1031, .1030, .0973)); q += dot(q, q.yzx + 33.33); return frac((q.xx + q.yz) * q.zy); }
float noise(float2 p) {
    float2 i = floor(p), f = p - i; f = f * f * f * (f * (f * 6 - 15) + 10);
    float4 v = Dots.Load(int3(int2(i) & 255, 0)); return lerp(lerp(v.x, v.y, f.x), lerp(v.z, v.w, f.x), f.y);
}
static const float2x2 ROT = { 1.6, 1.2, -1.2, 1.6 };
float fbm(float2 p, int n) { float a = .5, s = 0; [unroll(5)] for (int i = 0; i < 5; i++) { if (i < n) { s += a * noise(p); p = mul(ROT, p) + 7.3; a *= .5; } } return s; }
// middle = 0, the shorter side from -.5 to .5; follows the mouse a little (how near the thing is)
float2 at(float4 pos, float near) { float2 p = pos.xy - float2(R.w, A.w); p = (p - .5 * R.xy) / min(R.x, R.y); p.y = -p.y; return p - M.xy * near; }
float2 unit(float4 pos) { return (pos.xy - float2(R.w, A.w)) / R.xy; }
float4 done(float3 c, float4 pos) {
    c = max(c, 0); c = c / (1 + max(c.r, max(c.g, c.b)) * .35);          // bright places stay coloured
    c += (h1(pos.xy + frac(R.z) * 91.7) - .5) / 255 * 1.6 * (c.r + c.g + c.b > .004);   // no stripes in dark gradients
    c = saturate(c); return float4(c, max(c.r, max(c.g, c.b)) * .75);
}
float3 stars(float2 p, float n, float t) {
    float2 q = p * n, i = floor(q), o = h2(i) * .7 + .15; float r = h1(i + 3.7), d = length(q - i - o);
    float b = smoothstep(.93, 1, r) * (.55 + .45 * sin(t * (1 + r * 3) + r * 90));
    return b * (smoothstep(.10, .0, d) + .12 * smoothstep(.35, 0, d)) * lerp(1, lerp(A.rgb, B.rgb, h1(i + 9)), .35);
}

// ---- gas clouds that fold into each other, stars behind them
float4 nebula(float4 pos : SV_Position) : SV_Target {
    float t = R.z * .045; float2 p = at(pos, .05) * 1.9;
    float2 a = float2(fbm(p + t, 4), fbm(p + float2(5.2, 1.3) - t * .8, 4));
    float2 b = float2(fbm(p + 3.2 * a + float2(1.7, 9.2) + t * .6, 4), fbm(p + 3.2 * a + float2(8.3, 2.8) - t * .5, 4));
    float f = fbm(p + 3 * b, 5);
    float rim = 1 - abs(2 * fbm(p * 1.3 + 2.4 * b + 4, 4) - 1);
    float3 c = lerp(B.rgb, A.rgb, smoothstep(.30, .68, b.x + (a.y - .5) * .5));
    float3 col = c * pow(saturate(f * 1.45 - .18), 2.6) * 1.9;
    col += lerp(c, 1, .45) * pow(rim, 14) * smoothstep(.35, .75, f) * .75;
    col += c * .05;
    float2 s = at(pos, .015);
    col += (stars(s, 26, R.z) + stars(s + 3, 47, R.z) * .7) * (1 - .8 * smoothstep(.35, .7, f)) * 1.2;
    return done(col * .62, pos);
}

// ---- curtains of light in the sky, mountains and a lake that mirrors them
float curtain(float2 p, float t, float soft) { // soft: how far the next look is away; the folds get that wide, so no steps are seen
    p += (float2(noise(p * .9 + t * .25), noise(p * .9 + 17 - t * .2)) - .5) * 1.7;
    float a = 1 - abs(2 * noise(p * float2(1.25, .5) + float2(t * .22, 0)) - 1);
    float ray = .25 + 1.1 * noise(float2(p.x * 13 + t * 1.3, p.y * 2.2)) * (.5 + noise(float2(p.x * 31 - t, p.y * 3)));
    float n = 7 / (1 + soft * 9); return pow(a, n) * sqrt((n + 1) / 8) * lerp(ray, .55, saturate(soft * 5));
}
float4 north(float4 pos : SV_Position) : SV_Target {
    float2 u = unit(pos), p = at(pos, .02); float t = R.z * .16, shore = .80;
    float ridge = shore - .055 - .10 * fbm(float2(p.x * 2.6 + 4 + M.x * .03, 1), 5) - .03 * noise(float2(p.x * 1.1, 8));
    bool lake = u.y > shore; float y = lake ? 2 * shore - u.y : u.y;
    float wave = lake ? (noise(float2(p.x * 7, u.y * 70 - R.z * .9)) - .5) * (u.y - shore) * .55 : 0;
    float x = p.x + wave; y += wave * .4;
    float up = (shore - y) * 1.25 + .06; float3 col = 0; const int N = 28; float grain = (frac(52.9829189 * frac(dot(pos.xy, float2(.06711056, .00583715)))) - .5) * .5;
    [loop] for (int i = 0; i < N; i++) {
        float k = (i + .5 + grain) / N, high = .75 + k * .95;
        float2 g = float2(x, 1) * high / (up + .16) ;
        float d = curtain(g * 1.05 + float2(0, 3), t, .95 / N / (up + .16) * 1.05) * exp(-k * 2.6) * smoothstep(0, .12, k + .02);
        col += d * lerp(lerp(B.rgb, 1, .12), A.rgb, smoothstep(.08, .55, k));
    }
    col *= .30 * 26 / N * smoothstep(0, .16, up);
    float3 sky = lerp(B.rgb * .10, A.rgb * .03, saturate(up)) + stars(float2(x, y * R.y / min(R.x, R.y)), 34, R.z) * .9 * (up > .06);
    col += sky;
    float m = smoothstep(ridge - .003, ridge + .003, y);
    col = lerp(col, col * .05 + B.rgb * .012, m * (lake ? .85 : 1));
    if (lake) col = col * .55 + B.rgb * .02 + lerp(B.rgb, 1, .3) * .22 * exp(-abs(u.y - shore) * 220);
    return done(col * .92, pos);
}

// ---- a black hole: light bends around it, its hot disc turns
float4 hole(float4 pos : SV_Position) : SV_Target {
    float2 p = at(pos, .05) * 1.55; float t = R.z;
    float tilt = .20 + .03 * sin(t * .11), roll = -.28 + .05 * sin(t * .07);
    p = mul(float2x2(cos(roll), -sin(roll), sin(roll), cos(roll)), p);
    float3 o = float3(0, sin(tilt) * 9, -cos(tilt) * 9), f = normalize(-o), r = float3(1, 0, 0), up = cross(f, r);
    float3 d = normalize(f * 1.15 + r * p.x + up * p.y); float3 x = o, v = d, col = 0; float see = 1; int hits = 0;
    float3 hv = cross(x, v); float h = dot(hv, hv); bool in_ = false; x += v * 1.7;
    [loop] for (int i = 0; i < 84; i++) {
        float q = dot(x, x), l = sqrt(q); if (l < 1.0) { in_ = true; break; } if (l > 11 && dot(x, v) > 0) break;
        float dt = clamp(l * .085, .06, .5); v += -1.5 * h * x / (q * q * l) * dt; float3 n = x + v * dt;
        if (x.y * n.y < 0 && see > .02 && hits < 2) { hits++; float near = hits == 1 ? 1 : smoothstep(2.6, 2.75, sqrt(h));
            float k = x.y / (x.y - n.y); float3 c = lerp(x, n, k); float e = length(c.xz);
            if (e > 2.0 && e < 6.6) {
                float a = atan2(c.z, c.x), w = t * 1.5 / pow(e, 1.5) * 2.2;
                float2 sp = float2(cos(a - w), sin(a - w));
                float g = fbm(float2(e * 3.2, 0) + sp * 2.2, 4) * .75 + .5 * lerp(.5, noise(float2(e * 8, 3)), hits == 1 ? 1 : .35);
                float b = smoothstep(2.0, 2.5, e) * smoothstep(6.6, 3.4, e) * g * near;
                float dop = 1 + .65 * dot(normalize(float3(-c.z, 0, c.x)), -normalize(v)); // towards you = brighter
                float3 tint = lerp(lerp(A.rgb, 1, .55), lerp(A.rgb, B.rgb, smoothstep(3.6, 6.2, e)), smoothstep(2.1, 3.6, e));
                col += see * tint * b * pow(dop, 2.2) * 1.5; see *= 1 - saturate(b * 1.1);
            }
        }
        x = n;
    }
    float bb = sqrt(h), w1 = fwidth(bb), far = max(bb - 2.66, 0), edge = smoothstep(2.66 - w1, 2.66 + w1, bb);
    col += see * edge * lerp(A.rgb, 1, .45) * (exp(-far * 9) * .5 + exp(-far * 2.2) * .10);
    if (!in_) { see *= smoothstep(2.66, 2.8, bb); float2 s = v.xy / (abs(v.z) + .4); col += see * (stars(s * 1.2, 22, t) + stars(s * 1.2 + 5, 41, t) * .6); col += see * lerp(A.rgb, B.rgb, fbm(s * 2 + 3, 3)) * pow(fbm(s * 1.6 + 1, 4), 3) * .55; }
    return done(col * .95, pos);
}

// ---- heavy glossy liquid
float bump(float2 p, float t) { [unroll] for (int i = 1; i < 5; i++) p += float2(.62 / i * sin(i * 1.55 * p.y + t + i * .9), .62 / i * cos(i * 1.45 * p.x - t * .8 + i * 1.7)); return sin(p.x * 1.5 + p.y * 1.1); }
float4 liquid(float4 pos : SV_Position) : SV_Target {
    float2 p = at(pos, .06) * 3.1; float t = R.z * .16; const float e = .02;
    float h = bump(p, t); float2 g = float2(bump(p + float2(e, 0), t) - h, bump(p + float2(0, e), t) - h) / e;
    float3 n = normalize(float3(-g * .42, 1)); float f = 1 - n.z;
    float3 l1 = normalize(float3(.5 + M.x * .5, .7 + M.y * .5, .6)), l2 = normalize(float3(-.8, -.35, .45));
    float s1 = pow(saturate(dot(reflect(float3(0, 0, -1), n), l1)), 26), s2 = pow(saturate(dot(reflect(float3(0, 0, -1), n), l2)), 12);
    float3 mixd = lerp(B.rgb, A.rgb, smoothstep(-.75, .75, h + .4 * sin(t * 1.3 + p.x * .5)));
    float3 col = mixd * (.05 + .62 * pow(f, 1.25)) + A.rgb * s2 * .42 + lerp(B.rgb, 1, .65) * s1 * .62;
    col *= .45 + .55 * smoothstep(-1, .5, h);
    return done(col, pos);
}

// ---- flying through the stars
float4 warp(float4 pos : SV_Position) : SV_Target {
    float2 p = at(pos, .13); float r = length(p) + 1e-4, a = atan2(p.y, p.x) / TAU + .5, t = R.z; float3 col = 0;
    float px = 1.3 / min(R.x, R.y);
    [unroll] for (int i = 0; i < 4; i++) {
        float n = 46 + i * 34, c = floor(a * n), k = frac(a * n) - .5; float2 q = h2(float2(c, i * 7.1 + 1)); float sp = .16 + .34 * q.x;
        float z = frac(q.y + t * sp * .55), far = .03 + pow(z, 2.6) * 1.35, len = .015 + far * .34;
        float side = abs(k + (q.x - .5) * .5) * TAU / n * r, wide = px * (.8 + far * 1.5), cell = smoothstep(.5, .36, abs(k)) * smoothstep(.012, .07, r - i * .012);
        float s = smoothstep(far - len, far, r) * smoothstep(far + px * 3, far - px * 2, r) * cell;
        float3 tint = lerp(lerp(B.rgb, A.rgb, step(.5, frac(q.x * 7))), 1, .35 + .3 * z);
        col += tint * s * smoothstep(wide + px * 1.1, max(wide - px * .9, 0), side) * smoothstep(0, .18, z) * 1.05;
        col += tint * s * smoothstep(wide * 9, 0, side) * .16;
    }
    float tun = fbm(float2(log(r) * 2.2 - t * .55, sin(a * TAU) * 1.6 + cos(a * TAU * 2)), 4);
    col += lerp(B.rgb, A.rgb, smoothstep(.1, .8, r)) * pow(tun, 2.6) * smoothstep(0, .55, r) * .8;
    col += lerp(B.rgb, 1, .4) * (.028 / (r + .035)) * (.9 + .1 * sin(t * .8)) * smoothstep(.9, .0, r);
    return done(col, pos);
}

// ---- a glowing grid that runs to the horizon, a sun over it
float4 grid(float4 pos : SV_Position) : SV_Target {
    float2 u = unit(pos), p = at(pos, 0); float t = R.z, hor = .56, asp = R.x / R.y; float3 col; float px = 1 / R.y;
    float x = (u.x - .5) * asp - M.x * .05;
    if (u.y > hor) {
        float y = u.y - hor, z = .155 / (y + .004), gx = x * z * 5.2 + M.x * .4 * z, gz = z * 5 + t * .85;
        float wx = z * 5.2 * px, wz = z * z * 5 / .155 * px;
        float lx = abs(frac(gx) - .5), lz = abs(frac(gz) - .5); lx = .5 - lx; lz = .5 - lz;
        float fade = exp(-z * .42) ;
        float g = max(smoothstep(wx * 1.5 + .012, wx * .2, lx), smoothstep(wz * 1.5 + .012, wz * .2, lz)), glow = exp(-lx * 11) + exp(-lz * 11);
        float pulse = exp(-pow(frac((gz - t * 2.3) * .045) - .5, 2) * 260);
        float3 c = lerp(A.rgb, B.rgb, saturate(y * 1.5));
        col = c * (g * (.75 + pulse * 1.3) + glow * .16) * fade;
        float ref = exp(-pow(x / (.10 + y * .5), 2)) * exp(-y * 5) * (.7 + .3 * sin(y * 150 - t * 3));
        col += lerp(A.rgb, 1, .25) * ref * .34 + c * .03;
    } else {
        float y = hor - u.y; float2 s = float2(x, y - .155); float r = length(s), R0 = .225;
        float cut = smoothstep(-.02, .02, sin((y * 62) + t * .7) + y * 7.5 - .75);
        float3 sun = lerp(A.rgb, lerp(B.rgb, 1, .45), smoothstep(.0, .40, y));
        col = sun * smoothstep(R0 + px * 1.5, R0 - px, r) * cut * .78;
        col += A.rgb * exp(-max(r - R0, 0) * 7) * .26 + lerp(A.rgb, B.rgb, .5) * exp(-y * 16) * .30;
        float m = .035 + .13 * smoothstep(.10, .75, abs(x)) * (.35 + fbm(float2(x * 5.5 + 20, 2), 4));
        float e = m - y; float3 mt = B.rgb * .05 + lerp(A.rgb, B.rgb, .6) * exp(-abs(e) * 240) * .85;
        col = lerp(col + stars(float2(x, y), 30, t) * smoothstep(.1, .4, y) * step(R0, r), mt, smoothstep(-px, px, e));
    }
    col += lerp(A.rgb, 1, .4) * exp(-abs(u.y - hor) * 150) * .55;
    return done(col, pos);
}

// ---- hexagons, light runs through them in rings
float4 hexa(float4 pos : SV_Position) : SV_Target {
    float2 p = at(pos, .05) * 8.5; float t = R.z; const float2 s = float2(1, 1.7320508);
    float2 a = fmod(p + 400 * s, s) - s * .5, b = fmod(p + 400 * s - s * .5, s) - s * .5; float2 g = dot(a, a) < dot(b, b) ? a : b, id = p - g;
    float2 q = abs(g); float e = .5 - max(dot(q, s * .5), q.x); float px = 8.5 / min(R.x, R.y);
    float rnd = h1(floor(id * 4 + .5)), far = length(id);
    float ring = 0; [unroll] for (int i = 0; i < 3; i++) { float n = floor(t * .16 + i * .333), k = frac(t * .16 + i * .333); float2 c = (h2(float2(n, i * 5.3)) - .5) * float2(R.x, R.y) / min(R.x, R.y) * 7; ring += exp(-pow((length(id - c) - k * 11) * .75, 2)) * (1 - k) ; }
    float blink = pow(.5 + .5 * sin(t * (.35 + rnd) + rnd * 60), 10) * step(.55, rnd);
    float light = saturate(ring * .95 + blink * .5); float3 c = lerp(B.rgb, A.rgb, smoothstep(.2, .85, noise(id * .22 + t * .07) + ring * .25));
    float edge = smoothstep(px * 1.6 + .018, .012, e), in_ = smoothstep(.02, .30, e);
    float3 col = c * (edge * (.16 + light * 1.15) + (1 - in_) * light * .42 + in_ * light * .13);
    col += c * .10 * (1 - in_) * noise(id * .3 - t * .1) + lerp(c, 1, .5) * edge * pow(light, 3) * .5;
    float lift = dot(normalize(g + 1e-4), normalize(float2(.4, 1))) * smoothstep(.24, .03, e) * (1 - edge);
    col += c * saturate(lift) * .07;
    return done(col, pos);
}

// ---- neon rain at night: wet ground, rings where the drops fall, lights far away
float4 rain(float4 pos : SV_Position) : SV_Target {
    float2 u = unit(pos); float asp = R.x / R.y, t = R.z; float2 p = float2((u.x - .5) * asp, 1 - u.y); float hor = .30; float3 col = 0;
    [unroll] for (int k = 0; k < 7; k++) { // lights of a city, out of focus, and their mirror on the ground
        float2 q = h2(float2(k, 3.3)); float2 c = float2((q.x - .5) * asp * 1.15 - M.x * .03 * (1 + q.y), hor + .10 + q.y * .36); float r = .05 + .075 * frac(q.x * 9);
        float3 l = lerp(A.rgb, B.rgb, step(.5, frac(q.y * 13))); float on = .75 + .25 * sin(t * (.3 + q.x) + k);
        float d = length(p - c); col += l * on * (smoothstep(r, r * .86, d) * (.11 + .10 * smoothstep(r * .5, r, d)) + exp(-d * 8) * .13);
        float my = hor - p.y; if (my > 0) { float dx = (p.x - c.x + (noise(float2(p.x * 14, p.y * 60 - t * 2)) - .5) * .05) / (r * (1 + my)); col += l * on * exp(-dx * dx * 1.4) * exp(-my * 5) * .30; }
    }
    if (p.y < hor) {
        float z = .16 / (hor - p.y + .03); float2 g = float2(p.x * z * 5, z * 5); 
        [unroll] for (int j = 0; j < 2; j++) { float2 f = g * (1 + j * .6) + j * 3.7, i = floor(f), o = h2(i) * .5 + .25; float s = frac(t * .8 + h1(i + 5 * j)), n = floor(t * .8 + h1(i + 5 * j)); o = .3 + .4 * h2(i + n * 1.7);
            float d = length((f - i - o) * float2(1, 1)), w = .03 + .02 * z; float q = exp(-pow((d - s * .3) / w, 2)) * (1 - s) * step(.35, h1(i + n)); col += lerp(B.rgb, 1, .35) * q * .5 * exp(-z * .35); }
    }
    [unroll] for (int i = 0; i < 4; i++) {
        float n = 26 + i * 17, sp = 1.9 - i * .28, sl = .05; float2 q = float2((p.x + p.y * sl + M.x * .03 * (4 - i)) * n, 0); float c = floor(q.x), r = h1(float2(c, i + 1));
        float y = p.y * (.9 + i * .25) + t * sp * (.8 + r * .4) + r * 17, cell = floor(y), f = frac(y); float on = step(.52, h1(float2(c + cell * 13.1, i * 3 + 2))), len = .14 + .2 * r;
        float x = abs(frac(q.x) - .5 - (r - .5) * .5) / n, w = .0011 + .0007 * (3 - i) * .5 + .4 / R.y;
        float s = smoothstep(0, .02, f) * smoothstep(len, 0, f);
        col += lerp(lerp(A.rgb, B.rgb, step(.45, frac(r * 5))), 1, .30) * on * s * smoothstep(w * 1.6, w * .3, x) * (.75 - i * .13);
    }
    col += lerp(A.rgb, B.rgb, u.x) * .05 * exp(-abs(p.y - hor) * 7);
    return done(col, pos);
}

// ---- flames
float4 fire(float4 pos : SV_Position) : SV_Target {
    float2 u = unit(pos); float asp = R.x / R.y, t = R.z; float2 p = float2((u.x - .5) * asp - M.x * .04, 1 - u.y);
    float2 q = float2(p.x * 2.5, p.y * 1.55 - t * .42); float w = fbm(q * 1.1 + float2(0, -t * .12), 4) - .5;
    float n = fbm(q * float2(1.5, 1) + float2(w * 1.5 + sin(t * .3) * .2, w * 1.1 - t * .2), 5);
    float high = .50 + .16 * sin(p.x * 2.3 + t * .21) + .08 * sin(p.x * 5.1 - t * .34);
    float f = saturate(n * 1.9 - .30 - pow(saturate(p.y / high), .7) * .86 - smoothstep(.55, .95, p.y) * .5);
    float tongue = pow(1 - abs(2 * fbm(q * float2(3.4, 1.1) + w * 2.4, 4) - 1), 7) * smoothstep(.03, .4, f);
    float3 hot = lerp(A.rgb, float3(1, .78, .42), .55);
    float3 col = A.rgb * pow(f, 1.3) * 1.35 + hot * pow(f, 2.6) * 1.8 + lerp(hot, 1, .4) * tongue * .9;
    col += lerp(A.rgb, B.rgb, .65) * smoothstep(.0, .10, f) * smoothstep(.30, .08, f) * .07;
    col += A.rgb * .20 * exp(-p.y * 3.1);
    [unroll] for (int i = 0; i < 3; i++) { // sparks
        float s = 9 + i * 6; float2 g = float2(p.x + .03 * sin(p.y * 9 + t * 1.3 + i), p.y - t * (.13 + .05 * i)) * s, c = floor(g), o = h2(c + i * 31) * .6 + .2; float r = h1(c + 7 + i);
        float d = length(g - c - o); col += hot * step(.80, r) * (smoothstep(.07, .01, d) + .22 * smoothstep(.3, 0, d)) * (.5 + .5 * sin(t * 6 * r + r * 50)) * smoothstep(1.0, .25, p.y) * 1.2;
    }
    return done(col, pos);
}
