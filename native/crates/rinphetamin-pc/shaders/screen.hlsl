// What the window shows (src/render/screen.rs): the engine's picture, and its interface over it.
//
//   dxc -T vs_6_6 -E corner -Fo screen_corner.dxil screen.hlsl
//   dxc -T ps_6_6 -E texel -Fo screen_texel.dxil screen.hlsl
//   dxc -T ps_6_6 -E pane -Fo screen_pane.dxil screen.hlsl
//
// The interface has a size of its own, and its colours are multiplied by how much they cover. On a screen in HDR the engine makes its picture for
// that (PQ, BT.2020), but not its interface: that is brought there, its white as bright as `white` says (nits).
cbuffer C : register(b0) {
    uint under, over, what;
    float white;
    float2 size;
    // What the light of the picture is multiplied by; 1: it stays as it is.
    float times;
    // How the interface lies on the picture (`Wanted::places` in src/render/laid.rs): how much of its width it takes, in the middle; how large the
    // radar is, 0: it stays where it is; where the radar's left end is.
    float fit, radar, edge;
    // Where the picture begins on the buffer (src/render/canvas.rs); `size` is how large it is there, and black is around it.
    float2 origin;
    // How many of the picture's texels go into a pixel, across and down.
    float by;
    // How much of the height is black, from above and from below, beside the interface.
    float beside;
    // How much lighter its dark parts get, on an ordinary screen (from Darner's planes.rs, GPL-3.0-or-later).
    float lift;
    // On an ordinary screen: how many nits of a picture made for one in HDR are its white.
    float ordinary;
    // On a screen in HDR, for an interface laid over the picture as light (`IN_LIGHT`): how bright its white is (nits).
    float shines;
    // Darner b71ed85 (GPL-3.0-or-later). Scene only, in the output's colour space.
    float3 tint;
    // The brightest the screen gets, in nits. For RENODX.
    float peak_nits;
};
SamplerState stretch : register(s0);

static const uint COVERED = 1, UNDER_IS_PLAIN = 2, OVER_IS_PLAIN = 4, UNDER_IS_BRIGHT = 8, OVER_IS_BRIGHT = 16, IN_LIGHT = 32, RENODX = 64;

float4 corner(uint i : SV_VertexID) : SV_Position {
    return float4(float2(i & 1, i >> 1) * 4.0 - 1.0, 0.0, 1.0);
}

float3 pq(float3 nits) {
    float3 p = pow(saturate(nits / 10000.0), 0.1593017578125);
    return pow((0.8359375 + 18.8515625 * p) / (1.0 + 18.6875 * p), 78.84375);
}

float3 nits_of(float3 c) {
    float3 p = pow(saturate(c), 1.0 / 78.84375);
    return 10000.0 * pow(max(p - 0.8359375, 0.0) / (18.8515625 - 18.6875 * p), 1.0 / 0.1593017578125);
}

float3 widened(float3 l) {
    return float3(
        dot(l, float3(0.6274039, 0.3292830, 0.0433131)),
        dot(l, float3(0.0690973, 0.9195404, 0.0113623)),
        dot(l, float3(0.0163914, 0.0880133, 0.8955953)));
}

float4 brought(float4 c, float white) {
    float covers = saturate(c.a);
    float3 l = pow(saturate(c.rgb / max(covers, 1e-4)), 2.2);
    return float4(pq(widened(l) * white) * covers, covers);
}

// The other way: what is made for a screen in HDR, on an ordinary one. (Windows or the screen refused HDR after the engine was told of it.) What is
// brighter than three quarters of white nears it, in its own colour.
float4 back(float4 c) {
    float covers = saturate(c.a);
    float3 l = nits_of(c.rgb / max(covers, 1e-4)) / ordinary;
    l = max(float3(
        dot(l, float3(1.6604910, -0.5876411, -0.0728499)),
        dot(l, float3(-0.1245505, 1.1328999, -0.0083494)),
        dot(l, float3(-0.0181508, -0.1005789, 1.1187297))), 0.0);
    float most = max(l.r, max(l.g, l.b));
    if (most > 0.75)
        l *= (1.0 - 0.25 * exp((0.75 - most) * 4.0)) / most;
    return float4(pow(saturate(l), 1.0 / 2.2) * covers, covers);
}

// The radar and what belongs to it lie in this corner of the interface: left of the one, below the other.
static const float2 CORNER = float2(0.2, 0.76);

bool in_corner(float2 p) {
    return p.x >= 0.0 && p.x < CORNER.x && p.y > CORNER.y;
}

// The interface at a place of the picture (0 to 1).
float4 interface_at(Texture2D<float4> laid, float2 p) {
    float2 own = p;
    if (fit != 1.0)
        own.x = (p.x - (1.0 - fit) * 0.5) / fit;
    float4 c = own.x < 0.0 || own.x > 1.0 ? 0.0 : laid.SampleLevel(stretch, own, 0.0);
    if (radar > 0.0) {
        if (in_corner(own))
            c = 0.0;
        float2 by = 1.0 / float2(fit * radar, radar);
        float2 from = float2((p.x - edge) * by.x, 1.0 - (1.0 - p.y) * by.y);
        if (in_corner(from)) {
            // (Smaller than it was drawn: a texel for each quarter of the pixel.)
            float2 q = 0.25 * by / size;
            float4 r = laid.SampleLevel(stretch, from + q, 0.0) + laid.SampleLevel(stretch, from - q, 0.0)
                + laid.SampleLevel(stretch, from + float2(q.x, -q.y), 0.0) + laid.SampleLevel(stretch, from + float2(-q.x, q.y), 0.0);
            r *= 0.25;
            c = r + c * (1.0 - r.a);
        }
    }
    return c;
}

// What is on the picture under a pixel that takes several of its texels: their mean, each as much as is under the pixel, as light.
float3 mean(Texture2D<float4> picture, float2 p, bool bright) {
    float2 first = (p - 0.5) * by, last = first + by;
    float2 most = size * by - 1.0;
    float3 sum = 0.0;
    float parts = 0.0;
    for (float y = floor(first.y); y < last.y; y++) {
        for (float x = floor(first.x); x < last.x; x++) {
            float2 t = float2(x, y);
            float2 there = min(last, t + 1.0) - max(first, t);
            float part = max(there.x, 0.0) * max(there.y, 0.0);
            float3 c = picture.Load(int3(clamp(t, 0.0, most), 0)).rgb;
            sum += part * (bright ? nits_of(c) : pow(max(c, 0.0), 2.2));
            parts += part;
        }
    }
    sum /= max(parts, 1e-6);
    return bright ? pq(sum) : pow(sum, 1.0 / 2.2);
}

// The picture's light in the manner of RenoDX: a little toe below middle grey, the highlights rolled off toward the screen's peak in luminance, so
// that their hue stays, and only the very brightest going some way to white. Paper white stays where it is; the interface is laid over it afterwards.
float3 renodx(float3 nits) {
    float pw = max(white, 80.0);
    float3 norm = max(nits, 0.0) / pw;
    float yn = dot(norm, float3(0.2627, 0.6780, 0.0593));
    float peak_ratio = max(peak_nits, pw * 2.0) / pw;
    float y_toe = yn < 0.18 ? 0.18 * pow(max(yn / 0.18, 0.0), 1.04) : yn;
    float y_out = y_toe <= 1.0 ? y_toe : 1.0 + (peak_ratio - 1.0) * (1.0 - exp(-(y_toe - 1.0) / max(peak_ratio - 1.0, 0.25)));
    float3 rgb_lum = norm * (y_out / max(yn, 1e-6));
    float blowout = smoothstep(peak_ratio * 0.7, peak_ratio * 1.15, yn) * 0.15;
    float3 graded = lerp(rgb_lum, y_out.xxx, blowout);
    return pq(clamp(graded, 0.0, peak_ratio) * pw);
}

// Built-in single-pass ReShade color grading (pure ALU, zero extra textures, applied before HUD composition).
float3 apply_grade(float3 lin, uint grade, bool bright) {
    float3 w = bright ? float3(0.2627, 0.6780, 0.0593) : float3(0.2126, 0.7152, 0.0722);
    float3 lift_c = float3(0.0, 0.0, 0.0);
    float3 gain_c = float3(1.0, 1.0, 1.0);
    float3 sh_tint = float3(1.0, 1.0, 1.0);
    float3 hi_tint = float3(1.0, 1.0, 1.0);
    float contrast = 1.0;
    float vibrance = 0.0;
    float sat = 1.0;
    float shoulder = 0.30;

    if (grade == 1u) {
        // 1: Natural Clear — removes warm yellow-green cast, clean neutral daylight
        gain_c = float3(0.95, 0.99, 1.07);
        contrast = 1.05;
        vibrance = 0.08;
        shoulder = 0.28;
    } else if (grade == 2u) {
        // 2: Photoreal Next-Gen VIP — balanced daylight, crisp contrast, skin-safe vibrance
        lift_c = float3(-0.002, 0.0, 0.004);
        gain_c = float3(0.99, 1.00, 1.03);
        sh_tint = float3(0.97, 0.99, 1.03);
        hi_tint = float3(1.02, 1.01, 0.98);
        contrast = 1.08;
        vibrance = 0.16;
        shoulder = 0.32;
    } else if (grade == 3u) {
        // 3: Vice Sunset VIP — Miami rose-gold highlights & twilight cobalt-violet shadows
        lift_c = float3(0.004, 0.0, 0.011);
        gain_c = float3(1.04, 0.99, 1.00);
        sh_tint = float3(0.94, 0.95, 1.08);
        hi_tint = float3(1.08, 0.99, 0.95);
        contrast = 1.07;
        vibrance = 0.22;
        shoulder = 0.30;
    } else if (grade == 4u) {
        // 4: NVE Crystal VIP — punchy clean blacks, turquoise sky pop, warm sunlight
        lift_c = float3(-0.004, -0.003, -0.001);
        gain_c = float3(0.97, 1.01, 1.06);
        sh_tint = float3(0.96, 1.00, 1.05);
        hi_tint = float3(1.04, 1.01, 0.96);
        contrast = 1.10;
        vibrance = 0.18;
        shoulder = 0.28;
    } else if (grade == 5u) {
        // 5: QuantV Vivid VIP — crisp bright contrast & rich skin-safe vibrance
        gain_c = float3(1.03, 1.02, 1.01);
        hi_tint = float3(1.03, 1.01, 0.98);
        contrast = 1.12;
        vibrance = 0.28;
        sat = 1.04;
        shoulder = 0.26;
    } else if (grade == 6u) {
        // 6: Kodak 2383 VIP — classic film print (creamy warm highlights, teal-cyan shadows)
        lift_c = float3(-0.003, 0.001, 0.003);
        sh_tint = float3(0.91, 1.01, 1.07);
        hi_tint = float3(1.07, 1.02, 0.92);
        contrast = 1.11;
        vibrance = 0.10;
        sat = 0.97;
        shoulder = 0.36;
    } else if (grade == 7u) {
        // 7: Cyber Night VIP — deep ink shadows & cyan-magenta neon separation
        lift_c = float3(-0.006, -0.004, 0.002);
        gain_c = float3(1.05, 0.96, 1.10);
        sh_tint = float3(0.90, 0.97, 1.10);
        hi_tint = float3(1.09, 0.96, 1.04);
        contrast = 1.12;
        vibrance = 0.26;
        shoulder = 0.28;
    } else if (grade == 8u) {
        // 8: Golden Hour VIP — honey-amber sunset glow & warm lifted shadows
        lift_c = float3(0.005, 0.002, -0.002);
        gain_c = float3(1.11, 1.02, 0.87);
        hi_tint = float3(1.06, 1.01, 0.90);
        contrast = 1.05;
        vibrance = 0.15;
        shoulder = 0.34;
    } else if (grade == 9u) {
        // 9: Noir Cinema VIP — dramatic filmic contrast, desaturated cold slate mood
        lift_c = float3(-0.005, -0.004, -0.001);
        sh_tint = float3(0.94, 0.98, 1.05);
        contrast = 1.18;
        sat = 0.58;
        shoulder = 0.32;
    }

    float y0 = max(dot(lin, w), 0.0);
    float3 col = max((lin + lift_c * smoothstep(0.65, 0.0, y0)) * gain_c, 0.0);
    float sh_w = smoothstep(0.45, 0.0, y0);
    float hi_w = smoothstep(0.30, 1.15, y0);
    col = max(col * lerp(float3(1.0, 1.0, 1.0), sh_tint, sh_w) * lerp(float3(1.0, 1.0, 1.0), hi_tint, hi_w), 0.0);

    float y1 = max(dot(col, w), 1e-6);
    float yc = 0.18 * pow(y1 / 0.18, contrast);
    if (!bright && yc > 0.72) {
        yc = 0.72 + 0.28 * (1.0 - exp(-(yc - 0.72) / max(shoulder, 0.15)));
    }
    col *= yc / y1;

    float y2 = max(dot(col, w), 0.0);
    float mx = max(col.r, max(col.g, col.b));
    float mn = min(col.r, min(col.g, col.b));
    float ch = (mx - mn) / max(mx, 1e-5);
    float skin = saturate((col.r - col.g) * 4.0) * saturate((col.g - col.b) * 4.0) * saturate(1.0 - abs(y2 - 0.35) * 1.6);
    float vib_eff = vibrance * (1.0 - saturate(ch)) * (1.0 - 0.65 * skin);
    col = max(lerp(y2.xxx, col, max(sat + vib_eff, 0.0)), 0.0);
    return col;
}

float4 texel(float4 pixel : SV_Position) : SV_Target {
    float2 at = pixel.xy - origin;
    if (any(at < 0.0) || any(at >= size))
        return float4(0.0, 0.0, 0.0, 1.0);
    Texture2D<float4> picture = ResourceDescriptorHeap[under];
    float4 c = float4(by == 1.0 ? picture.Load(int3(at, 0)).rgb : mean(picture, at, white > 0.0 ? !(what & UNDER_IS_PLAIN) : (what & UNDER_IS_BRIGHT) != 0), 1.0);
    if (what & UNDER_IS_PLAIN)
        c = brought(c, white);
    if (what & UNDER_IS_BRIGHT)
        c = back(c);
    float3 more = times * tint;
    if (any(more != 1.0))
        c.rgb = white > 0.0 ? pq(nits_of(c.rgb) * more) : pow(saturate(pow(max(c.rgb, 0.0), 2.2) * more), 1.0 / 2.2);
    if (lift > 0.0 && !(white > 0.0)) {
        float dark = saturate(1.0 - 2.0 * max(c.r, max(c.g, c.b)));
        c.rgb += lift * dark * dark;
    }
    if ((what & RENODX) != 0 && white > 0.0)
        c.rgb = renodx(nits_of(c.rgb));
    uint grade = (what >> 8) & 15u;
    float grade_str = float((what >> 12) & 255u) * 0.01;
    if (grade != 0u && grade_str > 0.0) {
        bool bright = white > 0.0;
        float pw = max(white, 80.0);
        float3 orig_lin = bright ? nits_of(c.rgb) / pw : pow(max(c.rgb, 0.0), 2.2);
        float3 graded_lin = apply_grade(orig_lin, grade, bright);
        float3 out_lin = max(lerp(orig_lin, graded_lin, min(grade_str, 1.5)), 0.0);
        if (bright) {
            float peak_ratio = max(peak_nits, pw * 2.0) / pw;
            c.rgb = pq(min(out_lin, peak_ratio) * pw);
        } else {
            c.rgb = pow(saturate(out_lin), 1.0 / 2.2);
        }
    }
    if (what & COVERED) {
        Texture2D<float4> laid = ResourceDescriptorHeap[over];
        // (Two pixels of the black are under the interface's edge.)
        if (abs(at.x / size.x - 0.5) * 2.0 > fit - 4.0 / size.x && min(at.y, size.y - at.y) < beside * size.y)
            c.rgb = 0.0;
        float4 i = interface_at(laid, at / size);
        if (what & IN_LIGHT) {
            // (As the engine lays it over a picture itself: from R&S Studio's planes.rs. Where there is nothing of it the picture stays to the bit.)
            if (any(i != 0.0))
                c.rgb = pq(widened(pow(saturate(i.rgb), 2.2)) * shines + (1.0 - pow(saturate(i.a), 0.65)) * nits_of(c.rgb));
            return float4(c.rgb, 1.0);
        }
        if (what & OVER_IS_PLAIN)
            i = brought(i, white);
        if (what & OVER_IS_BRIGHT)
            i = back(i);
        c.rgb = c.rgb * (1.0 - i.a) + i.rgb;
    }
    return float4(c.rgb, 1.0);
}

// A panel of ours over it, texel for texel: from where it begins on, row by row, blue in the lowest byte.
//
// This runs for pixels beside the panel as well: they are drawn four at a time, and at its edge some of the four lie outside. Nobody sees what
// comes of them, but they read too, and the card does not know how long the buffer is.
cbuffer P : register(b0) {
    uint2 begins, extent;
    float nits;
};
ByteAddressBuffer sheet : register(t0);

float4 pane(float4 at : SV_Position) : SV_Target {
    uint2 p = min(uint2(at.xy) - begins, extent - 1);
    uint c = sheet.Load(4 * (p.y * extent.x + p.x));
    float4 t = float4(c >> 16 & 255, c >> 8 & 255, c & 255, c >> 24) / 255.0;
    return nits > 0.0 ? brought(t, nits) : t;
}
