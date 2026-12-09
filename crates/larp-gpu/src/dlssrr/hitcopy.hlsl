// Ray Reconstruction: the reflections' hit distance copied right behind the
// title's spatial filter (`guides.rs` `after_hit_writer`). The title's
// texture is read through an unordered access view, in the layout its
// dispatch just wrote it in; only the first channel (+-distance) is kept,
// over the blocks of the render size.

cbuffer Copy : register(b0)
{
    uint2 size;   // the blocks copied: the copy's size
};

RWTexture2D<float4> hit_in : register(u0);   // the title's (+-distance, vector)
RWTexture2D<float> hit_copy : register(u1);  // ours: +-distance

[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    if (any(id.xy >= size))
        return;
    hit_copy[id.xy] = hit_in[id.xy].x;
}
