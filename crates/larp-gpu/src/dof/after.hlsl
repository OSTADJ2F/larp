// The depth of field's composite behind the upscaler (`after.rs`): the
// layers it was drawn into (over 0: S; over keep: S + keep T) put over the
// upscaled picture as its blend would, out = S + out * T, read where the
// output pixel's point stands in the jittered render; then the layers set
// to 0 and keep again.

cbuffer Upscaled : register(b0)
{
    uint2 size;         // what is written: the output (main), the layers (clear)
    float2 scale;       // render pixels per output pixel
    float2 jitter;      // the jitter offset in render pixels, as DLSS takes it
    float2 inv_layer;   // one over the layers' size
    float keep;         // what the second layer holds where nothing was drawn
    float3 pad;
};

Texture2D<float4> over_zero : register(t0);   // S
Texture2D<float4> over_keep : register(t1);   // S + keep T
SamplerState linear_clamp : register(s0);
RWTexture2D<float4> picture : register(u0);
RWTexture2D<float4> layer_zero : register(u1);
RWTexture2D<float4> layer_one : register(u2);

[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    if (any(id.xy >= size))
        return;
    float2 at = ((float2(id.xy) + 0.5) * scale + jitter) * inv_layer;
    float3 s = over_zero.SampleLevel(linear_clamp, at, 0).rgb;
    float3 t = saturate((over_keep.SampleLevel(linear_clamp, at, 0).rgb - s) / keep);
    float4 o = picture[id.xy];
    picture[id.xy] = float4(s + o.rgb * t, o.a);
}

[numthreads(8, 8, 1)]
void clear(uint3 id : SV_DispatchThreadID)
{
    if (any(id.xy >= size))
        return;
    layer_zero[id.xy] = 0.0;
    layer_one[id.xy] = keep;
}
