#ifndef LARP_SUN_SHADOW_TUNING_INCLUDED
#define LARP_SUN_SHADOW_TUNING_INCLUDED

// The sun shadow's temporal accumulation, retuned (the RTShadowTrace32TemporalHQ programs: full rate,
// one ray in two, four and eight; near and far-only; tiled or not).
//
// On the console a pixel keeps its shadow history only while the triangle its ray hit moved less than a
// threshold, max(0.05, the penumbra's width there), the hit triangle's per-vertex motion as the
// program reads it; past it the history is dropped and the pixel shows the rays of this frame and of
// its 2x2's neighbours, blurred. A caster in the wind, a tree's leaves, is always past it, so its
// shadow is rebuilt from a handful of rays every frame and boils. History is also capped at 4 frames
// (2 at one ray in eight): at one ray in four, a pixel's 4 rays cover 16 frames.
//
// Here:
// - the threshold is LARP_SUN_GATE_SCALE times the console's, so a caster moving less than that keeps
//   its history (larp_sun_gate);
// - a caster past the console's threshold that is kept so (it moved) gets a history of at most
//   LARP_SUN_MOVING_CAP frames, so its shadow lags by little; a still one gets LARP_SUN_HISTORY_SCALE
//   times the console's cap (larp_sun_cap). The history's count is stored in 4 bits: at most 15.
// A caster past the scaled threshold is dropped as on the console, and the title's switch that turns
// history off is honoured as it was.

#ifndef LARP_SUN_GATE_SCALE
#define LARP_SUN_GATE_SCALE 4.0f
#endif
#ifndef LARP_SUN_HISTORY_SCALE
#define LARP_SUN_HISTORY_SCALE 2.0f
#endif
#ifndef LARP_SUN_MOVING_CAP
#define LARP_SUN_MOVING_CAP 2.0f
#endif

// The radius the temporal pass hands its spatial pass (CS_DenoiseSpatial) for a wave of 16x8 pixels:
// max(floor, the penumbra's width) over the shortest history in the wave, so a pixel just past a
// disocclusion or a moving caster (history 0 or 1) gets the widest blur. On the console the floor is
// 2 pixels, which leaves a pixel with one fresh ray (an on/off sample) nearly alone; here it is
// LARP_SUN_SPATIAL_FLOOR. Waves with a full history divide it by their history (up to 15), so still
// shadows keep their contact detail.
#ifndef LARP_SUN_SPATIAL_FLOOR
#define LARP_SUN_SPATIAL_FLOOR 4.0f
#endif

// Whether a hit of this thread's rays lay on a caster that moved past the console's threshold.
static bool larp_sun_moving = false;

// In place of the console's threshold: notes a caster past it, and gives the scaled threshold.
float larp_sun_gate(float motion, float threshold)
{
    larp_sun_moving = larp_sun_moving || (motion > threshold);
    return threshold * LARP_SUN_GATE_SCALE;
}

// In place of the console's history cap (an f32's bits, 4 or 2): the cap for this thread's caster.
uint larp_sun_cap(uint console_cap)
{
    float cap = asfloat(console_cap);
    return asuint(larp_sun_moving ? min(LARP_SUN_MOVING_CAP, cap) : min(cap * LARP_SUN_HISTORY_SCALE, 15.0f));
}

#endif
