// Ray Reconstruction: the G-buffer copied at the material classing's
// dispatch (`guides.rs` `at_anchor`). GB0 to GB2 are read through shader
// views, as that dispatch reads them, so whatever layout the title has them
// in for it holds the read; their bytes go into the copies unchanged
// (8-bit views both ways, no sRGB decode).

cbuffer Copy : register(b0)
{
    uint2 size;   // the targets' size
};

Texture2D<float4> gb0 : register(t0);
Texture2D<float4> gb1 : register(t1);
Texture2D<float4> gb2 : register(t2);
RWTexture2D<unorm float4> copy0 : register(u0);
RWTexture2D<unorm float4> copy1 : register(u1);
RWTexture2D<unorm float4> copy2 : register(u2);

[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    if (any(id.xy >= size))
        return;
    int3 p = int3(id.xy, 0);
    copy0[id.xy] = gb0.Load(p);
    copy1[id.xy] = gb1.Load(p);
    copy2[id.xy] = gb2.Load(p);
}
