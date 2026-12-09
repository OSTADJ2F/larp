// DLSS Ray Reconstruction's guide buffers from the title's G-buffer
// (`crate::dlssrr::guides`). One thread a pixel of the render size.
//
// The G-buffer as the title's lighting reads it (`DENOISING-RR-BRIEF.md`
// 10a): GB0.rgb diffuse albedo, sRGB-encoded; GB1.r 1 - perceptual
// roughness, GB1.gba a 24-bit octahedral world normal (12 bits an axis);
// GB2.rgb F0 stored as sqrt(1 - sqrt(1 - F0)). Read through UNORM views of
// copies of ours, so the stored bytes come as they are.

cbuffer Guides : register(b0)
{
    uint2 size;          // the render size
    uint flags;          // 1: the camera is given; 2: depth inverted (near 1, far 0); 4: the hit distance is given
    float depth_ratio;   // a hit distance block's depth this far off the pixel's (relative) looks to its neighbours
    float4 right;        // the camera's axes in the world (rows of its matrix)
    float4 up;
    float4 back;
    float2 ray_scale;    // the view ray's slope per unit of NDC: 1 / P[0][0], 1 / P[1][1]
    float2 pad;
};

Texture2D<float4> gb0 : register(t0);
Texture2D<float4> gb1 : register(t1);
Texture2D<float4> gb2 : register(t2);
Texture2D<float> depth : register(t3);
Texture2D<float4> hit : register(t4);    // the reflections' (+-distance, vector) per 2x2 block
RWTexture2D<float4> diffuse_out : register(u0);
RWTexture2D<float4> specular_out : register(u1);
RWTexture2D<float4> normals_out : register(u2);
RWTexture2D<float> hit_out : register(u3);

static const float SKY_HIT_DISTANCE = 65504.0;

float3 srgb_to_linear(float3 c)
{
    return c <= 0.04045 ? c / 12.92 : pow((c + 0.055) / 1.055, 2.4);
}

// The title's decode (TL_PS_PBR_MATERIAL_STANDARD 0x148-0x2d4): the three
// bytes as one 24-bit number, x in its low 12 bits, y in its high 12.
float3 octahedral_normal(float3 gba)
{
    uint3 b = (uint3)round(saturate(gba) * 255.0);
    uint p = b.x | (b.y << 8) | (b.z << 16);
    float2 o = float2(p & 0xfff, p >> 12) * (2.0 / 4095.0) - 1.0;
    float3 n = float3(o, 1.0 - abs(o.x) - abs(o.y));
    float t = saturate(-n.z);
    n.xy += n.xy >= 0.0 ? -t : t;
    return normalize(n);
}

// NVIDIA's DLSS-RR Integration Guide, appendix "Specular Albedo
// Calculation", as it is.
float3 EnvBRDFApprox2(float3 SpecularColor, float alpha, float NoV)
{
    NoV = abs(NoV);
    // [Ray Tracing Gems, Chapter 32]
    float4 X;
    X.x = 1.f;
    X.y = NoV;
    X.z = NoV * NoV;
    X.w = NoV * X.z;
    float4 Y;
    Y.x = 1.f;
    Y.y = alpha;
    Y.z = alpha * alpha;
    Y.w = alpha * Y.z;
    float2x2 M1 = float2x2(0.99044f, -1.28514f, 1.29678f, -0.755907f);
    float3x3 M2 = float3x3(1.f, 2.92338f, 59.4188f, 20.3225f, -27.0302f,
        222.592f, 121.563f, 626.13f, 316.627f);
    float2x2 M3 = float2x2(0.0365463f, 3.32707, 9.0632f, -9.04756);
    float3x3 M4 = float3x3(1.f, 3.59685f, -1.36772f, 9.04401f, -16.3174f,
        9.22949f, 5.56589f, 19.7886f, -20.2123f);
    float bias = dot(mul(M1, X.xy), Y.xy) * rcp(dot(mul(M2, X.xyw), Y.xyw));
    float scale = dot(mul(M3, X.xy), Y.xy) * rcp(dot(mul(M4, X.xzw), Y.xyw));
    // This is a hack for specular reflectance of 0
    bias *= saturate(SpecularColor.g * 50);
    return mad(SpecularColor, max(0, scale), max(0, bias));
}

// The specular hit distance at pixel p of depth d: its 2x2 block's, or
// where the block's depth (at its first pixel) is more than depth_ratio
// off the pixel's, the neighbouring block's nearest to it by depth. The
// title's value is negative where its filter had samples and positive
// where it did not (a neighbour's, or none): its size is the distance;
// 0 is none.
float hit_distance(int2 p, float d)
{
    int2 q = p >> 1;
    float v = hit.Load(int3(q, 0)).x;
    float off = abs(depth.Load(int3(q * 2, 0)) - d);
    if (off > depth_ratio * abs(d))
    {
        int2 steps[4] = { int2(1, 0), int2(-1, 0), int2(0, 1), int2(0, -1) };
        [unroll]
        for (int i = 0; i < 4; i++)
        {
            int2 n = q + steps[i];
            if (any(n < 0) || any(n * 2 >= int2(size)))
                continue;
            float n_off = abs(depth.Load(int3(n * 2, 0)) - d);
            if (n_off < off)
            {
                off = n_off;
                v = hit.Load(int3(n, 0)).x;
            }
        }
    }
    return min(abs(v), SKY_HIT_DISTANCE);
}

[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    if (any(id.xy >= size))
        return;
    int3 at = int3(id.xy, 0);
    float d = depth.Load(at);
    bool sky = (flags & 2) != 0 ? d <= 0.0 : d >= 1.0;
    if (sky)
    {
        // The guide's defaults for the sky (G-3.4.1 to 3.4.4).
        diffuse_out[id.xy] = float4(0.5, 0.5, 0.5, 0.0);
        specular_out[id.xy] = 0.0;
        normals_out[id.xy] = 0.0;
        if ((flags & 4) != 0)
            hit_out[id.xy] = SKY_HIT_DISTANCE;
        return;
    }
    float3 diffuse = srgb_to_linear(gb0.Load(at).rgb);
    float4 g1 = gb1.Load(at);
    // Perceptual roughness: the appendix squares it, as the title's BRDF does.
    float roughness = 1.0 - g1.r;
    float3 n = octahedral_normal(g1.gba);
    float3 e = gb2.Load(at).rgb;
    float3 e2 = e * e;
    float3 f0 = e2 * (2.0 - e2);
    float nov = 1.0;
    if ((flags & 1) != 0)
    {
        // The view ray through the pixel's centre, in the world (no jitter).
        float2 ndc = float2((id.x + 0.5) / size.x * 2.0 - 1.0, 1.0 - (id.y + 0.5) / size.y * 2.0);
        float3 ray = ndc.x * ray_scale.x * right.xyz + ndc.y * ray_scale.y * up.xyz - back.xyz;
        nov = dot(n, -normalize(ray));
    }
    diffuse_out[id.xy] = float4(diffuse, 0.0);
    specular_out[id.xy] = float4(EnvBRDFApprox2(f0, roughness * roughness, nov), 0.0);
    normals_out[id.xy] = float4(n, roughness);
    if ((flags & 4) != 0)
        hit_out[id.xy] = hit_distance(int2(id.xy), d);
}
